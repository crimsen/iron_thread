use crate::error::MyError;
use crate::utils::fotos::cleanup_orphaned_files as cleanup_impl;
use crate::DbState;
use tauri::{AppHandle, State};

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
