//! Receive PDFs handed over by the OS (browser "open with", file manager, share).
//!
//! The run loop only **stages** each handed-over file into `$APPDATA/pattern` and
//! pushes the staged path into a managed buffer, then emits a payload-less wakeup.
//! The frontend drains the buffer via {@link take_opened_files}; keeping a single
//! data path means a cold start and a warm start cannot deliver duplicates or lose
//! an entry.

use std::sync::Mutex;

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
use tauri::{AppHandle, Emitter, Manager, Url};

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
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
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
pub fn stage_opened_urls(app: &AppHandle, urls: Vec<Url>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for url in urls {
            // Only `file://` URLs can be read directly. Android hands out
            // `content://` URIs, which need a native copy step — pending a device
            // test, skip them for now.
            let Ok(path) = url.to_file_path() else {
                log::warn!(
                    "opened files: unsupported URL scheme '{}', skipped",
                    url.scheme()
                );
                continue;
            };
            match store_local_pdf(&app, &path).await {
                Ok(staged) => {
                    if let Some(state) = app.try_state::<OpenedFiles>() {
                        state.0.lock().unwrap().push(staged);
                    }
                }
                // Never log the path (it can contain user directory names).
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
