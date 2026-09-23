use crate::dtos::fabric::FabricDTO;
use crate::error::MyError;
use crate::DbState;
use sea_orm::ActiveValue::Set;
use sea_orm::{
    ActiveModelTrait, EntityTrait, IntoActiveModel, ModelTrait, TryIntoModel,
};
use tauri::{AppHandle, State};

use crate::entities::fabric;
use crate::entities::prelude::Fabric;
use log;

#[tauri::command]
pub async fn get_fabrics(
    db: State<'_, DbState>,
) -> Result<Vec<FabricDTO>, MyError> {
    log::debug!("get_all fabrics");
    FabricDTO::find_all(&db.db).await
}

#[tauri::command]
pub async fn save_fabric(
    state: State<'_, DbState>,
    fabric_data: FabricDTO,
    app: AppHandle,
) -> Result<FabricDTO, MyError> {
    log::debug!("fabric_data is: {:?}", &fabric_data);
    let db = &state.db;
    fabric_data.save(db, &app).await
}

#[tauri::command]
pub async fn delete_fabric(
    db_state: State<'_, DbState>,
    fabric_id: i32,
) -> Result<i32, String> {
    let db = &db_state.db;
    let fabric = Fabric::find_by_id(fabric_id)
        .one(db)
        .await
        .map_err(|e| e.to_string());
    if let Ok(Some(fabric)) = fabric {
        let _ = fabric.delete(db).await.map_err(|e| e.to_string());
    }
    Ok(fabric_id)
}
