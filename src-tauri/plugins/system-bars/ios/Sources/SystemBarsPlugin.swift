import Foundation
import Tauri

/// iOS adapts the status bar appearance to the app's interface style
/// automatically, so this is a no-op kept for cross-platform symmetry.
class SystemBarsPlugin: Plugin {
  @objc public func setLightIcons(_ invoke: Invoke) throws {
    invoke.resolve()
  }
}

@_cdecl("init_plugin_system_bars")
public func initPlugin() -> Plugin {
  return SystemBarsPlugin()
}
