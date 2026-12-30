package de.ironthread.app

import android.content.Context
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsControllerCompat

class MainActivity : TauriActivity() {
    // Hands the Android Context to rustls-platform-verifier (see lib.rs). reqwest's
    // default verifier is unusable without it and panics on the first HTTPS request.
    private external fun initPlatformVerifier(context: Context)

    override fun onCreate(savedInstanceState: Bundle?) {
        // Load the Rust lib explicitly: the external call below needs it, and the
        // generated `Rust` object would only load it later, inside super.onCreate.
        System.loadLibrary("app_lib")
        initPlatformVerifier(applicationContext)
        super.onCreate(savedInstanceState)
        // Draw edge-to-edge so the app's web background shows behind the system bars.
        val window = window
        WindowCompat.setDecorFitsSystemWindows(window, false)
        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isNavigationBarContrastEnforced = false
        }
        // Sensible default; the `system-bars` plugin updates this to match the app theme.
        WindowInsetsControllerCompat(window, window.decorView).apply {
            isAppearanceLightStatusBars = false
            isAppearanceLightNavigationBars = false
        }
    }
}
