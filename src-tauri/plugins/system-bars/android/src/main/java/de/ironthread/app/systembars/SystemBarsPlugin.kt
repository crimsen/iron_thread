package de.ironthread.app.systembars

import android.app.Activity
import android.graphics.Color
import android.os.Build
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsControllerCompat
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

/**
 * Keeps the system bar icons readable on the app's edge-to-edge, transparent bars:
 * `light = true` draws dark icons (light background), `light = false` draws light
 * icons (dark background).
 */
@TauriPlugin
class SystemBarsPlugin(private val activity: Activity) : Plugin(activity) {

    @Command
    fun setLightIcons(invoke: Invoke) {
        val light = invoke.getArgs().getBoolean("light", false)
        activity.runOnUiThread {
            val window = activity.window
            WindowCompat.setDecorFitsSystemWindows(window, false)
            window.statusBarColor = Color.TRANSPARENT
            window.navigationBarColor = Color.TRANSPARENT
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                window.isNavigationBarContrastEnforced = false
            }
            WindowInsetsControllerCompat(window, window.decorView).apply {
                isAppearanceLightStatusBars = light
                isAppearanceLightNavigationBars = light
            }
        }
        invoke.resolve()
    }
}
