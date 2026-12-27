import Foundation
import Tauri
import UIKit
import ObjectiveC

/// Locks the screen orientation at runtime. `auto` = `.allButUpsideDown` on iPhone /
/// `.all` on iPad; `portrait` / `landscape` pin the mask. The iOS `Info.plist`
/// orientation lists define the Auto upper bound.
///
/// Locking at runtime on iOS needs a mask on the root view controller. Tao's
/// `TaoUIViewController` exposes an Obj-C property `supportedInterfaceOrientations`
/// (setter `setSupportedInterfaceOrientations:`) — the same mechanism Tao uses for
/// `valid_orientations`. We call that setter through the Obj-C runtime because
/// `perform(_:with:)` cannot pass the scalar `UInt` mask.
///
/// DEPENDS ON TAO INTERNAL API: the selector is version-pinned against Tao 0.38.0
/// (`tao/src/platform_impl/ios/view.rs`). Re-check after every Tao/Tauri upgrade. If
/// the selector is missing we do nothing and still resolve (graceful fallback).
class OrientationPlugin: Plugin {
  @objc public func setOrientation(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetOrientationArgs.self)
    let mask: UIInterfaceOrientationMask
    switch args.mode {
    case "portrait": mask = .portrait
    case "landscape": mask = .landscape
    default:
      // auto
      mask = UIDevice.current.userInterfaceIdiom == .pad ? .all : .allButUpsideDown
    }

    DispatchQueue.main.async {
      guard let root = self.manager.viewController else {
        invoke.resolve()
        return
      }

      self.apply(mask, to: root)

      if #available(iOS 16.0, *) {
        root.setNeedsUpdateOfSupportedInterfaceOrientations()
        if let scene = root.viewIfLoaded?.window?.windowScene,
           !mask.contains(scene.interfaceOrientation.toMask()) {
          scene.requestGeometryUpdate(.iOS(interfaceOrientations: mask)) { _ in }
        }
      }
      // iOS < 16 has no public "rotate now"; the mask above (and Tao's setter,
      // which also re-evaluates orientation) is all that is available.

      invoke.resolve()
    }
  }

  /// Set Tao's `supportedInterfaceOrientations` via the Obj-C runtime. No-op when
  /// the selector is absent (Tao changed its internal API).
  private func apply(_ mask: UIInterfaceOrientationMask, to root: UIViewController) {
    let selector = NSSelectorFromString("setSupportedInterfaceOrientations:")
    guard root.responds(to: selector) else { return }
    typealias Setter = @convention(c) (AnyObject, Selector, UInt) -> Void
    guard let imp = root.method(for: selector) else { return }
    let setter = unsafeBitCast(imp, to: Setter.self)
    setter(root, selector, mask.rawValue)
  }
}

private struct SetOrientationArgs: Decodable {
  let mode: String
}

private extension UIInterfaceOrientation {
  func toMask() -> UIInterfaceOrientationMask {
    switch self {
    case .portrait: return .portrait
    case .portraitUpsideDown: return .portraitUpsideDown
    case .landscapeLeft: return .landscapeLeft
    case .landscapeRight: return .landscapeRight
    default: return .all
    }
  }
}

@_cdecl("init_plugin_orientation")
public func initPlugin() -> Plugin {
  return OrientationPlugin()
}
