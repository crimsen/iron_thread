use log;
use tauri::{AppHandle, State};

use crate::dtos::project::ProjectDTO;
use crate::entities::file;
use crate::entities::prelude::{File, Project};
use crate::error::MyError;
use crate::utils::fotos::{
    relativize_path, remove_file_from_disk, resolve_path,
};
use crate::DbState;
use sea_orm::{ColumnTrait, EntityTrait, ModelTrait, QueryFilter};

#[tauri::command]
pub async fn get_projects(
    db: State<'_, DbState>,
    app: AppHandle,
) -> Result<Vec<ProjectDTO>, MyError> {
    log::debug!("get_all projects");
    let mut projects = ProjectDTO::find_all(&db.db).await?;
    for p in &mut projects {
        p.resolve_paths(&app);
    }
    Ok(projects)
}

#[tauri::command]
pub async fn save_project(
    state: State<'_, DbState>,
    project_data: ProjectDTO,
    app: AppHandle,
) -> Result<ProjectDTO, MyError> {
    log::debug!("save project");
    let db = &state.db;
    let mut dto = project_data.save_project(db, &app).await?;
    dto.resolve_paths(&app);
    Ok(dto)
}

/// Delete a single photo file from a project.
///
/// Removes the file from disk and deletes its database record.
/// This is used when the user removes an individual photo in the frontend gallery.
#[tauri::command]
pub async fn delete_project_photo(
    state: State<'_, DbState>,
    app: AppHandle,
    file_path: String,
) -> Result<(), MyError> {
    log::debug!("delete_project_photo: deleting file {}", file_path);
    let db = &state.db;

    // The frontend sends an absolute path; the DB stores it relative.
    let stored = relativize_path(&app, &file_path);
    let file_record: Option<file::Model> = File::find()
        .filter(file::Column::Path.eq(&stored))
        .one(db)
        .await?;

    if let Some(file_record) = file_record {
        // Remove original + preview from disk
        remove_file_from_disk(&resolve_path(&app, &file_record.path));
        if let Some(preview) = &file_record.preview_path {
            remove_file_from_disk(&resolve_path(&app, preview));
        }
        // Delete DB record
        let active: file::ActiveModel = file_record.into();
        file::Entity::delete(active).exec(db).await?;
        log::debug!("delete_project_photo: deleted file record {}", stored);
    } else {
        log::warn!("delete_project_photo: file not found in DB: {}", file_path);
        // Still try to remove from disk if it exists
        remove_file_from_disk(&file_path);
    }

    Ok(())
}

#[tauri::command]
pub async fn delete_project(
    state: State<'_, DbState>,
    app: AppHandle,
    project_id: String,
) -> Result<(), MyError> {
    log::debug!("delete_project: deleting project {}", project_id);
    let db = &state.db;

    // Find and delete associated files from disk
    let project_files: Vec<file::Model> = File::find()
        .filter(file::Column::ProjectId.eq(project_id.clone()))
        .all(db)
        .await?;
    for f in &project_files {
        remove_file_from_disk(&resolve_path(&app, &f.path));
        if let Some(preview) = &f.preview_path {
            remove_file_from_disk(&resolve_path(&app, preview));
        }
        log::debug!("delete_project: deleted file {}", f.path);
    }

    // Cascade delete handles fabric_x_project & pattern_x_project
    let project = Project::find_by_id(project_id.clone())
        .one(db)
        .await?
        .ok_or_else(|| {
            MyError::Validation(format!("project {} not found", project_id))
        })?;
    project.delete(db).await?;

    log::debug!("delete_project: project {} deleted", project_id);
    Ok(())
}
