use crate::error::MyError;
use crate::utils::fotos::cleanup_orphaned_files as cleanup_impl;
use crate::DbState;
use tauri::{AppHandle, Manager, State};

/// Remove managed media files that are no longer referenced by the `file` table.
///
/// Recovers disk space from crashed/aborted writes and older orphaned files.
#[tauri::command]
pub async fn cleanup_orphaned_files(
    state: State<'_, DbState>,
    app: AppHandle,
) -> Result<usize, MyError> {
    cleanup_impl(&app, &state.db).await
}

/// Downscale a stored photo in place according to the user's "photo quality" setting
/// **and** write its preview in the same pass (one decode, see issue #7).
///
/// Returns `true` when the file was rewritten; already small / non-JPEG files are kept
/// as-is (the original path stays valid either way).
#[tauri::command]
pub async fn process_photo(
    path: String,
    max_dimension: u32,
    quality: u8,
) -> Result<bool, String> {
    // Decoding + re-encoding a camera photo blocks; keep it off the async runtime threads.
    tauri::async_runtime::spawn_blocking(move || {
        crate::utils::fotos::process_photo(&path, max_dimension, quality)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Copy a captured/picked photo from its temporary location (app cache) into the
/// app data dir (`subdir`) and return the new absolute path.
///
/// Runs in Rust so it is not subject to the frontend FS-plugin scopes, which
/// reject the cache path on iOS.
#[tauri::command]
pub async fn store_captured_photo(
    app: AppHandle,
    source_path: String,
    subdir: String,
    filename: String,
) -> Result<String, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join(&subdir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(&filename);
    std::fs::copy(&source_path, &dest).map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().into_owned())
}
