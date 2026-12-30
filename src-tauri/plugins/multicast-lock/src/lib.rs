//! Keep a `WifiManager.MulticastLock` while the app listens for mDNS peers.
//!
//! Android filters inbound Wi-Fi multicast unless a multicast lock is held, so mDNS
//! discovery (`mdns-sd`) never sees peer announcements without it.
//!
//! Only Android has a lock; iOS and desktop are no-ops. There are no JS commands —
//! the lock is acquired/released from Rust (see `sync_commands::ensure_server`).

use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};
#[cfg(target_os = "android")]
use tauri::plugin::PluginHandle;

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "de.ironthread.app.multicastlock";

/// Access to the multicast-lock plugin, managed as app state by the plugin.
pub struct MulticastLock<R: Runtime> {
    #[cfg(target_os = "android")]
    handle: PluginHandle<R>,
    #[cfg(not(target_os = "android"))]
    _marker: std::marker::PhantomData<fn() -> R>,
}

impl<R: Runtime> MulticastLock<R> {
    /// Acquire the multicast lock (idempotent). No-op off Android.
    pub fn acquire(&self) -> Result<(), String> {
        #[cfg(target_os = "android")]
        {
            self.handle
                .run_mobile_plugin::<()>("acquire", serde_json::json!({}))
                .map_err(|e| e.to_string())
        }
        #[cfg(not(target_os = "android"))]
        {
            Ok(())
        }
    }

    /// Release the multicast lock (idempotent). No-op off Android.
    pub fn release(&self) -> Result<(), String> {
        #[cfg(target_os = "android")]
        {
            self.handle
                .run_mobile_plugin::<()>("release", serde_json::json!({}))
                .map_err(|e| e.to_string())
        }
        #[cfg(not(target_os = "android"))]
        {
            Ok(())
        }
    }
}

/// Extension trait to reach the [`MulticastLock`] instance from an app handle.
pub trait MulticastLockExt<R: Runtime> {
    fn multicast_lock(&self) -> &MulticastLock<R>;
}

impl<R: Runtime, T: Manager<R>> MulticastLockExt<R> for T {
    fn multicast_lock(&self) -> &MulticastLock<R> {
        self.state::<MulticastLock<R>>().inner()
    }
}

/// Initialise the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("multicast-lock")
        .setup(|app, api| {
            let _ = &api;
            #[cfg(target_os = "android")]
            let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "MulticastLockPlugin")?;

            #[cfg(target_os = "android")]
            app.manage(MulticastLock { handle });
            #[cfg(not(target_os = "android"))]
            app.manage(MulticastLock::<R> {
                _marker: std::marker::PhantomData,
            });
            Ok(())
        })
        .build()
}
