package de.ironthread.app.camera

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.MediaStore
import androidx.activity.result.ActivityResult
import androidx.core.content.FileProvider
import app.tauri.PermissionState
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

/**
 * Native camera capture for Iron Thread.
 *
 * Uses `ACTION_IMAGE_CAPTURE` with the app's FileProvider so the **system camera app**
 * opens reliably (the WebView `capture` attribute does not on Android). Returns the
 * absolute path of the captured JPEG in the app cache dir.
 */
@TauriPlugin(permissions = [Permission(alias = "camera", strings = [Manifest.permission.CAMERA])])
class NativeCameraPlugin(private val activity: Activity) : Plugin(activity) {

    private var pendingFile: File? = null

    @Command
    fun takePicture(invoke: Invoke) {
        if (getPermissionState("camera") != PermissionState.GRANTED) {
            requestPermissionForAlias("camera", invoke, "cameraPermissionResult")
            return
        }
        openCamera(invoke)
    }

    @PermissionCallback
    private fun cameraPermissionResult(invoke: Invoke) {
        if (getPermissionState("camera") == PermissionState.GRANTED) {
            openCamera(invoke)
        } else {
            invoke.reject("Camera permission denied")
        }
    }

    private fun openCamera(invoke: Invoke) {
        val intent = Intent(MediaStore.ACTION_IMAGE_CAPTURE)
        if (intent.resolveActivity(activity.packageManager) == null) {
            invoke.reject("No camera app available")
            return
        }
        try {
            val dir = File(activity.cacheDir, "camera").apply { mkdirs() }
            val file = File(dir, "capture_${System.currentTimeMillis()}.jpg")
            pendingFile = file

            val uri: Uri = FileProvider.getUriForFile(
                activity,
                "${activity.packageName}.fileprovider",
                file,
            )
            intent.putExtra(MediaStore.EXTRA_OUTPUT, uri)
            intent.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
            startActivityForResult(invoke, intent, "onCameraResult")
        } catch (e: Exception) {
            invoke.reject(e.message ?: "Failed to open the camera")
        }
    }

    @ActivityCallback
    private fun onCameraResult(invoke: Invoke, result: ActivityResult) {
        val file = pendingFile
        pendingFile = null
        if (result.resultCode != Activity.RESULT_OK || file == null || !file.exists()) {
            invoke.reject("Camera cancelled")
            return
        }
        invoke.resolve(JSObject().apply { put("path", file.absolutePath) })
    }
}
