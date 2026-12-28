use crate::dtos::fabric::FabricDTO;
use crate::error::MyError;
use crate::DbState;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DbConn, EntityTrait,
    ModelTrait, QueryFilter, TransactionTrait,
};
use tauri::{AppHandle, State};

use crate::entities::{
    fabric, fabric_x_project, file,
    prelude::{Fabric, FabricXProject, File},
};
use crate::utils::fotos::{remove_file_from_disk, resolve_path};
use log;

/// Result of deleting a fabric: `hidden` is true when it was only hidden
/// (because it is still used by a project) instead of permanently removed.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FabricDeleteResult {
    pub id: String,
    pub hidden: bool,
}

/// Whether the fabric is still referenced by a project.
async fn is_fabric_used(
    db: &DbConn,
    fabric_id: String,
) -> Result<bool, String> {
    let relations = FabricXProject::find()
        .filter(fabric_x_project::Column::FabricId.eq(fabric_id))
        .all(db)
        .await
        .map_err(|e| e.to_string())?;
    Ok(!relations.is_empty())
}

/// Remove a fabric's photo file(s) (original + preview) from disk.
async fn remove_fabric_files(
    db: &DbConn,
    app: &AppHandle,
    fabric_id: String,
) -> Result<(), String> {
    let files: Vec<file::Model> = File::find()
        .filter(file::Column::FabricId.eq(Some(fabric_id)))
        .all(db)
        .await
        .map_err(|e| e.to_string())?;
    for f in &files {
        remove_file_from_disk(&resolve_path(app, &f.path));
        if let Some(preview) = &f.preview_path {
            remove_file_from_disk(&resolve_path(app, preview));
        }
    }
    Ok(())
}

/// Permanently delete a fabric: remove files, tombstone the children and the
/// row, then delete it (FK cascade cleans up).
async fn hard_delete_fabric(
    db: &DbConn,
    app: &AppHandle,
    fabric_id: String,
) -> Result<(), String> {
    // Dateien zuerst von der Platte entfernen (wie bisher).
    remove_fabric_files(db, app, fabric_id.clone()).await?;

    let txn = db.begin().await.map_err(|e| e.to_string())?;
    // Kinder (Fotos, Verknüpfungen) vor dem Cascade-Löschen als Grabstein aufnehmen.
    let files: Vec<file::Model> = File::find()
        .filter(file::Column::FabricId.eq(Some(fabric_id.clone())))
        .all(&txn)
        .await
        .map_err(|e| e.to_string())?;
    for f in &files {
        crate::sync::mark_deleted(&txn, "file", &f.id)
            .await
            .map_err(|e| e.to_string())?;
    }
    let links: Vec<fabric_x_project::Model> = FabricXProject::find()
        .filter(fabric_x_project::Column::FabricId.eq(fabric_id.clone()))
        .all(&txn)
        .await
        .map_err(|e| e.to_string())?;
    for l in &links {
        crate::sync::mark_deleted(
            &txn,
            "fabric_x_project",
            &format!("{fabric_id}|{}", l.project_id),
        )
        .await
        .map_err(|e| e.to_string())?;
    }
    crate::sync::mark_deleted(&txn, "fabric", &fabric_id)
        .await
        .map_err(|e| e.to_string())?;

    if let Some(fabric) = Fabric::find_by_id(fabric_id.clone())
        .one(&txn)
        .await
        .map_err(|e| e.to_string())?
    {
        fabric.delete(&txn).await.map_err(|e| e.to_string())?;
    }
    txn.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn get_fabrics(
    db: State<'_, DbState>,
    app: AppHandle,
) -> Result<Vec<FabricDTO>, MyError> {
    log::debug!("get_all fabrics");
    let mut fabrics = FabricDTO::find_all(&db.db).await?;
    for f in &mut fabrics {
        f.resolve_paths(&app);
    }
    Ok(fabrics)
}

#[tauri::command]
pub async fn get_hidden_fabrics(
    db: State<'_, DbState>,
    app: AppHandle,
) -> Result<Vec<FabricDTO>, MyError> {
    log::debug!("get hidden fabrics");
    let mut fabrics = FabricDTO::find_all_hidden(&db.db).await?;
    for f in &mut fabrics {
        f.resolve_paths(&app);
    }
    Ok(fabrics)
}

#[tauri::command]
pub async fn save_fabric(
    state: State<'_, DbState>,
    fabric_data: FabricDTO,
    app: AppHandle,
) -> Result<FabricDTO, MyError> {
    log::debug!("save fabric");
    let db = &state.db;
    let mut dto = fabric_data.save(db, &app).await?;
    dto.resolve_paths(&app);
    Ok(dto)
}

#[tauri::command]
pub async fn delete_fabric(
    db_state: State<'_, DbState>,
    app: AppHandle,
    fabric_id: String,
) -> Result<FabricDeleteResult, String> {
    let db = &db_state.db;

    // Fabrics still used by a project are only hidden (soft delete). Unused ones
    // are deleted permanently; hidden+unused ones are purged automatically later.
    if is_fabric_used(db, fabric_id.clone()).await? {
        let txn = db.begin().await.map_err(|e| e.to_string())?;
        if let Some(fabric) = Fabric::find_by_id(fabric_id.clone())
            .one(&txn)
            .await
            .map_err(|e| e.to_string())?
        {
            let mut active: fabric::ActiveModel = fabric.into();
            active.hidden = Set(true);
            let saved = active.update(&txn).await.map_err(|e| e.to_string())?;
            crate::sync::record_change(
                &txn,
                "fabric",
                &saved.id,
                &crate::dtos::fabric::fabric_content_hash(&saved),
            )
            .await
            .map_err(|e| e.to_string())?;
        }
        txn.commit().await.map_err(|e| e.to_string())?;
        Ok(FabricDeleteResult {
            id: fabric_id,
            hidden: true,
        })
    } else {
        hard_delete_fabric(db, &app, fabric_id.clone()).await?;
        Ok(FabricDeleteResult {
            id: fabric_id,
            hidden: false,
        })
    }
}

#[tauri::command]
pub async fn restore_fabric(
    db_state: State<'_, DbState>,
    fabric_id: String,
) -> Result<String, String> {
    let db = &db_state.db;
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    if let Some(fabric) = Fabric::find_by_id(fabric_id.clone())
        .one(&txn)
        .await
        .map_err(|e| e.to_string())?
    {
        let mut active: fabric::ActiveModel = fabric.into();
        active.hidden = Set(false);
        let saved = active.update(&txn).await.map_err(|e| e.to_string())?;
        crate::sync::record_change(
            &txn,
            "fabric",
            &saved.id,
            &crate::dtos::fabric::fabric_content_hash(&saved),
        )
        .await
        .map_err(|e| e.to_string())?;
    }
    txn.commit().await.map_err(|e| e.to_string())?;
    Ok(fabric_id)
}

/// Delete all hidden fabrics that are no longer used by any project.
#[tauri::command]
pub async fn purge_hidden_unused_fabrics(
    db_state: State<'_, DbState>,
    app: AppHandle,
) -> Result<u32, String> {
    let db = &db_state.db;
    let hidden: Vec<fabric::Model> = Fabric::find()
        .filter(fabric::Column::Hidden.eq(true))
        .all(db)
        .await
        .map_err(|e| e.to_string())?;

    let mut removed = 0u32;
    for fabric in hidden {
        if !is_fabric_used(db, fabric.id.clone()).await? {
            hard_delete_fabric(db, &app, fabric.id).await?;
            removed += 1;
        }
    }
    log::debug!("purge_hidden_unused_fabrics: removed {removed} fabric(s)");
    Ok(removed)
}
