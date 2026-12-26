import Foundation
import Tauri
import UIKit

struct Insets: Encodable {
  let top: Double
  let bottom: Double
  let left: Double
  let right: Double
}

/// iOS adapts the status bar appearance to the app's interface style
/// automatically, so `setLightIcons` is a no-op kept for cross-platform symmetry.
/// `getInsets` reads the real `safeAreaInsets`: `env(safe-area-inset-*)` in the WKWebView
/// can be stale right after a (programmatic) rotation, so the frontend reads them here.
class SystemBarsPlugin: Plugin {
  @objc public func setLightIcons(_ invoke: Invoke) throws {
    invoke.resolve()
  }

  @objc public func getInsets(_ invoke: Invoke) throws {
    DispatchQueue.main.async {
      // UIKit points are already the CSS px unit the frontend expects — do not scale.
      let insets = self.manager.viewController?.view.safeAreaInsets ?? .zero
      invoke.resolve(Insets(
        top: Double(insets.top),
        bottom: Double(insets.bottom),
        left: Double(insets.left),
        right: Double(insets.right)
      ))
    }
  }
}

@_cdecl("init_plugin_system_bars")
public func initPlugin() -> Plugin {
  return SystemBarsPlugin()
}
