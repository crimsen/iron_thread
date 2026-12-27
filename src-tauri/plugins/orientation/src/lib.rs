//! Lock the **screen orientation** at runtime: `auto`, `portrait` or `landscape`.
//!
//! `auto` releases the lock and follows the device (bounded by the app's declared
//! orientation lists — the iOS `Info.plist` / Android default). The other modes
//! pin the activity/window to a single orientation.
//!
//! Desktop is a no-op.

use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};
#[cfg(mobile)]
use tauri::plugin::PluginHandle;

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "de.ironthread.app.orientation";
#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_orientation);

/// Access to the orientation plugin, managed as app state by the plugin.
pub struct Orientation<R: Runtime> {
    #[cfg(mobile)]
    handle: PluginHandle<R>,
    #[cfg(not(mobile))]
    _marker: std::marker::PhantomData<fn() -> R>,
}

/// Extension trait to reach the [`Orientation`] instance from an app handle.
pub trait OrientationExt<R: Runtime> {
    fn orientation(&self) -> &Orientation<R>;
}

impl<R: Runtime, T: Manager<R>> OrientationExt<R> for T {
    fn orientation(&self) -> &Orientation<R> {
        self.state::<Orientation<R>>().inner()
    }
}

/// Lock the screen orientation to `auto`, `portrait` or `landscape`.
///
/// Rejects any other value so a typo is a hard error instead of a silent no-op.
#[tauri::command]
async fn set_orientation<R: Runtime>(
    app: tauri::AppHandle<R>,
    mode: String,
) -> Result<(), String> {
    match mode.as_str() {
        "auto" | "portrait" | "landscape" => {}
        other => return Err(format!("unknown orientation mode: {other}")),
    }

    #[cfg(mobile)]
    {
        app.orientation()
            .handle
            .run_mobile_plugin::<()>("setOrientation", serde_json::json!({ "mode": mode }))
            .map_err(|e| e.to_string())
    }
    #[cfg(not(mobile))]
    {
        let _ = (app, mode);
        Ok(())
    }
}

/// Initialise the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("orientation")
        .invoke_handler(tauri::generate_handler![set_orientation])
        .setup(|app, api| {
            let _ = &api;
            #[cfg(target_os = "android")]
            let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "OrientationPlugin")?;
            #[cfg(target_os = "ios")]
            let handle = api.register_ios_plugin(init_plugin_orientation)?;

            #[cfg(mobile)]
            app.manage(Orientation { handle });
            #[cfg(not(mobile))]
            app.manage(Orientation::<R> {
                _marker: std::marker::PhantomData,
            });
            Ok(())
        })
        .build()
}
