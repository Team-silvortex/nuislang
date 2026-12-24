import AppKit
import Foundation

final class KeyView: NSImageView {
    var onKey: ((UInt32) -> Void)?
    private(set) var assignments = 0
    override var image: NSImage? {
        didSet { if image != nil { assignments += 1 } }
    }
    override var acceptsFirstResponder: Bool { true }
    override func keyDown(with event: NSEvent) {
        if let code = event.charactersIgnoringModifiers?.unicodeScalars.first { onKey?(code.value) }
    }
}

final class PresentationWindow: NSWindow {
    var onSave: (() -> Void)?
    var onOpen: (() -> Void)?
    var onExport: (() -> Void)?
    var onStageSelection: (() -> Void)?
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        if event.modifierFlags.intersection([.command, .shift, .control, .option]) == .command,
           let key = event.charactersIgnoringModifiers?.lowercased() {
            if key == "s" { onSave?(); return true }
            if key == "e", let export = onExport { export(); return true }
            if key == "\r", let stage = onStageSelection { stage(); return true }
            if key == "o", let open = onOpen { open(); return true }
        }
        return super.performKeyEquivalent(with: event)
    }
}

// OS adapter only. The Nuis callback chooses whether to draw or present.
final class WindowSink: NSObject, NSWindowDelegate {
    let window: PresentationWindow
    let view = KeyView()
    private let captures: [URL]
    private let drainCapture: URL?
    private let saveTargets: [URL]
    private(set) var saves = 0
    var onClose: (() -> Void)?
    var assignments: Int { view.assignments }

    init(captures: [URL], drainCapture: URL?, saveTargets: [URL]) {
        self.captures = captures
        self.drainCapture = drainCapture
        self.saveTargets = saveTargets
        window = PresentationWindow(contentRect: NSMakeRect(0, 0, 320, 240), styleMask: [.titled, .closable],
                          backing: .buffered, defer: false)
        super.init()
        window.delegate = self
        window.onSave = { [weak self] in self?.savePresented() }
        window.title = "Nuis native window"
        window.contentView = view
        window.center()
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(view)
    }

    private func savePresented() {
        // Snapshot the installed representation at the gesture, not after a modal
        // dialog (which may run the main loop and accept a newer frame).
        guard window.isVisible, let rep = view.image?.representations.first as? NSBitmapImageRep,
              let bytes = rep.bitmapData else { return }
        let assignment = assignments
        let target: URL
        if saveTargets.isEmpty {
            let panel = NSSavePanel()
            panel.nameFieldStringValue = "frame.ppm"
            panel.prompt = "Export"
            panel.message = "Export the displayed frame as PPM to a new file."
            guard panel.runModal() == .OK, let url = panel.url else { return }
            target = url
        } else {
            guard saveTargets.indices.contains(saves) else { return }
            target = saveTargets[saves]
        }
        let status = withExtendedLifetime(rep) {
            nuis_save_presented_rgba8_ppm(rep.pixelsWide, rep.pixelsHigh, bytes,
                                          rep.bytesPerRow * rep.pixelsHigh, target.path)
        }
        guard status == 0 else {
            if saveTargets.isEmpty {
                let alert = NSAlert()
                alert.messageText = "Could not export the frame"
                alert.informativeText = "Choose a new file in a writable directory. Existing files are not replaced."
                alert.runModal()
            }
            return
        }
        saves += 1
        print("saved-presented assignment=\(assignment)")
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        onClose?()
        return false // The native close acknowledgement and process exit finish the session.
    }

    // Called synchronously on the main thread; no-frame acks never touch the view.
    func acknowledge(_ seq: Int, _ w: Int, _ h: Int, _ rgba: UnsafePointer<UInt8>?, _ n: Int,
                     closing: Bool) -> Bool {
        var detail = "no-frame"
        if closing, let rgba = rgba {
            if let path = drainCapture {
                // Capture the acknowledged buffer without routing it through the view.
                do { try Data(bytes: rgba, count: n).write(to: path, options: .withoutOverwriting) }
                catch { fputs("cannot capture drained frame: \(error)\n", stderr); return false }
            }
            detail = "drained=\(w)x\(h)"
        } else if let rgba = rgba {
            guard let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: w, pixelsHigh: h,
                bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                colorSpaceName: .deviceRGB, bitmapFormat: [.alphaNonpremultiplied],
                bytesPerRow: w * 4, bitsPerPixel: 32), let pixels = rep.bitmapData else { return false }
            pixels.update(from: rgba, count: n)
            let image = NSImage(size: NSMakeSize(CGFloat(w), CGFloat(h)))
            image.addRepresentation(rep)
            view.image = image
            view.displayIfNeeded()
            guard window.isVisible, let installed = view.image?.representations.first as? NSBitmapImageRep,
                  installed.pixelsWide == w, installed.pixelsHigh == h, installed.bytesPerRow == w * 4,
                  let bytes = installed.bitmapData else { return false }
            if !captures.isEmpty {
                // Each expected assignment gets its own one-shot readback from the view.
                let slot = assignments - 1
                guard captures.indices.contains(slot) else {
                    fputs("unexpected extra image assignment\n", stderr); return false
                }
                do { try Data(bytes: bytes, count: n).write(to: captures[slot], options: .withoutOverwriting) }
                catch { fputs("cannot capture installed image: \(error)\n", stderr); return false }
            }
            let digest = UnsafeBufferPointer(start: bytes, count: n).reduce(UInt64(0xcbf29ce484222325)) {
                ($0 ^ UInt64($1)) &* 0x100000001b3
            }
            detail = "frame=\(w)x\(h) rgba8=\(String(digest, radix: 16))"
        }
        print("ack=\(seq) \(detail) assignments=\(assignments)")
        return true
    }
}

@main
enum NativeWindow {
    // Transport only: never interpret header, dimensions or pixel channels here.
    // Short inputs carry their actual byte count; padding only fills ABI slots.
    static func fileArguments(_ path: String, _ layout: String) -> String? {
        let fields = layout.split(separator: ",", omittingEmptySubsequences: false)
        let widths = fields.compactMap { Int($0) }
        guard widths.count == fields.count, (1...32).contains(widths.count),
              widths.allSatisfy({ (1...7).contains($0) }) else { return nil }
        let limit = widths.reduce(0, +)
        guard var bytes = boundedFile(path, limit) else { return nil }
        var args = [Int64(bytes.count)]
        bytes.append(Data(repeating: 0, count: limit - bytes.count))
        var start = 0
        for width in widths {
            args.append(bytes[start..<start+width].reduce(Int64(0)) { $0 * 256 + Int64($1) })
            start += width
        }
        return args.map(String.init).joined(separator: ",")
    }

    static func boundedFile(_ path: String, _ limit: Int) -> Data? {
        let fd = Darwin.open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC)
        guard fd >= 0 else { return nil }
        let file = FileHandle(fileDescriptor: fd, closeOnDealloc: true)
        defer { try? file.close() }
        var info = stat()
        guard fstat(fd, &info) == 0, (info.st_mode & S_IFMT) == S_IFREG, info.st_size <= limit else { return nil }
        var bytes = Data()
        do {
            while bytes.count <= limit {
                guard let chunk = try file.read(upToCount: limit + 1 - bytes.count),
                      !chunk.isEmpty else { break }
                bytes.append(chunk)
            }
        } catch { return nil }
        return bytes.count <= limit ? bytes : nil
    }

    static func main() {
        let args = Array(CommandLine.arguments.dropFirst())
        func isPair(_ text: String) -> Bool {
            let parts = text.split(separator: ",", omittingEmptySubsequences: false)
            return parts.count == 2 && parts.allSatisfy { Int64($0) != nil }
        }
        guard args.count >= 3 else {
            fputs("usage: NativeWindow NUIS BUNDLE {WIDTH,HEIGHT | --open-bytes FILE GROUP-WIDTHS} [--registration ID] [--input-file FILE] [--require-initial-frame] [--interactive | KIND,CODE ...]\n", stderr)
            exit(2)
        }
        var tail = Array(args.dropFirst(3))
        let openArguments: String
        if args[2] == "--open-bytes" {
            guard tail.count >= 2, let packed = fileArguments(tail[0], tail[1]) else {
                fputs("cannot read bounded regular input file or invalid byte layout\n", stderr); exit(2)
            }
            openArguments = packed
            tail.removeFirst(2)
        } else {
            guard isPair(args[2]) else { exit(2) }
            openArguments = args[2]
        }
        var registration = "window"
        if tail.first == "--registration" {
            guard tail.count >= 2 else { exit(2) }
            registration = tail[1]
            tail.removeFirst(2)
        }
        var attachment: [String] = []
        if tail.first == "--input-file" {
            guard tail.count >= 2 else { exit(2) }
            attachment = Array(tail.prefix(2))
            tail.removeFirst(2)
        }
        let requireInitialFrame = tail.first == "--require-initial-frame"
        if requireInitialFrame { tail.removeFirst() }
        var captures: [URL] = [], saveTargets: [URL] = [], drainCapture: URL?, replacements: URL?
        while let flag = tail.first,
              ["--capture-installed", "--capture-drained", "--capture-replacements", "--save-to"].contains(flag) {
            guard tail.count >= 2 else { exit(2) }
            let url = URL(fileURLWithPath: tail[1])
            if flag == "--capture-installed" {
                guard !captures.contains(url) else { exit(2) }
                captures.append(url)
            } else if flag == "--capture-replacements" {
                guard replacements == nil, !attachment.isEmpty else { exit(2) }
                replacements = url
            } else if flag == "--save-to" {
                saveTargets.append(url)
            } else {
                guard drainCapture == nil else { exit(2) }
                drainCapture = url
            }
            tail.removeFirst(2)
        }
        if replacements != nil && tail.first != "--check-keys" { exit(2) }
        let mode: InputMode
        switch tail {
        case ["--interactive"]: mode = .interactive
        case ["--check-pending-close"]: mode = .pendingCloseProbe(.emptyView)
        case ["--check-second-draw-close"]: mode = .pendingCloseProbe(.visibleFirstFrame)
        case ["--check-wrapped-slot-close"]: mode = .pendingCloseProbe(.wrappedSlot)
        case ["--check-visible-redraw"]: mode = .responderKeys([.key(" ", 49)])
        default:
            if tail.first == "--check-replacement-close" {
                guard tail.count == 2, !attachment.isEmpty, saveTargets.count == 1,
                      let dir = ProcessInfo.processInfo.environment["NUIS_TEST_WINDOW_BARRIER"]
                else { exit(2) }
                mode = .pendingCloseProbe(.replacement(inputs: [.open(tail[1]), .key(" ", 49)],
                                                      barrier: URL(fileURLWithPath: dir)))
            } else if tail.first == "--check-keys" || tail.first == "--check-apply-close" {
                // The script supplies AppKit characters and virtual key codes; only Nuis
                // interprets them as application commands.
                let keys: [ResponderInput] = tail.dropFirst().compactMap { arg in
                    if arg == "save" { return .save }
                    if arg == "stage-selection", !attachment.isEmpty { return .stageSelection }
                    if arg.hasPrefix("export:"), !attachment.isEmpty, arg.count > 7 {
                        return .export(URL(fileURLWithPath: String(arg.dropFirst(7))))
                    }
                    if arg.hasPrefix("open:"), !attachment.isEmpty, arg.count > 5 {
                        return .open(String(arg.dropFirst(5)))
                    }
                    let pair = arg.split(separator: ":", maxSplits: 1)
                    guard pair.count == 2, pair[0].unicodeScalars.count == 1,
                          let code = UInt16(pair[1]) else { return nil }
                    return .key(String(pair[0]), code)
                }
                guard !keys.isEmpty, keys.count == tail.count - 1 else { exit(2) }
                if tail.first == "--check-apply-close" {
                    guard requireInitialFrame, !attachment.isEmpty,
                          let dir = ProcessInfo.processInfo.environment["NUIS_TEST_WINDOW_BARRIER"],
                          keys.contains(where: { if case .stageSelection = $0 { return true }; return false }),
                          keys.allSatisfy({ input in
                              switch input {
                              case .key(let text, _): return text != " "
                              case .stageSelection: return true
                              default: return false
                              }
                          }) else { exit(2) }
                    mode = .pendingCloseProbe(.replacement(inputs: keys + [.key(" ", 49)],
                                                          barrier: URL(fileURLWithPath: dir)))
                } else {
                    mode = .responderKeys(keys)
                }
            } else {
                guard tail.allSatisfy(isPair) else { fputs("expected i64 pairs\n", stderr); exit(2) }
                mode = .script(tail)
            }
        }
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let child = Process(), input = Pipe(), output = Pipe()
        child.executableURL = URL(fileURLWithPath: args[0])
        child.arguments = ["run-artifact", args[1], "--native-session", registration, "--open-args",
                           openArguments, "--event-input", "stdin"] + attachment
        child.standardInput = input
        child.standardOutput = output
        var limit = 0
        guard let reader = nuis_native_window_reader_new(output.fileHandleForReading.fileDescriptor,
                                                         &limit) else { exit(1) }
        if case .script(let events) = mode, events.count > limit { exit(2) }
        if case .responderKeys(let keys) = mode {
            let saves = keys.filter { if case .save = $0 { return true }; return false }.count
            let events = keys.filter {
                switch $0 { case .key, .export, .stageSelection: return true; default: return false }
            }.count
            guard saves == saveTargets.count, events < limit else { exit(2) }
        } else if case .pendingCloseProbe(.replacement(let inputs, _)) = mode {
            guard saveTargets.count == 1, inputs.count + 1 < limit else { exit(2) }
        } else if !saveTargets.isEmpty { exit(2) }
        let session = NativeWindowSession(child, input.fileHandleForWriting, reader, limit, mode, requireInitialFrame,
                                          !attachment.isEmpty, replacements,
                                          WindowSink(captures: captures, drainCapture: drainCapture, saveTargets: saveTargets))
        do { try child.run() } catch { fputs("cannot start native session: \(error)\n", stderr); exit(1) }
        signal(SIGPIPE, SIG_IGN)
        session.start()
        withExtendedLifetime(session) { app.run() }
    }
}
