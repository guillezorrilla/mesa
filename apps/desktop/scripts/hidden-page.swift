// Shows why Mesa's page stopped answering while its window was hidden, and that the window's
// setting mends it (ADR-0048, "The hidden page"). Two web views run a timer with their windows
// hidden: one as macOS has it, one with what tauri.conf.json's "backgroundThrottling": "throttle"
// asks of WebKit. After the wait each says how long its timer was silent at most: a slowed page
// ticks every 2 s or so, a suspended one not at all.
//   swift apps/desktop/scripts/hidden-page.swift [minutes, 7 by default]
// It opens two small windows and hides them, and needs macOS 14.
import AppKit
import WebKit

let minutes = Double(CommandLine.arguments.dropFirst().first ?? "7") ?? 7
let page = """
<script>
let last = Date.now(), silence = 0
const tick = () => { silence = Math.max(silence, Date.now() - last); last = Date.now(); return silence / 1000 }
setInterval(tick, 1000)
</script>
"""

func window(_ policy: WKPreferences.InactiveSchedulingPolicy?) -> (NSWindow, WKWebView) {
    let config = WKWebViewConfiguration()
    if let policy { config.preferences.inactiveSchedulingPolicy = policy }
    let frame = NSRect(x: 60, y: 60, width: 240, height: 120)
    let view = WKWebView(frame: frame, configuration: config)
    let window = NSWindow(contentRect: frame, styleMask: [.titled], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = view
    view.loadHTMLString(page, baseURL: nil)
    window.orderFront(nil)
    return (window, view)
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let views = [("as macOS has it", window(nil)), ("throttle", window(.throttle))]

DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
    for (_, (window, _)) in views { window.orderOut(nil) }
    print("hidden for \(minutes) minutes")
}
var silences: [String: Double] = [:]
DispatchQueue.main.asyncAfter(deadline: .now() + 3 + minutes * 60) {
    for (name, (_, view)) in views {
        view.evaluateJavaScript("tick()") { seconds, _ in silences[name] = seconds as? Double }
    }
    DispatchQueue.main.asyncAfter(deadline: .now() + 8) {
        for (name, _) in views {
            print("\(name): \(silences[name].map { "answered, silent for \($0) s at most" } ?? "no answer in 8 s")")
        }
        let kept = (silences["throttle"] ?? .infinity) < 10
        print(kept ? "ok: the page goes on" : "FAILED: the page stopped")
        exit(kept ? 0 : 1)
    }
}
app.run()
