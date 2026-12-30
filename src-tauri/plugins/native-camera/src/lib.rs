//! Take a photo with the device's **native camera app** and return the file path.
//!
//! Unlike the WebView `<input capture>`, this reliably opens the camera on Android
//! (via `ACTION_IMAGE_CAPTURE`) and iOS (via `UIImagePickerController`). The caller
//! receives the path of a temporary JPEG file (in the app cache dir) and is
//! responsible for moving it into permanent storage.
//!
//! Desktop is a no-op error — the frontend falls back to the file input there.

#[cfg(mobile)]
use tauri::plugin::PluginHandle;
use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "de.ironthread.app.camera";
#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_native_camera);

/// Response from the platform camera: absolute path of the captured JPEG.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct TakePictureResponse {
    pub path: String,
}

/// Response from copying a `content://` URI: the local cache path plus the
/// provider's DISPLAY_NAME, when it could be read (a hint for the UI's display name).
#[derive(serde::Serialize, serde::Deserialize)]
pub struct CopyContentUriResponse {
    pub path: String,
    #[serde(default)]
    pub name: Option<String>,
}

/// Access to the native camera, managed as app state by the plugin.
pub struct NativeCamera<R: Runtime> {
    #[cfg(mobile)]
    handle: PluginHandle<R>,
    #[cfg(not(mobile))]
    _marker: std::marker::PhantomData<fn() -> R>,
}

/// Extension trait to reach the [`NativeCamera`] instance from an app handle.
pub trait NativeCameraExt<R: Runtime> {
    fn native_camera(&self) -> &NativeCamera<R>;
}

impl<R: Runtime> NativeCamera<R> {
    /// Copy a `content://` URI into the app cache and return its local path plus the
    /// provider's display name (if readable).
    /// Android-only in practice; other platforms have no content resolver.
    pub fn copy_content_uri_to_cache(
        &self,
        uri: &str,
    ) -> Result<CopyContentUriResponse, String> {
        #[cfg(mobile)]
        {
            self.handle
                .run_mobile_plugin(
                    "copyContentUriToCache",
                    serde_json::json!({ "uri": uri }),
                )
                .map_err(|e| e.to_string())
        }
        #[cfg(not(mobile))]
        {
            let _ = uri;
            Err("copying content URIs is only available on mobile devices"
                .into())
        }
    }
}

impl<R: Runtime, T: Manager<R>> NativeCameraExt<R> for T {
    fn native_camera(&self) -> &NativeCamera<R> {
        self.state::<NativeCamera<R>>().inner()
    }
}

#[tauri::command]
async fn take_picture<R: Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<TakePictureResponse, String> {
    #[cfg(mobile)]
    {
        app.native_camera()
            .handle
            .run_mobile_plugin("takePicture", serde_json::json!({}))
            .map_err(|e| e.to_string())
    }
    #[cfg(not(mobile))]
    {
        let _ = app;
        Err("native camera is only available on mobile devices".into())
    }
}

/// Pick an image from the device **photo library** (iOS/Android) and return its
/// path (a temporary copy in the app cache dir; the caller moves it to permanent
/// storage). A plain gallery picker — no `ACTION_IMAGE_CAPTURE`/camera.
#[tauri::command]
async fn pick_image<R: Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<TakePictureResponse, String> {
    #[cfg(mobile)]
    {
        app.native_camera()
            .handle
            .run_mobile_plugin("pickImage", serde_json::json!({}))
            .map_err(|e| e.to_string())
    }
    #[cfg(not(mobile))]
    {
        let _ = app;
        Err("image picker is only available on mobile devices".into())
    }
}

/// Share/open a file via the system share sheet (iOS/Android).
#[tauri::command]
async fn share_file<R: Runtime>(
    app: tauri::AppHandle<R>,
    path: String,
) -> Result<(), String> {
    #[cfg(mobile)]
    {
        #[cfg(target_os = "android")]
        let knowledge_root = app
            .path()
            .app_data_dir()
            .map_err(|e| e.to_string())?
            .join("knowledge");
        #[cfg(target_os = "android")]
        let payload = serde_json::json!({ "path": path, "knowledgeRoot": knowledge_root });
        #[cfg(target_os = "ios")]
        let payload = serde_json::json!({ "path": path });
        app.native_camera()
            .handle
            .run_mobile_plugin::<()>("shareFile", payload)
            .map_err(|e| e.to_string())
    }
    #[cfg(not(mobile))]
    {
        let _ = (app, path);
        Err("sharing is only available on mobile devices".into())
    }
}

/// Copy a `content://` URI into the app cache and return its local path and the
/// provider's display name, so a file handed over by another app can be read like a
/// normal file and shown under its original name.
#[tauri::command]
async fn copy_content_uri_to_cache<R: Runtime>(
    app: tauri::AppHandle<R>,
    uri: String,
) -> Result<CopyContentUriResponse, String> {
    app.native_camera().copy_content_uri_to_cache(&uri)
}

/// Initialise the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("native-camera")
        .invoke_handler(tauri::generate_handler![
            take_picture,
            pick_image,
            share_file,
            copy_content_uri_to_cache
        ])
        .setup(|app, api| {
            let _ = &api;
            #[cfg(target_os = "android")]
            let handle = api.register_android_plugin(
                PLUGIN_IDENTIFIER,
                "NativeCameraPlugin",
            )?;
            #[cfg(target_os = "ios")]
            let handle = api.register_ios_plugin(init_plugin_native_camera)?;

            #[cfg(mobile)]
            app.manage(NativeCamera { handle });
            #[cfg(not(mobile))]
            app.manage(NativeCamera::<R> {
                _marker: std::marker::PhantomData,
            });
            Ok(())
        })
        .build()
}
