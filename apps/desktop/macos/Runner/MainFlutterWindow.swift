import Cocoa
import FlutterMacOS

class MainFlutterWindow: NSWindow {
  override func awakeFromNib() {
    let flutterViewController = FlutterViewController()
    let windowFrame = self.frame
    self.contentViewController = flutterViewController
    self.setFrame(windowFrame, display: true)

    RegisterGeneratedPlugins(registry: flutterViewController)

    // A modern macOS window: the title bar blends into the app (the sidebar
    // carries the app name), and the window has a sensible minimum size.
    // Not full-size content: the title bar stays a native drag area.
    self.titlebarAppearsTransparent = true
    self.titleVisibility = .hidden
    self.minSize = NSSize(width: 960, height: 640)

    super.awakeFromNib()
  }
}
