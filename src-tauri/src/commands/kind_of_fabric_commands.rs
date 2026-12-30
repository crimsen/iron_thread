use crate::DbState;
use sea_orm::{
    ActiveModelTrait, ActiveValue, EntityTrait, IntoActiveModel, ModelTrait,
    TransactionTrait,
};
use tauri::State;

use crate::entities::kind_of_fabric;
use crate::entities::prelude::KindOfFabric;
use log;

#[cfg(test)]
mod tests {
    use super::*;

    /// Stellt sicher, dass `delete_kind_of_fabric` als Tauri-Kommando registriert werden kann
    /// und die korrekte Signatur (String -> Result<String, String>) besitzt.
    #[test]
    fn test_delete_kind_of_fabric_signature() {
        // Der Test prüft, dass die Funktion existiert, indem geprüft wird, dass sie
        // mit dem Tauri `#[command]`-Makro annotiert und als `fn`-Item auflösbar ist.
        let func = delete_kind_of_fabric;
        let _ = |state: State<'_, DbState>, id: String| {
            let _fut = func(state, id);
        };
    }
}

#[tauri::command]
pub async fn get_kind_of_fabrics(
    db: State<'_, DbState>,
) -> Result<Vec<kind_of_fabric::Model>, String> {
    log::debug!("get_all kind_of_fabrics");
    KindOfFabric::find()
        .all(&db.db)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_kind_of_fabric(
    state: State<'_, DbState>,
    kind_of_fabric_data: kind_of_fabric::Model,
) -> Result<kind_of_fabric::Model, String> {
    log::debug!("save kind_of_fabric");
    let db = &state.db;
    let mut active_model: kind_of_fabric::ActiveModel =
        kind_of_fabric_data.into_active_model();

    // Eine leere `id` bedeutet "neu anlegen"; die UUID wird hier vergeben.
    let id_is_empty = match &active_model.id {
        ActiveValue::Set(v) | ActiveValue::Unchanged(v) => v.is_empty(),
        ActiveValue::NotSet => true,
    };
    if id_is_empty {
        active_model.id = ActiveValue::Set(crate::utils::new_uuid());
    }

    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let saved = if id_is_empty {
        log::debug!("insert new kind_of_fabric");
        active_model.insert(&txn).await
    } else {
        log::debug!("update active model");
        active_model.update(&txn).await
    }
    .map_err(|e| e.to_string())?;
    crate::sync::record_change(
        &txn,
        "kind_of_fabric",
        &saved.id,
        &crate::sync::content_hash(&serde_json::json!({
            "name": saved.name,
            "presetKey": saved.preset_key,
        })),
    )
    .await
    .map_err(|e| e.to_string())?;
    txn.commit().await.map_err(|e| e.to_string())?;
    Ok(saved)
}

/// Löscht eine `kind_of_fabric` (Stoffart) anhand ihrer ID.
///
/// Sucht den Datensatz mit der gegebenen `kind_of_fabric_id` und entfernt ihn
/// aus der Datenbank. Existiert der Datensatz nicht, wird trotzdem die ID
/// zurückgegeben (kein Fehler).
#[tauri::command]
pub async fn delete_kind_of_fabric(
    db_state: State<'_, DbState>,
    kind_of_fabric_id: String,
) -> Result<String, String> {
    log::debug!("delete kind_of_fabric with id: {}", kind_of_fabric_id);
    let db = &db_state.db;
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let found = KindOfFabric::find_by_id(kind_of_fabric_id.clone())
        .one(&txn)
        .await
        .map_err(|e| e.to_string())?;
    if let Some(kind_of_fabric) = found {
        kind_of_fabric
            .delete(&txn)
            .await
            .map_err(|e| e.to_string())?;
        crate::sync::mark_deleted(&txn, "kind_of_fabric", &kind_of_fabric_id)
            .await
            .map_err(|e| e.to_string())?;
    }
    txn.commit().await.map_err(|e| e.to_string())?;
    Ok(kind_of_fabric_id)
}
