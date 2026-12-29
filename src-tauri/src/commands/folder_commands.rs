//! Tauri commands for folders and entry moves (#28).

use tauri::State;

use crate::dtos::folder;
use crate::entities::folder::Model;
use crate::error::MyError;
use crate::DbState;

/// All folders of one list (`scope ∈ fabric|pattern|project|person|knowledge`).
#[tauri::command]
pub async fn get_folders(
    db: State<'_, DbState>,
    scope: String,
) -> Result<Vec<Model>, MyError> {
    folder::get_folders(&db.db, scope).await
}

/// Create (`id = None`) or rename/move a folder.
#[tauri::command]
pub async fn save_folder(
    db: State<'_, DbState>,
    id: Option<String>,
    scope: String,
    name: String,
    parent_id: Option<String>,
) -> Result<Model, MyError> {
    folder::save_folder(&db.db, id, scope, name, parent_id).await
}

/// Delete an empty folder; refuses while it still holds children or entries.
#[tauri::command]
pub async fn delete_folder(
    db: State<'_, DbState>,
    folder_id: String,
) -> Result<String, MyError> {
    folder::delete_folder(&db.db, folder_id).await
}

/// Assign/move a fabric/pattern/project/person/knowledge entry into a folder (or out of it).
#[tauri::command]
pub async fn move_entry(
    db: State<'_, DbState>,
    scope: String,
    id: String,
    folder_id: Option<String>,
) -> Result<(), MyError> {
    folder::move_entry(&db.db, scope, id, folder_id).await
}
