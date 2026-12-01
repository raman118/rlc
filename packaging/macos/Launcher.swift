import AppKit

// Finder delivers document opens as Apple events, not command-line arguments.
// Keep that platform bridge separate from the Rust player and its main event loop.
final class AppDelegate: NSObject, NSApplicationDelegate {
    private var children: [Process] = []
    private var openedDocument = false

    func applicationDidFinishLaunching(_ notification: Notification) {
        DispatchQueue.main.async { [self] in
            if !openedDocument { launch(nil) }
        }
    }

    func application(_ sender: NSApplication, openFiles filenames: [String]) {
        openedDocument = true
        for filename in filenames { launch(filename) }
        sender.reply(toOpenOrPrint: .success)
    }

    private func launch(_ file: String?) {
        let process = Process()
        process.executableURL = Bundle.main.bundleURL.appendingPathComponent("Contents/MacOS/rlc")
        process.arguments = ["gui"] + (file.map { [$0] } ?? [])
        process.terminationHandler = { [weak self] child in
            DispatchQueue.main.async {
                self?.children.removeAll { $0 === child }
                if self?.children.isEmpty == true { NSApp.terminate(nil) }
            }
        }
        do {
            try process.run()
            children.append(process)
        } catch {
            let alert = NSAlert(error: error)
            alert.runModal()
            if children.isEmpty { NSApp.terminate(nil) }
        }
    }
}
let app = NSApplication.shared
let delegate = AppDelegate()
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()
