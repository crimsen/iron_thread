//! Receive PDFs handed over by the OS (browser "open with", file manager, share).
//!
//! The run loop only **stages** each handed-over file into `$APPDATA/pattern` and
//! pushes the staged path into a managed buffer, then emits a payload-less wakeup.
//! The frontend drains the buffer via {@link take_opened_files}; keeping a single
//! data path means a cold start and a warm start cannot deliver duplicates or lose
//! an entry.

use std::sync::Mutex;

use tauri::AppHandle;
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
use tauri::{Emitter, Manager, Url};

// Used by `stage_pattern_pdf` on every platform (the desktop build included).
use crate::dtos::pdf_import::store_local_pdf;

/// Staged, not-yet-assigned PDF paths received from the OS.
#[derive(Default)]
pub struct OpenedFiles(pub Mutex<Vec<String>>);

/// Drain all staged paths (the single delivery path to the frontend).
#[tauri::command]
pub fn take_opened_files(state: tauri::State<'_, OpenedFiles>) -> Vec<String> {
    std::mem::take(&mut *state.0.lock().unwrap())
}

/// Stage every handed-over URL off the run-loop thread, then emit a wakeup.
///
/// Only reached on macOS/iOS/Android, where the OS emits `RunEvent::Opened`.
///
/// `content://` URIs are only *queued* here: reading them needs the mobile plugin,
/// and calling it from this spawned task never returns (the response is only routed
/// in the command-dispatch context). The frontend copies such a URI and stages the
/// local result via {@link stage_pattern_pdf}.
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
pub fn stage_opened_urls(app: &AppHandle, urls: Vec<Url>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for url in urls {
            let scheme = url.scheme();
            let staged = match scheme {
                // `file://` URLs are readable directly by this app.
                "file" => match url.to_file_path() {
                    Ok(path) => store_local_pdf(&app, &path).await,
                    Err(_) => Err("invalid_file_url".to_string()),
                },
                // Android hands over `content://` URIs (browser "open with", file
                // manager, share). A real cross-app share relies on the sender
                // granting read access (`Intent.FLAG_GRANT_READ_URI_PERMISSION`).
                "content" => {
                    push_pending(&app, url.as_str());
                    continue;
                }
                _ => {
                    // Never log the full URL (it can contain user directory names).
                    log::warn!(
                        "opened files: unsupported URL scheme '{}', skipped",
                        scheme
                    );
                    continue;
                }
            };
            match staged {
                Ok(path) => push_pending(&app, &path),
                Err(code) => {
                    log::warn!("opened files: staging failed ({})", code)
                }
            }
        }
        // Wakeup only — the frontend then drains via `take_opened_files`.
        if let Err(e) = app.emit("opened-files", ()) {
            log::warn!("opened files: emit failed: {}", e);
        }
    });
}

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
fn push_pending(app: &AppHandle, value: &str) {
    if let Some(state) = app.try_state::<OpenedFiles>() {
        state.0.lock().unwrap().push(value.to_string());
    }
}

/// Stage a local PDF into `$APPDATA/pattern` and return the staged absolute path.
///
/// Used for a `content://` URI that the frontend already copied into the app cache
/// (see {@link stage_opened_urls}). Validates like every other import path.
#[tauri::command]
pub async fn stage_pattern_pdf(
    app: AppHandle,
    path: String,
) -> Result<String, String> {
    store_local_pdf(&app, std::path::Path::new(&path)).await
}
