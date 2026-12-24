import AppKit
import Foundation

enum CloseProbeStart {
    case emptyView, visibleFirstFrame, wrappedSlot, replacement(inputs: [ResponderInput], barrier: URL)

    var needsFirstFrame: Bool {
        if case .emptyView = self { return false }
        return true
    }
}
enum ResponderInput { case key(String, UInt16), save, open(String), export(URL), stageSelection }

private enum StagedInput { case file(Data), selection }

private struct PendingEvent {
    let arguments: String
    var source: StagedInput? = nil
    var exportTarget: URL? = nil
    var stageSelection = false
}

enum InputMode {
    case script([String]), interactive, pendingCloseProbe(CloseProbeStart), responderKeys([ResponderInput])

    var drivesResponder: Bool {
        switch self {
        case .pendingCloseProbe, .responderKeys: return true
        default: return false
        }
    }

    var responderInputs: [ResponderInput]? {
        switch self {
        case .responderKeys(let inputs), .pendingCloseProbe(.replacement(let inputs, _)): return inputs
        case .pendingCloseProbe(.wrappedSlot): return [.key(" ", 49), .key("M", 46), .key(" ", 49)]
        default: return nil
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
    private let replacements: URL?
    private var missingInitialFrame = false
    private let worker = DispatchQueue(label: "nuis.native-window.replies")
    private var opened = false, closing = false
    private var outstanding: Int32?
    private var pending: [PendingEvent] = []
    private var staged: StagedInput?
    private var sent = 0
    private var sendingProbeKey = false
    private var probeExportTarget: URL?
    private var nextResponderInput = 0
    private weak var retainedImage: NSImage?
    private var retainedPixels: Data?
    private var deadline: DispatchWorkItem?

    init(_ child: Process, _ input: FileHandle, _ reader: OpaquePointer, _ limit: Int, _ mode: InputMode,
         _ requireInitialFrame: Bool, _ allowsReplacement: Bool, _ replacements: URL?, _ sink: WindowSink) {
        self.sink = sink
        self.child = child
        self.input = input
        self.reader = reader
        self.limit = limit
        self.mode = mode
        self.requireInitialFrame = requireInitialFrame
        self.replacements = replacements
        if case .script(let events) = mode { pending = events.map { PendingEvent(arguments: $0) } }
        if case .interactive = mode { pending = [PendingEvent(arguments: "0,0")] }
        if case .pendingCloseProbe(let probe) = mode, probe.needsFirstFrame {
            pending = [PendingEvent(arguments: "0,0")]
        }
        if case .responderKeys = mode { pending = [PendingEvent(arguments: "0,0")] }
        if allowsReplacement, case .interactive = mode {
            sink.window.onOpen = { [weak self] in
                let panel = NSOpenPanel()
                panel.prompt = "Stage for next redraw"
                guard panel.runModal() == .OK, let path = panel.url?.path else { return }
                if self?.stage(path) != true { NSSound.beep() }
            }
        }
        if allowsReplacement {
            sink.window.onExport = { [weak self] in self?.requestExport() }
            sink.window.onStageSelection = { [weak self] in self?.stageSelection() }
        }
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

    private func requestExport() {
        guard opened, !closing, sent + pending.count < limit else { return }
        let target: URL
        if let probe = probeExportTarget { target = probe }
        else if case .interactive = mode {
            let panel = NSSavePanel()
            panel.nameFieldStringValue = "selection.ppm"
            panel.prompt = "Export selection"
            panel.message = "Export the selected source region to a new file."
            guard panel.runModal() == .OK, let url = panel.url else { return }
            target = url
        } else { return }
        guard !closing, sent + pending.count < limit else { return }
        pending.append(PendingEvent(arguments: "", exportTarget: target))
        pump()
    }

    private func stage(_ path: String) -> Bool {
        guard opened, !closing, let bytes = NativeWindow.boundedFile(path, nuis_native_window_input_limit())
        else { return false }
        staged = .file(bytes)
        return true
    }

    private func stageSelection() {
        guard opened, !closing, sent + pending.count < limit else { return }
        staged = .selection
        pending.append(PendingEvent(arguments: "", stageSelection: true))
        pump()
    }

    private func key(_ code: UInt32) {
        if case .script = mode { return }
        if mode.drivesResponder && !sendingProbeKey { return }
        guard !closing, sent + pending.count < limit else { return }
        if mode.drivesResponder { print("responder-key=\(code)") }
        pending.append(PendingEvent(arguments: "1,\(code)", source: code == 32 ? staged : nil))
        if code == 32 { staged = nil }
        pump()
    }

    private func requestClose() {
        guard !closing else { return }
        closing = true
        pending.removeAll()
        staged = nil
        sink.window.orderOut(nil)
        pump()
    }

    private func pump() {
        guard opened, outstanding == nil else { return }
        if !closing && !pending.isEmpty {
            let event = pending.removeFirst()
            sent += 1
            if let url = event.exportTarget {
                issue(Int32(NUIS_WINDOW_EXPORT), "export\n", exportTarget: url)
                return
            }
            if event.stageSelection {
                issue(Int32(NUIS_WINDOW_EVENT), "stage-selection\n")
                return
            }
            let verb: String, bytes: Data?
            switch event.source {
            case .file(let data):
                // Record the exact attachment on the consuming Space, not the file path at Open.
                if let dir = replacements {
                    let url = dir.appendingPathComponent("replacement-\(sent).bin")
                    do { try data.write(to: url, options: .withoutOverwriting) }
                    catch { probeFailure(); return }
                }
                (verb, bytes) = ("replace \(data.count)", data)
            case .selection: (verb, bytes) = ("apply-staged", nil)
            case nil: (verb, bytes) = ("event", nil)
            }
            let closeOnIssue: Bool
            switch mode {
            case .pendingCloseProbe(.replacement): closeOnIssue = event.source != nil
            case .pendingCloseProbe(.wrappedSlot): closeOnIssue = sent == 4
            case .pendingCloseProbe: closeOnIssue = sent == 2
            default: closeOnIssue = false
            }
            issue(Int32(NUIS_WINDOW_EVENT), "\(verb) \(event.arguments)\n", bytes,
                  closeOnIssue: closeOnIssue)
        } else if closing || sent == limit {
            issue(Int32(NUIS_WINDOW_CLOSE), "close 0,0\n")
        } else if case .script = mode {
            issue(Int32(NUIS_WINDOW_CLOSE), "close 0,0\n")
        }
    }

    private func issue(_ phase: Int32, _ command: String?, _ attachment: Data? = nil, closeOnIssue: Bool = false,
                       exportTarget: URL? = nil) {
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
                    if phase == NUIS_WINDOW_EVENT && nuis_native_window_prepare_event(self.reader) != 0 {
                        throw CocoaError(.fileWriteUnknown)
                    }
                    try self.input.write(contentsOf: Data(command.utf8))
                    if let bytes = attachment { try self.input.write(contentsOf: bytes) }
                    if phase == NUIS_WINDOW_CLOSE { try self.input.close() }
                    if case .pendingCloseProbe(let probe) = self.mode, closeOnIssue {
                        if case .replacement(_, let barrier) = probe {
                            // The test provider holds the decoded request, not a simulated frame.
                            let received = barrier.appendingPathComponent("received").path
                            let deadline = ProcessInfo.processInfo.systemUptime + 30
                            while !FileManager.default.fileExists(atPath: received) {
                                guard ProcessInfo.processInfo.systemUptime < deadline else {
                                    throw CocoaError(.fileReadUnknown)
                                }
                                Thread.sleep(forTimeInterval: 0.01)
                            }
                            let closed = DispatchQueue.main.sync {
                                self.probeSave() && self.probeCloseWhileOutstanding()
                            }
                            guard closed else { throw CocoaError(.userCancelled) }
                            try Data().write(to: barrier.appendingPathComponent("closing"), options: .withoutOverwriting)
                        } else {
                            DispatchQueue.main.sync { _ = self.probeCloseWhileOutstanding() }
                        }
                    }
                }
                let status: Int32
                if let url = exportTarget {
                    status = nuis_native_window_export(self.reader, url.path)
                    if status == 0 || status == NUIS_EXPORT_EMPTY || status == NUIS_EXPORT_WRITE_FAILED {
                        DispatchQueue.main.async {
                            let result = status == 0 ? "written" : (status == NUIS_EXPORT_EMPTY ? "no-selection" : "write-failed")
                            print("source-export=\(result) assignments=\(self.sink.assignments)")
                            if status != 0, case .interactive = self.mode { NSSound.beep() }
                            self.completed(phase, true)
                        }
                        return
                    }
                } else {
                    status = nuis_native_window_reader_ack(self.reader, phase,
                        Unmanaged.passUnretained(self).toOpaque()) { context, seq, w, h, rgba, n in
                        let host = Unmanaged<NativeWindowSession>.fromOpaque(context!).takeUnretainedValue()
                        return DispatchQueue.main.sync {
                            let closing = host.closing
                            guard host.sink.acknowledge(seq, w, h, rgba, n, closing: closing) else { return 1 }
                            return closing && rgba != nil ? Int32(NUIS_WINDOW_SINK_DRAINED) : 0
                        }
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
            if case .pendingCloseProbe(let probe) = mode, probe.needsFirstFrame {
                guard retainedPresentedImage() else { finish(false); return }
            }
            // The callback can acknowledge close before the provider replies to Finish.
            let code = child.terminationReason == .exit ? child.terminationStatus : 1
            guard code == 0 else {
                print("native-window-failed after-close-ack child-status=\(code) assignments=\(sink.assignments)")
                finish(false, failureCode: code)
                return
            }
            finish(!missingInitialFrame)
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
        } else if let keys = mode.responderInputs, !closing {
            guard sink.window.isVisible, sink.view.image != nil else {
                probeFailure(); return
            }
            switch mode {
            case .pendingCloseProbe(.replacement) where sent == 1,
                 .pendingCloseProbe(.wrappedSlot) where sent == 2:
                guard sink.assignments == sent, let pixels = installedPixels() else { probeFailure(); return }
                retainedImage = sink.view.image
                retainedPixels = pixels
            default: break
            }
            while nextResponderInput < keys.count {
                let action = keys[nextResponderInput]
                nextResponderInput += 1
                switch action {
                case .key(let text, let code): probeKey(text, code); return
                case .export(let url):
                    probeExportTarget = url
                    let before = sent + pending.count
                    let handled = commandKey("e", 14)
                    probeExportTarget = nil
                    if !handled || sent + pending.count != before + 1 { probeFailure() }
                    return
                case .open(let path):
                    guard stage(path) else { probeFailure(); return }
                case .stageSelection:
                    let before = sent + pending.count
                    guard commandKey("\r", 36), sent + pending.count == before + 1 else { probeFailure(); return }
                    return
                case .save:
                    // Save is a window command: there is no session event/ack.
                    guard probeSave() else { probeFailure(); return }
                }
            }
            // A replacement probe must close while the redraw is outstanding, never here.
            if case .pendingCloseProbe = mode { probeFailure(); return }
            sink.window.performClose(nil)
            guard closing else { probeFailure(); return }
        } else if case .pendingCloseProbe(let probe) = mode, !closing, sent == 1 {
            if probe.needsFirstFrame {
                guard sink.window.isVisible, sink.assignments == 1, let image = sink.view.image else {
                    probeFailure(); return
                }
                retainedImage = image
            }
            probeKey(" ", 49)
        }
        pump()
    }

    private func retainedPresentedImage() -> Bool {
        let count: Int
        if case .pendingCloseProbe(.wrappedSlot) = mode { count = 2 } else { count = 1 }
        guard let retainedImage, sink.view.image === retainedImage, sink.assignments == count else {
            fputs("presented image was removed or reassigned during close\n", stderr)
            return false
        }
        if let expected = retainedPixels {
            guard installedPixels() == expected else { return false }
            print("retained-\(count == 1 ? "first" : "second")-pixels bytes=\(expected.count)")
        }
        print("retained-\(count == 1 ? "first" : "second")-image assignments=\(count)")
        return true
    }

    private func installedPixels() -> Data? {
        guard let rep = sink.view.image?.representations.first as? NSBitmapImageRep,
              let bytes = rep.bitmapData else { return nil }
        return Data(bytes: bytes, count: rep.bytesPerRow * rep.pixelsHigh)
    }

    private func endedWithoutAck(_ phase: Int32) {
        deadline?.cancel()
        if case .pendingCloseProbe(let probe) = mode, probe.needsFirstFrame, closing, phase == NUIS_WINDOW_EVENT {
            guard retainedPresentedImage() else { finish(false); return }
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

    private func probeSave() -> Bool {
        let count = sink.saves
        return commandKey("s", 1) && sink.saves == count + 1
    }

    private func commandKey(_ key: String, _ code: UInt16) -> Bool {
        guard let event = NSEvent.keyEvent(with: .keyDown, location: .zero,
            modifierFlags: .command, timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: sink.window.windowNumber, context: nil, characters: key,
            charactersIgnoringModifiers: key, isARepeat: false, keyCode: code) else { return false }
        return sink.window.performKeyEquivalent(with: event)
    }

    private func probeCloseWhileOutstanding() -> Bool {
        probeKey(" ", 49) // queued behind the draw; close must supersede this
        sink.window.performClose(nil)
        sink.window.performClose(nil)
        guard closing && pending.isEmpty && outstanding == Int32(NUIS_WINDOW_EVENT) else {
            // A window-system failure must not free the reader under its worker.
            probeFailure()
            return false
        }
        print("close-requested outstanding=event")
        return true
    }
}
