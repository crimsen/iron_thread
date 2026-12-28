import AVFoundation
import Tauri
import UIKit

/// Live QR scanner on plain AVFoundation (no VisionKit `DataScannerViewController`).
/// Every failure path — no camera, permission denied, session setup error, cancel —
/// resolves `nil`, so the caller can fall back instead of crashing.
class QrScanPlugin: Plugin {
  private var scanner: QrScanViewController?
  private var resolved = false

  @objc public func scan(_ invoke: Invoke) throws {
    DispatchQueue.main.async {
      self.resolved = false
      self.requestCamera { granted in
        // Camera permission is a user decision, not an app error: resolve `nil`.
        guard granted else {
          invoke.resolve()
          return
        }
        self.present(invoke)
      }
    }
  }

  /// Calls `completion` on the main queue.
  private func requestCamera(_ completion: @escaping (Bool) -> Void) {
    switch AVCaptureDevice.authorizationStatus(for: .video) {
    case .authorized:
      completion(true)
    case .notDetermined:
      AVCaptureDevice.requestAccess(for: .video) { granted in
        DispatchQueue.main.async { completion(granted) }
      }
    default:
      completion(false)
    }
  }

  /// Main thread only.
  private func present(_ invoke: Invoke) {
    guard AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back) != nil else {
      invoke.resolve()
      return
    }
    // UIKit refuses to present from a controller that is not on screen or already
    // presenting; `presentingViewController()` already walks the presented chain.
    guard let presenter = invoke.presentingViewController(),
      presenter.view.window != nil,
      presenter.presentedViewController == nil
    else {
      invoke.resolve()
      return
    }
    let scanner = QrScanViewController()
    // Fullscreen so it cannot be swipe-dismissed: that path would leave the invoke
    // unresolved (the only intentional exit is the close button / a scan).
    scanner.modalPresentationStyle = .fullScreen
    scanner.onResult = { [weak self] value in
      self?.finish(value, invoke: invoke)
    }
    self.scanner = scanner
    presenter.present(scanner, animated: true)
  }

  /// Main thread only; resolves the invoke exactly once.
  private func finish(_ value: String?, invoke: Invoke) {
    guard !resolved else { return }
    resolved = true
    scanner = nil
    if let value = value {
      invoke.resolve(value)
    } else {
      invoke.resolve()
    }
  }
}

/// Fullscreen camera preview that reports the first decoded QR string exactly once.
/// The view controller dismisses itself; the plugin resolves the invoke.
class QrScanViewController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
  var onResult: ((String?) -> Void)?

  private let session = AVCaptureSession()
  private let sessionQueue = DispatchQueue(label: "de.ironthread.qrscan.session")
  private var previewLayer: AVCaptureVideoPreviewLayer?
  private var setupFailed = false
  private var finished = false

  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .black

    let layer = AVCaptureVideoPreviewLayer(session: session)
    layer.videoGravity = .resizeAspectFill
    layer.frame = view.bounds
    view.layer.addSublayer(layer)
    previewLayer = layer
    addCloseButton()

    sessionQueue.async { [weak self] in self?.configureSession() }
  }

  override func viewDidLayoutSubviews() {
    super.viewDidLayoutSubviews()
    previewLayer?.frame = view.bounds
  }

  override func viewWillAppear(_ animated: Bool) {
    super.viewWillAppear(animated)
    let session = self.session
    sessionQueue.async {
      if !session.isRunning { session.startRunning() }
    }
  }

  override func viewWillDisappear(_ animated: Bool) {
    super.viewWillDisappear(animated)
    stopSession()
  }

  override func viewDidAppear(_ animated: Bool) {
    super.viewDidAppear(animated)
    finishIfSetupFailed()
  }

  private func addCloseButton() {
    let button = UIButton(type: .system)
    button.setImage(UIImage(systemName: "xmark"), for: .normal)
    button.tintColor = .white
    button.backgroundColor = UIColor.black.withAlphaComponent(0.5)
    button.layer.cornerRadius = 22
    button.accessibilityLabel = NSLocalizedString("Close", comment: "Close the QR scanner")
    button.addTarget(self, action: #selector(closeTapped), for: .touchUpInside)
    button.translatesAutoresizingMaskIntoConstraints = false
    view.addSubview(button)
    NSLayoutConstraint.activate([
      button.widthAnchor.constraint(equalToConstant: 44),
      button.heightAnchor.constraint(equalToConstant: 44),
      button.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 16),
      button.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor, constant: -16),
    ])
  }

  @objc private func closeTapped() {
    finish(nil)
  }

  /// Runs on `sessionQueue`.
  private func configureSession() {
    guard
      let device = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back),
      let input = try? AVCaptureDeviceInput(device: device),
      session.canAddInput(input)
    else {
      fail()
      return
    }
    let output = AVCaptureMetadataOutput()
    session.beginConfiguration()
    session.sessionPreset = .high
    session.addInput(input)
    guard session.canAddOutput(output) else {
      session.commitConfiguration()
      fail()
      return
    }
    session.addOutput(output)
    session.commitConfiguration()

    // `availableMetadataObjectTypes` is only valid after the output is attached;
    // read/set it after commit so `.qr` is actually advertised.
    output.setMetadataObjectsDelegate(self, queue: .main)
    guard output.availableMetadataObjectTypes.contains(.qr) else {
      fail()
      return
    }
    output.metadataObjectTypes = [.qr]
  }

  /// Runs on `sessionQueue`; bounces to main for the UI work.
  private func fail() {
    DispatchQueue.main.async { [weak self] in
      self?.setupFailed = true
      self?.finishIfSetupFailed()
    }
  }

  private func finishIfSetupFailed() {
    guard setupFailed, !finished, !isBeingPresented, !isBeingDismissed else { return }
    finish(nil)
  }

  /// Main thread only; idempotent.
  private func finish(_ value: String?) {
    guard !finished else { return }
    finished = true
    stopSession()
    let handler = onResult
    onResult = nil
    dismiss(animated: true) { handler?(value) }
  }

  private func stopSession() {
    let session = self.session
    sessionQueue.async {
      if session.isRunning { session.stopRunning() }
    }
  }

  func metadataOutput(
    _ output: AVCaptureMetadataOutput,
    didOutput metadataObjects: [AVMetadataObject],
    from connection: AVCaptureConnection
  ) {
    guard !finished,
      let code = metadataObjects.first as? AVMetadataMachineReadableCodeObject,
      let value = code.stringValue
    else { return }
    finish(value)
  }
}

@_cdecl("init_plugin_qr_scan")
public func initPlugin() -> Plugin {
  return QrScanPlugin()
}
