//! Set the **system bar icon appearance** (light/dark) so the Android status and
//! navigation bar icons stay readable on the app's background.
//!
//! The app is edge-to-edge: the bar backgrounds are transparent and the web
//! background shows through. This plugin only toggles the icon colour.
//!
//! Desktop and iOS are no-ops (iOS adapts automatically).

use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};
#[cfg(mobile)]
use tauri::plugin::PluginHandle;

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "de.ironthread.app.systembars";
#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_system_bars);

/// Access to the system-bars plugin, managed as app state by the plugin.
pub struct SystemBars<R: Runtime> {
    #[cfg(mobile)]
    handle: PluginHandle<R>,
    #[cfg(not(mobile))]
    _marker: std::marker::PhantomData<fn() -> R>,
}

/// Extension trait to reach the [`SystemBars`] instance from an app handle.
pub trait SystemBarsExt<R: Runtime> {
    fn system_bars(&self) -> &SystemBars<R>;
}

impl<R: Runtime, T: Manager<R>> SystemBarsExt<R> for T {
    fn system_bars(&self) -> &SystemBars<R> {
        self.state::<SystemBars<R>>().inner()
    }
}

/// Toggle the system bar icon appearance. `light = true` draws dark icons
/// (for light backgrounds); `light = false` draws light icons (dark backgrounds).
#[tauri::command]
async fn set_light_icons<R: Runtime>(
    app: tauri::AppHandle<R>,
    light: bool,
) -> Result<(), String> {
    #[cfg(mobile)]
    {
        app.system_bars()
            .handle
            .run_mobile_plugin::<()>("setLightIcons", serde_json::json!({ "light": light }))
            .map_err(|e| e.to_string())
    }
    #[cfg(not(mobile))]
    {
        let _ = (app, light);
        Ok(())
    }
}

/// Initialise the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("system-bars")
        .invoke_handler(tauri::generate_handler![set_light_icons])
        .setup(|app, api| {
            let _ = &api;
            #[cfg(target_os = "android")]
            let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "SystemBarsPlugin")?;
            #[cfg(target_os = "ios")]
            let handle = api.register_ios_plugin(init_plugin_system_bars)?;

            #[cfg(mobile)]
            app.manage(SystemBars { handle });
            #[cfg(not(mobile))]
            app.manage(SystemBars::<R> {
                _marker: std::marker::PhantomData,
            });
            Ok(())
        })
        .build()
}
