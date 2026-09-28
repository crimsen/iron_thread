use crate::DbState;
use sea_orm::ActiveValue::NotSet;
use sea_orm::{ActiveModelTrait, ActiveValue, EntityTrait, IntoActiveModel, ModelTrait};
use tauri::State;

use crate::entities::kind_of_fabric;
use crate::entities::prelude::KindOfFabric;
use log;

#[cfg(test)]
mod tests {
    use super::*;

    /// Stellt sicher, dass `delete_kind_of_fabric` als Tauri-Kommando registriert werden kann
    /// und die korrekte Signatur (i32 -> Result<i32, String>) besitzt.
    #[test]
    fn test_delete_kind_of_fabric_signature() {
        // Der Test prüft, dass die Funktion existiert, indem geprüft wird, dass sie
        // mit dem Tauri `#[command]`-Makro annotiert und als `fn`-Item auflösbar ist.
        let func = delete_kind_of_fabric;
        let _ =
            |state: State<'_, DbState>, id: i32| {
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
    log::debug!("kind_of_fabric_data is: {:?}", &kind_of_fabric_data);
    let db = &state.db;
    let mut active_model: kind_of_fabric::ActiveModel =
        kind_of_fabric_data.into_active_model();

    log::debug!("active_model is: {:?}", &active_model);
    if active_model.id.is_set()
        && (if let ActiveValue::Set(val) | ActiveValue::Unchanged(val) =
            active_model.id
        {
            val
        } else {
            -1
        }) > 0
    {
        log::debug!("update active model");
        active_model.update(db).await.map_err(|e| e.to_string())
    } else {
        log::debug!("set no model");
        active_model.id = NotSet;
        active_model.insert(db).await.map_err(|e| e.to_string())
    }
}

/// Löscht eine `kind_of_fabric` (Stoffart) anhand ihrer ID.
///
/// Sucht den Datensatz mit der gegebenen `kind_of_fabric_id` und entfernt ihn
/// aus der Datenbank. Existiert der Datensatz nicht, wird trotzdem die ID
/// zurückgegeben (kein Fehler).
#[tauri::command]
pub async fn delete_kind_of_fabric(
    db_state: State<'_, DbState>,
    kind_of_fabric_id: i32,
) -> Result<i32, String> {
    log::debug!("delete kind_of_fabric with id: {}", kind_of_fabric_id);
    let db = &db_state.db;
    let kind_of_fabric = KindOfFabric::find_by_id(kind_of_fabric_id)
        .one(db)
        .await
        .map_err(|e| e.to_string());
    if let Ok(Some(kind_of_fabric)) = kind_of_fabric {
        let _ = kind_of_fabric.delete(db).await.map_err(|e| e.to_string());
    }
    Ok(kind_of_fabric_id)
}
