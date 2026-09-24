use log;
use tauri::{AppHandle, State};

use crate::dtos::project::ProjectDTO;
use crate::error::MyError;
use crate::DbState;

#[tauri::command]
pub async fn get_projects(
    db: State<'_, DbState>,
) -> Result<Vec<ProjectDTO>, MyError> {
    log::debug!("get_all projects");
    // Project::find().all(&db.db).await.map_err(|e| e.to_string())
    ProjectDTO::find_all(&db.db).await
}

#[tauri::command]
pub async fn save_project(
    state: State<'_, DbState>,
    project_data: ProjectDTO,
    app: AppHandle,
) -> Result<ProjectDTO, MyError> {
    log::debug!("prodec_data is: {:?}", &project_data);
    let db = &state.db;
    project_data.save_project(db, &app).await
}

use crate::entities::prelude::{File, Project};
use crate::entities::{file, project};
use sea_orm::{ColumnTrait, EntityTrait, ModelTrait, QueryFilter};

#[tauri::command]
pub async fn delete_project(
    state: State<'_, DbState>,
    project_id: i32,
) -> Result<(), MyError> {
    log::debug!("delete_project: deleting project {}", project_id);
    let db = &state.db;

    // Find and delete associated files from disk
    let project_files: Vec<file::Model> = File::find()
        .filter(file::Column::ProjectId.eq(project_id))
        .all(db)
        .await?;
    for f in &project_files {
        let path = std::path::Path::new(&f.path);
        if path.exists() {
            std::fs::remove_file(path)?;
            log::debug!("delete_project: deleted file {}", f.path);
        }
    }

    // Cascade delete handles fabric_x_project & pattern_x_project
    let project = Project::find_by_id(project_id)
        .one(db)
        .await?
        .ok_or_else(|| MyError::Validation(format!("project {} not found", project_id)))?;
    project.delete(db).await?;

    log::debug!("delete_project: project {} deleted", project_id);
    Ok(())
}
