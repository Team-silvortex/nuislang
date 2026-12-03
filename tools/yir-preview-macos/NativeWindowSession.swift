import AppKit
import Foundation

enum CloseProbeStart { case emptyView, visibleFirstFrame }
enum ResponderInput { case key(String, UInt16), save }

enum InputMode {
    case script([String]), interactive, pendingCloseProbe(CloseProbeStart), responderKeys([ResponderInput])

    var drivesResponder: Bool {
        switch self {
        case .pendingCloseProbe, .responderKeys: return true
        default: return false
        }
    }
}

// Input admission and the view live on the main thread. Only the serial worker
// touches the wire; it never waits for a human input or calls the renderer.
final class NativeWindowSession {
    private let sink: WindowSink
    private let child: Process
    private let input: FileHandle
    private let reader: OpaquePointer
    private let limit: Int
    private let mode: InputMode
    private let requireInitialFrame: Bool
    private var missingInitialFrame = false
    private let worker = DispatchQueue(label: "nuis.native-window.replies")
    private var opened = false, closing = false
    private var outstanding: Int32?
    private var pending: [String] = []
    private var sent = 0
    private var sendingProbeKey = false
    private var nextResponderInput = 0
    private weak var firstPresented: NSImage?
    private var deadline: DispatchWorkItem?

    init(_ child: Process, _ input: FileHandle, _ reader: OpaquePointer, _ limit: Int, _ mode: InputMode,
         _ requireInitialFrame: Bool, _ sink: WindowSink) {
        self.sink = sink
        self.child = child
        self.input = input
        self.reader = reader
        self.limit = limit
        self.mode = mode
        self.requireInitialFrame = requireInitialFrame
        if case .script(let events) = mode { pending = events }
        if case .interactive = mode { pending = ["0,0"] }
        if case .pendingCloseProbe(.visibleFirstFrame) = mode { pending = ["0,0"] }
        if case .responderKeys = mode { pending = ["0,0"] }
        sink.view.onKey = { [weak self] code in self?.key(code) }
        sink.onClose = { [weak self] in self?.requestClose() }
        child.terminationHandler = { [weak self] _ in
            DispatchQueue.main.async {
                // When a command is outstanding, consume its buffered reply
                // (and, for Close, EOF) before interpreting the process status.
                if let self = self, self.outstanding == nil { self.finish(false) }
            }
        }
    }

    func start() { issue(Int32(NUIS_WINDOW_OPEN), nil) }

    private func key(_ code: UInt32) {
        if case .script = mode { return }
        if mode.drivesResponder && !sendingProbeKey { return }
        guard !closing, sent + pending.count < limit else { return }
        if mode.drivesResponder { print("responder-key=\(code)") }
        pending.append("1,\(code)")
        pump()
    }

    private func requestClose() {
        guard !closing else { return }
        closing = true
        pending.removeAll()
        sink.window.orderOut(nil)
        pump()
    }

    private func pump() {
        guard opened, outstanding == nil else { return }
        if !closing && !pending.isEmpty {
            let pair = pending.removeFirst()
            sent += 1
            issue(Int32(NUIS_WINDOW_EVENT), "event \(pair)\n")
        } else if closing || sent == limit {
            issue(Int32(NUIS_WINDOW_CLOSE), "close 0,0\n")
        } else if case .script = mode {
            issue(Int32(NUIS_WINDOW_CLOSE), "close 0,0\n")
        }
    }

    private func issue(_ phase: Int32, _ command: String?) {
        precondition(outstanding == nil)
        outstanding = phase
        let timeout = DispatchWorkItem { [weak self] in
            fputs("native window acknowledgement timed out\n", stderr)
            if let self = self, self.child.isRunning { self.child.terminate() }
        }
        deadline = timeout
        DispatchQueue.main.asyncAfter(deadline: .now() + 120, execute: timeout)
        worker.async {
            do {
                if let command = command {
                    try self.input.write(contentsOf: Data(command.utf8))
                    if phase == NUIS_WINDOW_CLOSE { try self.input.close() }
                    if case .pendingCloseProbe = self.mode, command == "event 1,32\n" {
                        // Deterministic interleaving: command written, reply not consumed.
                        DispatchQueue.main.sync { self.probeCloseWhileOutstanding() }
                    }
                }
                let status = nuis_native_window_reader_ack(self.reader, phase,
                    Unmanaged.passUnretained(self).toOpaque()) { context, seq, w, h, rgba, n in
                    let host = Unmanaged<NativeWindowSession>.fromOpaque(context!).takeUnretainedValue()
                    return DispatchQueue.main.sync {
                        host.sink.acknowledge(seq, w, h, rgba, n, closing: host.closing) ? 0 : 1
                    }
                }
                if status == NUIS_WINDOW_ACK_EOF {
                    // The provider may have rejected the outstanding draw. Do not
                    // kill its launcher before it reports the typed terminal status.
                    try? self.input.close()
                    self.child.waitUntilExit()
                    DispatchQueue.main.async { self.endedWithoutAck(phase) }
                    return
                }
                if status == 0 && phase == NUIS_WINDOW_CLOSE { self.child.waitUntilExit() }
                DispatchQueue.main.async { self.completed(phase, status == 0) }
            } catch {
                fputs("native window input: \(error)\n", stderr)
                DispatchQueue.main.async { self.completed(phase, false) }
            }
        }
    }

    private func completed(_ phase: Int32, _ success: Bool) {
        deadline?.cancel()
        outstanding = nil
        guard success else { finish(false); return }
        if phase == NUIS_WINDOW_CLOSE {
            if case .pendingCloseProbe(.visibleFirstFrame) = mode {
                guard retainedFirstImage() else { finish(false); return }
            }
            finish(!missingInitialFrame && child.terminationReason == .exit && child.terminationStatus == 0)
            return
        }
        guard child.isRunning else { finish(false); return }
        if phase == NUIS_WINDOW_EVENT && sent == 1 && !closing && requireInitialFrame && sink.assignments == 0 {
            fputs("initial callback returned without a required frame\n", stderr)
            missingInitialFrame = true
            requestClose()
            return
        }
        if phase == NUIS_WINDOW_OPEN {
            opened = true
            if !closing {
                if case .pendingCloseProbe(.emptyView) = mode { probeKey("A", 0) }
            }
        } else if case .responderKeys(let keys) = mode, !closing {
            guard sink.window.isVisible, sink.view.image != nil else {
                probeFailure(); return
            }
            while nextResponderInput < keys.count {
                let action = keys[nextResponderInput]
                nextResponderInput += 1
                switch action {
                case .key(let text, let code): probeKey(text, code); return
                case .save:
                    // Save is a window command: there is no session event/ack.
                    let count = sink.saves
                    guard let event = NSEvent.keyEvent(with: .keyDown, location: .zero,
                        modifierFlags: .command, timestamp: ProcessInfo.processInfo.systemUptime,
                        windowNumber: sink.window.windowNumber, context: nil, characters: "s",
                        charactersIgnoringModifiers: "s", isARepeat: false, keyCode: 1),
                        sink.window.performKeyEquivalent(with: event), sink.saves == count + 1
                    else { probeFailure(); return }
                }
            }
            sink.window.performClose(nil)
            guard closing else { probeFailure(); return }
        } else if case .pendingCloseProbe = mode, !closing, sent == 1 {
            if case .pendingCloseProbe(.visibleFirstFrame) = mode {
                guard sink.window.isVisible, sink.assignments == 1, let image = sink.view.image else {
                    probeFailure(); return
                }
                firstPresented = image
            }
            probeKey(" ", 49)
        }
        pump()
    }

    private func retainedFirstImage() -> Bool {
        guard let first = firstPresented, sink.view.image === first, sink.assignments == 1 else {
            fputs("first image was removed or reassigned during close\n", stderr)
            return false
        }
        print("retained-first-image assignments=1")
        return true
    }

    private func endedWithoutAck(_ phase: Int32) {
        deadline?.cancel()
        if case .pendingCloseProbe(.visibleFirstFrame) = mode, closing, phase == NUIS_WINDOW_EVENT {
            guard retainedFirstImage() else { finish(false); return }
        }
        let code = child.terminationReason == .exit ? child.terminationStatus : 1
        print("native-window-failed missing-ack child-status=\(code) assignments=\(sink.assignments)")
        finish(false, failureCode: code == 0 ? 1 : code)
    }

    private func finish(_ success: Bool, failureCode: Int32 = 1) {
        if !success {
            try? input.close()
            if child.isRunning { child.terminate() }
        }
        nuis_native_window_reader_free(reader)
        sink.window.orderOut(nil)
        if success { print("native-window-finished assignments=\(sink.assignments)") }
        exit(success ? 0 : failureCode)
    }

    private func probeKey(_ text: String, _ code: UInt16) {
        let window = sink.window
        let before = sent + pending.count
        guard let event = NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
            context: nil, characters: text, charactersIgnoringModifiers: text, isARepeat: false,
            keyCode: code) else { probeFailure(); return }
        sendingProbeKey = true
        window.sendEvent(event)
        sendingProbeKey = false
        if sent + pending.count != before + 1 { probeFailure() }
    }

    private func probeFailure() {
        fputs("AppKit did not admit the expected window input\n", stderr)
        if child.isRunning { child.terminate() }
    }

    private func probeCloseWhileOutstanding() {
        probeKey(" ", 49) // queued behind the draw; close must supersede this
        sink.window.performClose(nil)
        sink.window.performClose(nil)
        guard closing && pending.isEmpty && outstanding == Int32(NUIS_WINDOW_EVENT) else {
            // A window-system failure must not free the reader under its worker.
            probeFailure()
            return
        }
        print("close-requested outstanding=event")
    }
}
