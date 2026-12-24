package de.ironthread.app.systembars

import android.app.Activity
import android.graphics.Color
import android.os.Build
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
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

    /**
     * Return the current safe-area insets (status bar / navigation bar / display cutout)
     * in CSS pixels. Android's WebView returns 0 for `env(safe-area-inset-*)`, so the
     * frontend reads the real values here and exposes them as CSS variables.
     */
    @Command
    fun getInsets(invoke: Invoke) {
        activity.runOnUiThread {
            val insets = ViewCompat.getRootWindowInsets(activity.window.decorView)
            val type = WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            val bars = insets?.getInsets(type)
            val density = activity.resources.displayMetrics.density
            invoke.resolve(JSObject().apply {
                put("top", (bars?.top ?: 0) / density)
                put("bottom", (bars?.bottom ?: 0) / density)
                put("left", (bars?.left ?: 0) / density)
                put("right", (bars?.right ?: 0) / density)
            })
        }
    }
}
