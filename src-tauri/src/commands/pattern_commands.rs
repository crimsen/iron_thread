//! Tauri commands for pattern CRUD operations.
//!
//! Maps frontend API calls to PatternDTO methods.

use log;
use tauri::{AppHandle, State};

use crate::dtos::pattern::PatternDTO;
use crate::error::MyError;
use crate::DbState;

/// Retrieve all patterns with their associated files and project assignments.
#[tauri::command]
pub async fn get_patterns(
    db: State<'_, DbState>,
) -> Result<Vec<PatternDTO>, MyError> {
    log::debug!("get_all patterns");
    PatternDTO::find_all(&db.db).await
}

/// Save (create or update) a pattern, handling PDF upload and project assignments.
#[tauri::command]
pub async fn save_pattern(
    state: State<'_, DbState>,
    pattern_data: PatternDTO,
    app: AppHandle,
) -> Result<PatternDTO, MyError> {
    log::debug!("pattern_data is: {:?}", &pattern_data);
    let db = &state.db;
    pattern_data.save(db, &app).await
}
