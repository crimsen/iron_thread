import Foundation
import Tauri
import UIKit

struct TakePictureResponse: Encodable {
  let path: String
}

struct ShareRequest: Decodable {
  let path: String
}

class NativeCameraPlugin: Plugin, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
  private var pendingInvoke: Invoke?

  @objc public func takePicture(_ invoke: Invoke) throws {
    pendingInvoke = invoke
    DispatchQueue.main.async {
      guard UIImagePickerController.isSourceTypeAvailable(.camera) else {
        invoke.reject("No camera available")
        return
      }
      let picker = UIImagePickerController()
      picker.sourceType = .camera
      picker.delegate = self
      self.manager.viewController?.present(picker, animated: true)
    }
  }

  /// Pick an image from the photo library (no camera).
  @objc public func pickImage(_ invoke: Invoke) throws {
    pendingInvoke = invoke
    DispatchQueue.main.async {
      guard UIImagePickerController.isSourceTypeAvailable(.photoLibrary) else {
        invoke.reject("No photo library available")
        return
      }
      let picker = UIImagePickerController()
      picker.sourceType = .photoLibrary
      picker.delegate = self
      self.manager.viewController?.present(picker, animated: true)
    }
  }

  /// Share a file via the system share sheet.
  @objc public func shareFile(_ invoke: Invoke) throws {
    let request = try invoke.parseArgs(ShareRequest.self)
    DispatchQueue.main.async {
      let url = URL(fileURLWithPath: request.path)
      let controller = UIActivityViewController(activityItems: [url], applicationActivities: nil)
      guard let presenter = invoke.presentingViewController() else {
        invoke.reject("No view controller available to present the share sheet")
        return
      }
      // iPhone shows the share sheet as a full-width sheet and must not configure a
      // popover anchor; only iPad presents it as a popover and needs a source view.
      if presenter.traitCollection.userInterfaceIdiom == .pad {
        UIUtils.centerPopover(rootViewController: presenter, popoverController: controller)
      }
      presenter.present(controller, animated: true)
      invoke.resolve()
    }
  }

  public func imagePickerController(
    _ picker: UIImagePickerController,
    didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
  ) {
    picker.dismiss(animated: true)
    guard
      let image = info[.originalImage] as? UIImage,
      let data = image.normalizedUp().jpegData(compressionQuality: 0.9)
    else {
      pendingInvoke?.reject("Failed to process the captured image")
      return
    }
    do {
      let dir = FileManager.default
        .urls(for: .cachesDirectory, in: .userDomainMask)[0]
        .appendingPathComponent("camera", isDirectory: true)
      try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
      let url = dir.appendingPathComponent("capture_\(Int(Date().timeIntervalSince1970)).jpg")
      try data.write(to: url)
      // Resolve symlinks (/var -> /private/var) so the path matches the fs scope.
      pendingInvoke?.resolve(TakePictureResponse(path: url.resolvingSymlinksInPath().path))
    } catch {
      pendingInvoke?.reject(error.localizedDescription)
    }
    pendingInvoke = nil
  }

  public func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
    picker.dismiss(animated: true)
    pendingInvoke?.reject("Camera cancelled")
    pendingInvoke = nil
  }
}

@_cdecl("init_plugin_native_camera")
public func initPlugin() -> Plugin {
  return NativeCameraPlugin()
}

extension UIImage {
  /// Redraw the image in `.up` orientation so EXIF/sensor rotation is baked into
  /// the pixels (the saved JPEG is then upright everywhere).
  func normalizedUp() -> UIImage {
    if imageOrientation == .up { return self }
    UIGraphicsBeginImageContextWithOptions(size, false, scale)
    draw(in: CGRect(origin: .zero, size: size))
    let result = UIGraphicsGetImageFromCurrentImageContext() ?? self
    UIGraphicsEndImageContext()
    return result
  }
}
