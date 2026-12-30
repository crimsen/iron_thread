package de.ironthread.app.camera

import android.Manifest
import android.app.Activity
import android.content.ClipData
import android.content.Intent
import android.net.Uri
import android.provider.MediaStore
import android.provider.OpenableColumns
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
import java.io.IOException
import java.util.UUID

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

    /** Pick an image from the gallery (system photo picker / file chooser). */
    @Command
    fun pickImage(invoke: Invoke) {
        val intent = Intent(Intent.ACTION_GET_CONTENT).apply {
            type = "image/*"
            addCategory(Intent.CATEGORY_OPENABLE)
        }
        try {
            startActivityForResult(invoke, intent, "onPickResult")
        } catch (e: Exception) {
            invoke.reject(e.message ?: "Failed to open the gallery")
        }
    }

    @ActivityCallback
    private fun onPickResult(invoke: Invoke, result: ActivityResult) {
        val uri: Uri? = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) {
            invoke.reject("Gallery cancelled")
            return
        }
        try {
            val dir = File(activity.cacheDir, "camera").apply { mkdirs() }
            val file = File(dir, "picked_${System.currentTimeMillis()}.jpg")
            activity.contentResolver.openInputStream(uri).use { input ->
                if (input == null) {
                    invoke.reject("Could not read the selected image")
                    return
                }
                file.outputStream().use { output -> input.copyTo(output) }
            }
            invoke.resolve(JSObject().apply { put("path", file.absolutePath) })
        } catch (e: Exception) {
            invoke.reject(e.message ?: "Could not store the selected image")
        }
    }

    /** Share a file with the system share sheet (ACTION_SEND). */
    @Command
    fun shareFile(invoke: Invoke) {
        val path = invoke.getArgs().getString("path", null)
        if (path == null) {
            invoke.reject("missing path")
            return
        }
        val knowledgeRoot = invoke.getArgs().getString("knowledgeRoot", null)
        Thread {
            try {
                val file = shareSource(File(path), knowledgeRoot?.let { File(it) })
                activity.runOnUiThread { presentShare(invoke, file) }
            } catch (e: Exception) {
                invoke.reject(e.message ?: "Could not share the file")
            }
        }.start()
    }

    // Tauri's private app data directory is outside this app's FileProvider roots.
    // Stage only flat, UUID-named Knowledge originals in the existing private cache.
    private fun shareSource(original: File, knowledgeRoot: File?): File {
        val source = original.canonicalFile
        if (knowledgeRoot == null || source.parentFile != knowledgeRoot.canonicalFile) return original
        val root = knowledgeRoot.canonicalFile
        val extension = source.extension.lowercase()
        val maxBytes = 50L * 1024 * 1024
        val length = source.length()
        if (root != File(knowledgeRoot.parentFile?.canonicalFile, "knowledge") ||
            source.name != original.name ||
            extension !in setOf("pdf", "jpg", "jpeg", "png") ||
            UUID.fromString(source.nameWithoutExtension).toString() != source.nameWithoutExtension ||
            !source.isFile || length !in 1L..maxBytes
        ) throw IOException("Invalid knowledge attachment")

        val cache = File(activity.cacheDir.canonicalFile, "knowledge-share")
        if (cache.canonicalFile != cache ||
            (!cache.isDirectory && !cache.mkdirs() && !cache.isDirectory) ||
            cache.canonicalFile != cache
        ) throw IOException("Could not prepare knowledge share cache")
        val target = File(cache, source.name)
        val temp = File.createTempFile("share-", ".tmp", cache)
        try {
            source.copyTo(temp, overwrite = true)
            if (temp.length() != length || !temp.renameTo(target)) {
                throw IOException("Could not stage knowledge attachment")
            }
        } finally {
            temp.delete()
        }
        return target
    }

    private fun presentShare(invoke: Invoke, file: File) {
        try {
            val uri: Uri = FileProvider.getUriForFile(
                activity,
                "${activity.packageName}.fileprovider",
                file,
            )
            val mime = when (file.extension.lowercase()) {
                "png" -> "image/png"
                "jpg", "jpeg" -> "image/jpeg"
                "webp" -> "image/webp"
                "pdf" -> "application/pdf"
                else -> "*/*"
            }
            val send = Intent(Intent.ACTION_SEND).apply {
                type = mime
                putExtra(Intent.EXTRA_STREAM, uri)
                // ClipData so the share sheet (and its preview) receives the
                // read grant; a bare EXTRA_STREAM leaves the chooser without it.
                clipData = ClipData.newUri(activity.contentResolver, null, uri)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            activity.startActivity(Intent.createChooser(send, null))
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "Could not share the file")
        }
    }

    /**
     * Copy a `content://` URI (browser "open with", file manager, share) into the app
     * cache and return its local path plus the provider's display name, so the app can
     * read it like a normal file and show it under its original name.
     */
    @Command
    fun copyContentUriToCache(invoke: Invoke) {
        val uriString = invoke.getArgs().getString("uri", null)
        if (uriString == null) {
            invoke.reject("missing uri")
            return
        }
        val uri = Uri.parse(uriString)
        // All content-resolver IO happens off the UI thread; the result is resolved
        // back on it. The URI itself is never logged (it can leak user data).
        Thread {
            try {
                val name = displayName(uri)
                val extension = name?.substringAfterLast('.', "")?.takeIf { it.isNotBlank() } ?: "bin"
                val target = File(activity.cacheDir, "handoff-${UUID.randomUUID()}.$extension")
                val input = activity.contentResolver.openInputStream(uri)
                if (input == null) throw IOException("no stream for content URI")
                input.use { src -> target.outputStream().use { dst -> src.copyTo(dst) } }
                activity.runOnUiThread {
                    val result = JSObject().apply { put("path", target.absolutePath) }
                    if (name != null) result.put("name", name)
                    invoke.resolve(result)
                }
            } catch (e: Exception) {
                activity.runOnUiThread { invoke.reject("Could not copy the shared file") }
            }
        }.start()
    }

    /** The provider's `OpenableColumns.DISPLAY_NAME` for a `content://` URI, or null. */
    private fun displayName(uri: Uri): String? =
        try {
            activity.contentResolver
                .query(uri, null, null, null, null)?.use { cursor ->
                    if (!cursor.moveToFirst()) return@use null
                    val index = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (index < 0) null else cursor.getString(index)
                }
        } catch (e: Exception) {
            null
        }
}
