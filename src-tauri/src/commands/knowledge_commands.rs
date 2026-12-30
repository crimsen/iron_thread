use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};

use crate::dtos::knowledge::{self, KnowledgeDTO, NewKnowledgeFile};
use crate::error::MyError;
use crate::DbState;

fn app_data_dir(app: &AppHandle) -> Result<PathBuf, MyError> {
    Ok(app.path().app_data_dir()?)
}

#[tauri::command]
pub async fn get_knowledge(
    app: AppHandle,
    db: State<'_, DbState>,
) -> Result<Vec<KnowledgeDTO>, MyError> {
    knowledge::get_knowledge(&db.db, &app_data_dir(&app)?).await
}

#[tauri::command]
pub async fn save_knowledge(
    app: AppHandle,
    db: State<'_, DbState>,
    knowledge_data: KnowledgeDTO,
) -> Result<KnowledgeDTO, MyError> {
    knowledge::save_knowledge(&db.db, &app_data_dir(&app)?, knowledge_data)
        .await
}

#[tauri::command]
pub async fn attach_knowledge_files(
    app: AppHandle,
    db: State<'_, DbState>,
    knowledge_id: String,
    new_files: Vec<NewKnowledgeFile>,
) -> Result<KnowledgeDTO, MyError> {
    knowledge::attach_knowledge_files(
        &db.db,
        &app_data_dir(&app)?,
        &knowledge_id,
        new_files,
    )
    .await
}

#[tauri::command]
pub async fn delete_knowledge(
    db: State<'_, DbState>,
    knowledge_id: String,
) -> Result<String, MyError> {
    knowledge::delete_knowledge(&db.db, knowledge_id).await
}
