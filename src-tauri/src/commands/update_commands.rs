//! "Newer version available" hint command (all platforms; logic in `dtos`).

use crate::dtos::update::{fetch_hint, UpdateHint, MANIFEST_URL};

/// Ask the static manifest for a strictly newer version. `None` when up to date
/// or on any fetch/parse failure (offline must stay silent). Never blocks startup.
#[tauri::command]
pub async fn check_update_hint() -> Option<UpdateHint> {
    fetch_hint(MANIFEST_URL, env!("CARGO_PKG_VERSION")).await
}
