//! Utility for creating and managing file storage.
//!
//! Supports multiple file types (images for fabrics/projects, PDFs for patterns)
//! stored in the unified `file` table.

use std::{fmt::Display, fs};

use sea_orm::{
    ActiveModelBehavior, ActiveModelTrait, ActiveValue::Set, ColumnTrait, DbConn,
    EntityTrait, QueryFilter,
};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::{
    entities::{file, prelude::File},
    error::MyError,
};

/// Identifies what entity type a file belongs to.
/// Determines the subdirectory where the file is stored.
#[allow(dead_code)]
pub enum FileUseCase {
    /// Photo for a fabric
    Fabric,
    /// Photo for a project
    Project,
    /// PDF for a pattern
    Pattern,
}

impl Display for FileUseCase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileUseCase::Fabric => write!(f, "fabric"),
            FileUseCase::Project => write!(f, "project"),
            FileUseCase::Pattern => write!(f, "pattern"),
        }
    }
}

/// Creates a file on disk and stores its path in the `file` table.
///
/// # Arguments
/// * `_type` - The entity type (determines subdirectory)
/// * `data` - Raw file bytes
/// * `db` - Database connection
/// * `app_handle` - Tauri app handle for resolving app data directory
///
/// # Returns
/// The created `file::Model` with the stored path
pub async fn create_file(
    _type: FileUseCase,
    data: &Vec<u8>,
    db: &DbConn,
    app_handle: &AppHandle,
) -> Result<file::Model, MyError> {
    let app_dir = app_handle.path().app_data_dir()?;
    let _path = app_dir.join(_type.to_string());
    let _ = fs::create_dir_all(&_path);
    let extension = match _type {
        FileUseCase::Pattern => "pdf",
        _ => "png",
    };
    let file_path = _path.join(format!("{}.{}", Uuid::new_v4(), extension));
    fs::write(&file_path, data)?;
    let mut file_active_model = file::ActiveModel::new();
    file_active_model.path = Set(file_path.to_string_lossy().into_owned());
    let file_model = file_active_model.insert(db).await?;
    Ok(file_model)
}

/// Creates a `file` table record from an **already saved** file path.
///
/// This is the counterpart to `create_file` for the frontend-direct-write flow:
/// instead of receiving raw bytes and writing them, the frontend saves the PDF
/// directly via `@tauri-apps/plugin-fs`, and we only need to register the path
/// in the database. This avoids the memory overhead of base64→IPC→decode→write
/// for large PDFs (>20MB).
///
/// # Arguments
/// * `file_path` - The absolute path of the already-written file on disk
/// * `db` - Database connection
///
/// # Returns
/// The created `file::Model`
pub async fn create_file_record_from_path(
    file_path: &str,
    db: &DbConn,
) -> Result<file::Model, MyError> {
    log::debug!(
        "create_file_record_from_path: creating DB record for {}",
        file_path
    );
    let mut file_active_model = file::ActiveModel::new();
    file_active_model.path = Set(file_path.to_owned());
    let file_model = file_active_model.insert(db).await?;
    log::debug!(
        "create_file_record_from_path: created file id={}, path={}",
        file_model.id,
        file_model.path
    );
    Ok(file_model)
}

/// Delete all files associated with a pattern from disk (not the DB).
///
/// The DB records are cascade-deleted when the pattern is deleted (FK `on_delete`),
/// but the physical files on disk must be removed manually to avoid orphaned files.
///
/// # Arguments
/// * `pattern_id` - The ID of the pattern whose files should be deleted
/// * `db` - Database connection
///
/// # Returns
/// Number of files deleted from disk
pub async fn delete_files_for_pattern(
    pattern_id: i32,
    db: &DbConn,
) -> Result<usize, MyError> {
    log::debug!(
        "delete_files_for_pattern: looking up files for pattern {}",
        pattern_id
    );

    // Find all file records associated with this pattern
    let files: Vec<file::Model> = File::find()
        .filter(file::Column::PatternId.eq(Some(pattern_id)))
        .all(db)
        .await?;

    log::debug!(
        "delete_files_for_pattern: found {} file(s) to delete",
        files.len()
    );

    let mut deleted_count = 0usize;
    for file_record in &files {
        let path = &file_record.path;
        match fs::remove_file(path) {
            Ok(_) => {
                log::debug!("delete_files_for_pattern: deleted file {}", path);
                deleted_count += 1;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // File already gone — that's fine
                log::warn!(
                    "delete_files_for_pattern: file not found on disk: {}",
                    path
                );
            }
            Err(e) => {
                // Log but continue with other files
                log::error!(
                    "delete_files_for_pattern: failed to delete {}: {}",
                    path,
                    e
                );
            }
        }
    }

    Ok(deleted_count)
}
