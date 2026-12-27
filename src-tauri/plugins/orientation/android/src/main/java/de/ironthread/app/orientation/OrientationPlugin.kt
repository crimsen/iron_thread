package de.ironthread.app.orientation

import android.app.Activity
import android.content.pm.ActivityInfo
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

/**
 * Locks the screen orientation at runtime. `auto` releases the lock
 * (`SCREEN_ORIENTATION_UNSPECIFIED`); `portrait` / `landscape` pin it.
 */
@TauriPlugin
class OrientationPlugin(private val activity: Activity) : Plugin(activity) {

    @Command
    fun setOrientation(invoke: Invoke) {
        val mode = invoke.getArgs().getString("mode", "auto")
        activity.runOnUiThread {
            activity.requestedOrientation = when (mode) {
                "portrait" -> ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
                "landscape" -> ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE
                else -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
        }
        invoke.resolve()
    }
}
