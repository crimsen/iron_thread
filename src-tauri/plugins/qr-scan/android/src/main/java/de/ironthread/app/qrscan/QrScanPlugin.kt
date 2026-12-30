package de.ironthread.app.qrscan

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

/**
 * Opens [QrScanActivity] and resolves the first scanned QR code, or `null` when the
 * user cancelled or denied the camera permission.
 */
@TauriPlugin
class QrScanPlugin(private val activity: Activity) : Plugin(activity) {

    @Command
    fun scan(invoke: Invoke) {
        try {
            startActivityForResult(invoke, Intent(activity, QrScanActivity::class.java), "onScanResult")
        } catch (e: ActivityNotFoundException) {
            // No scanner activity on this build is a scanner problem, not an app error.
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "Failed to open the QR scanner")
        }
    }

    @ActivityCallback
    private fun onScanResult(invoke: Invoke, result: ActivityResult) {
        val value = result.data?.getStringExtra(QrScanActivity.EXTRA_VALUE)
        if (result.resultCode != Activity.RESULT_OK || value == null) {
            invoke.resolve()
        } else {
            // resolveObject, so the response is the bare JSON string the Rust side decodes.
            invoke.resolveObject(value)
        }
    }
}
