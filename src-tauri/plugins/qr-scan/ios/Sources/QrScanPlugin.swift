import Foundation
import Tauri
import UIKit
import VisionKit

/// Live QR scanner. iOS 16+ uses VisionKit's `DataScannerViewController`; anything
/// below that (or a device without a usable camera, e.g. the simulator) resolves
/// `nil` so the caller can fall back instead of failing.
class QrScanPlugin: Plugin {
  private var scanner: UIViewController?
  private var scannerDelegate: AnyObject?
  private var resolved = false

  @objc public func scan(_ invoke: Invoke) throws {
    DispatchQueue.main.async {
      // On the main thread; enter MainActor isolation so VisionKit's
      // MainActor-only initializers/APIs can be used synchronously.
      MainActor.assumeIsolated {
        self.resolved = false
        if #available(iOS 16.0, *),
          DataScannerViewController.isSupported,
          DataScannerViewController.isAvailable
        {
          self.present(invoke)
        } else {
          invoke.resolve()
        }
      }
    }
  }

  @MainActor
  @available(iOS 16.0, *)
  private func present(_ invoke: Invoke) {
    guard let presenter = invoke.presentingViewController() else {
      invoke.resolve()
      return
    }
    let scanner = DataScannerViewController(
      recognizedDataTypes: [.barcode(symbologies: [.qr])],
      qualityLevel: .balanced,
      recognizesMultipleItems: false,
      isHighFrameRateTrackingEnabled: false,
      isPinchToZoomEnabled: true,
      isGuidanceEnabled: true,
      isHighlightingEnabled: true
    )
    let delegate = QrScanDelegate { [weak self] value in
      self?.finish(value, invoke: invoke)
    }
    scanner.delegate = delegate
    self.scanner = scanner
    self.scannerDelegate = delegate
    presenter.present(scanner, animated: true) {
      MainActor.assumeIsolated {
        do {
          try scanner.startScanning()
        } catch {
          // Camera unavailable or permission denied: cancel quietly.
          self.finish(nil, invoke: invoke)
        }
      }
    }
  }

  @MainActor
  private func finish(_ value: String?, invoke: Invoke) {
    guard !resolved else { return }
    resolved = true
    scanner?.dismiss(animated: true)
    scanner = nil
    scannerDelegate = nil
    if let value = value {
      invoke.resolve(value)
    } else {
      invoke.resolve()
    }
  }
}

@MainActor
@available(iOS 16.0, *)
private class QrScanDelegate: NSObject, DataScannerViewControllerDelegate {
  private let onResult: @MainActor (String?) -> Void

  init(onResult: @escaping @MainActor (String?) -> Void) {
    self.onResult = onResult
  }

  func dataScanner(
    _ dataScanner: DataScannerViewController,
    didAdd addedItems: [RecognizedItem],
    allItems: [RecognizedItem]
  ) {
    for item in addedItems {
      if case let .barcode(barcode) = item, let value = barcode.payloadStringValue {
        onResult(value)
        return
      }
    }
  }

  func dataScanner(_ dataScanner: DataScannerViewController, didTapOn item: RecognizedItem) {
    if case let .barcode(barcode) = item, let value = barcode.payloadStringValue {
      onResult(value)
    }
  }

  func dataScannerDidCancel(_ dataScanner: DataScannerViewController) {
    onResult(nil)
  }
}

@_cdecl("init_plugin_qr_scan")
public func initPlugin() -> Plugin {
  return QrScanPlugin()
}
