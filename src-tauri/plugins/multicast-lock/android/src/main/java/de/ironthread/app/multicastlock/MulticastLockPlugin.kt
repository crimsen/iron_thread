package de.ironthread.app.multicastlock

import android.app.Activity
import android.content.Context
import android.net.wifi.WifiManager
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

/**
 * Holds a `WifiManager.MulticastLock` so inbound mDNS multicast packets reach the app
 * (Android drops multicast by default while the Wi-Fi radio is idle).
 */
@TauriPlugin
class MulticastLockPlugin(private val activity: Activity) : Plugin(activity) {
    private var lock: WifiManager.MulticastLock? = null

    @Command
    fun acquire(invoke: Invoke) {
        try {
            if (lock == null) {
                val wifi = activity.applicationContext
                    .getSystemService(Context.WIFI_SERVICE) as WifiManager
                lock = wifi.createMulticastLock("iron-thread-mdns").apply {
                    setReferenceCounted(false)
                    acquire()
                }
            }
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "multicast lock failed")
        }
    }

    @Command
    fun release(invoke: Invoke) {
        try {
            lock?.let { if (it.isHeld) it.release() }
            lock = null
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "multicast unlock failed")
        }
    }
}
