//! Tauri commands for person CRUD operations.

use tauri::{AppHandle, State};

use crate::dtos::person::PersonDTO;
use crate::error::MyError;
use crate::utils::fotos::{remove_file_from_disk, resolve_path};
use crate::DbState;
use sea_orm::TransactionTrait;

#[tauri::command]
pub async fn get_persons(
    db: State<'_, DbState>,
    app: AppHandle,
) -> Result<Vec<PersonDTO>, MyError> {
    let mut persons = PersonDTO::find_all(&db.db).await?;
    for p in &mut persons {
        p.resolve_paths(&app);
    }
    Ok(persons)
}

#[tauri::command]
pub async fn save_person(
    state: State<'_, DbState>,
    person_data: PersonDTO,
    app: AppHandle,
) -> Result<PersonDTO, MyError> {
    let db = &state.db;
    let mut dto = person_data.save(db, &app).await?;
    dto.resolve_paths(&app);
    Ok(dto)
}

#[tauri::command]
pub async fn delete_person(
    db_state: State<'_, DbState>,
    app: AppHandle,
    person_id: String,
) -> Result<String, MyError> {
    let db = &db_state.db;
    let txn = db.begin().await?;
    let to_remove =
        crate::dtos::person::delete_person_rows(&txn, &person_id).await?;
    txn.commit().await?;

    for relative in to_remove {
        remove_file_from_disk(&resolve_path(&app, &relative));
    }
    Ok(person_id)
}
