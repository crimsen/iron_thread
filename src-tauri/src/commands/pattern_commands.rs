//! Tauri commands for pattern CRUD operations.
//!
//! Maps frontend API calls to PatternDTO methods.

use log;
use std::collections::HashMap;
use tauri::{AppHandle, State};

use crate::dtos::pattern::PatternDTO;
use crate::dtos::pdf_import::StagedPdf;
use crate::entities::{
    file, pattern_x_project,
    prelude::{File, Pattern, PatternXProject},
};
use crate::error::MyError;
use crate::utils::fotos::delete_files_for_pattern;
use crate::DbState;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, TransactionTrait};

/// Retrieve all patterns with their associated files and project assignments.
#[tauri::command]
pub async fn get_patterns(
    db: State<'_, DbState>,
    app: AppHandle,
) -> Result<Vec<PatternDTO>, MyError> {
    log::debug!("get_all patterns");
    let mut patterns = PatternDTO::find_all(&db.db).await?;
    for p in &mut patterns {
        p.resolve_paths(&app);
    }
    Ok(patterns)
}

/// Save (create or update) a pattern, handling PDF upload and project assignments.
#[tauri::command]
pub async fn save_pattern(
    state: State<'_, DbState>,
    pattern_data: PatternDTO,
    app: AppHandle,
) -> Result<PatternDTO, MyError> {
    log::debug!("save pattern");
    let db = &state.db;
    let mut dto = pattern_data.save(db, &app).await?;
    dto.resolve_paths(&app);
    Ok(dto)
}

/// Import a pattern PDF from a public URL and return its staged path plus a
/// best-effort display-name hint.
///
/// The file is written to `$APPDATA/pattern`, but not linked to a pattern yet: the
/// frontend adds it to the open dialog and the regular save persists it.
#[tauri::command]
pub async fn import_pattern_pdf(
    app: AppHandle,
    url: String,
) -> Result<StagedPdf, String> {
    // Never log the URL (it can carry query parameters).
    log::debug!("import_pattern_pdf");
    crate::dtos::pdf_import::import_from_url(&app, &url).await
}

/// Attach already-staged PDFs (e.g. from an OS handoff) to an existing pattern.
///
/// Additive: existing files are never deleted or modified. `display_names` (keyed by
/// the same absolute paths as `paths`) sets the original name each PDF is shown under.
/// Returns the updated pattern with absolute file paths.
#[tauri::command]
pub async fn attach_pdfs_to_pattern(
    state: State<'_, DbState>,
    app: AppHandle,
    pattern_id: String,
    paths: Vec<String>,
    display_names: Option<HashMap<String, String>>,
) -> Result<PatternDTO, MyError> {
    log::debug!("attach_pdfs_to_pattern: pattern {}", pattern_id);
    let mut dto = PatternDTO::attach_files(
        pattern_id,
        paths,
        display_names,
        &state.db,
        &app,
    )
    .await?;
    dto.resolve_paths(&app);
    Ok(dto)
}

/// Delete a pattern and its associated PDF files.
///
/// 1. Deletes the physical PDF files from disk
/// 2. Deletes the pattern (DB cascade handles `file` and `pattern_x_project` records)
#[tauri::command]
pub async fn delete_pattern(
    db_state: State<'_, DbState>,
    app: AppHandle,
    pattern_id: String,
) -> Result<String, String> {
    let db = &db_state.db;

    // 1. Dateien von der Platte entfernen (wie bisher).
    delete_files_for_pattern(pattern_id.clone(), db, &app)
        .await
        .map_err(|e| e.to_string())?;

    // 2. Kinder tombstonen, dann das Muster (FK-Cascade räumt die Zeilen).
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let files: Vec<file::Model> = File::find()
        .filter(file::Column::PatternId.eq(Some(pattern_id.clone())))
        .all(&txn)
        .await
        .map_err(|e| e.to_string())?;
    for f in &files {
        crate::sync::mark_deleted(&txn, "file", &f.id)
            .await
            .map_err(|e| e.to_string())?;
    }
    let links: Vec<pattern_x_project::Model> = PatternXProject::find()
        .filter(pattern_x_project::Column::PatternId.eq(pattern_id.clone()))
        .all(&txn)
        .await
        .map_err(|e| e.to_string())?;
    for l in &links {
        crate::sync::mark_deleted(
            &txn,
            "pattern_x_project",
            &format!("{pattern_id}|{}", l.project_id),
        )
        .await
        .map_err(|e| e.to_string())?;
    }
    crate::sync::mark_deleted(&txn, "pattern", &pattern_id)
        .await
        .map_err(|e| e.to_string())?;
    Pattern::delete_by_id(pattern_id.clone())
        .exec(&txn)
        .await
        .map_err(|e| e.to_string())?;
    txn.commit().await.map_err(|e| e.to_string())?;

    log::debug!("delete_pattern: deleted pattern {}", pattern_id);
    Ok(pattern_id)
}
