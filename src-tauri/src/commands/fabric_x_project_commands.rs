use sea_orm::{ActiveModelTrait, EntityTrait, TransactionTrait};
use tauri::{command, State};

use crate::{
    dtos::fabric_x_project::FabricXProjectDTO,
    entities::{
        fabric_x_project::{self},
        prelude::FabricXProject,
    },
    DbState,
};
use log;

#[command]
pub async fn get_fabric_x_projects(
    db: State<'_, DbState>,
) -> Result<Vec<fabric_x_project::Model>, String> {
    log::debug!("get_all fabric_x_projects:");
    FabricXProject::find()
        .all(&db.db)
        .await
        .map_err(|e| e.to_string())
}

#[command]
pub async fn save_fabric_x_project(
    state: State<'_, DbState>,
    fabric_x_project_data: FabricXProjectDTO,
) -> Result<fabric_x_project::Model, String> {
    log::debug!("save fabric_x_project");
    let db = &state.db;
    let active_model: fabric_x_project::ActiveModel =
        fabric_x_project_data.clone().into();
    let existing = FabricXProject::find_by_id((
        fabric_x_project_data.fabric_id.clone(),
        fabric_x_project_data.project_id.clone(),
    ))
    .one(db)
    .await
    .map_err(|e| e.to_string())?;

    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let model = if existing.is_some() {
        active_model.update(&txn).await.map_err(|e| e.to_string())?
    } else {
        active_model.insert(&txn).await.map_err(|e| e.to_string())?
    };
    crate::sync::record_change(
        &txn,
        "fabric_x_project",
        &format!("{}|{}", model.fabric_id, model.project_id),
        &crate::sync::content_hash(
            &serde_json::json!({ "fabricLength": model.fabric_length }),
        ),
    )
    .await
    .map_err(|e| e.to_string())?;
    txn.commit().await.map_err(|e| e.to_string())?;
    Ok(model)
}
