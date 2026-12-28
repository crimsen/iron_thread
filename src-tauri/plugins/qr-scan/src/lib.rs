//! Scan a QR code with a **live in-app camera view** and return the decoded text.
//!
//! Android uses CameraX with the bundled ML Kit barcode model (no Play Services
//! required), iOS uses VisionKit's `DataScannerViewController`. Desktop and the web
//! have no scanner, so they resolve `null` and the caller falls back to another path.

use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};
#[cfg(mobile)]
use tauri::plugin::PluginHandle;

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "de.ironthread.app.qrscan";
#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_qr_scan);

/// Access to the qr-scan plugin, managed as app state by the plugin.
pub struct QrScan<R: Runtime> {
    #[cfg(mobile)]
    handle: PluginHandle<R>,
    #[cfg(not(mobile))]
    _marker: std::marker::PhantomData<fn() -> R>,
}

/// Open the live scanner and resolve the first QR code found.
///
/// `Ok(None)` means the user cancelled, the permission was denied, or the platform
/// has no scanner — never an error, so the UI can stay quiet about it.
#[tauri::command]
async fn scan<R: Runtime>(app: tauri::AppHandle<R>) -> Result<Option<String>, String> {
    #[cfg(mobile)]
    {
        // Async: the user may keep the camera open for a while, and this must not
        // block a runtime worker (the sync variant waits on a channel).
        app.state::<QrScan<R>>()
            .handle
            .run_mobile_plugin_async::<Option<String>>("scan", serde_json::json!({}))
            .await
            .map_err(|e| e.to_string())
    }
    #[cfg(not(mobile))]
    {
        let _ = app;
        Ok(None)
    }
}

/// Initialise the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("qr-scan")
        .invoke_handler(tauri::generate_handler![scan])
        .setup(|app, api| {
            let _ = &api;
            #[cfg(target_os = "android")]
            let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "QrScanPlugin")?;
            #[cfg(target_os = "ios")]
            let handle = api.register_ios_plugin(init_plugin_qr_scan)?;

            #[cfg(mobile)]
            app.manage(QrScan { handle });
            #[cfg(not(mobile))]
            app.manage(QrScan::<R> {
                _marker: std::marker::PhantomData,
            });
            Ok(())
        })
        .build()
}
