//! Import a full backup (Phase 2): validate, stage and activate a restore.
//!
//! The frontend streams the picked `.tar.xz` into `<cache>/restore-inbox/<job_id>.tar.xz`
//! and calls {@link import_backup}. The archive is **untrusted input**: extraction is
//! guarded (no traversal, absolute paths, links or special entries, bounded size), the
//! manifest and staged database are validated, and only a `prepared` journal is written.
//! Nothing is activated until the user confirms: {@link confirm_restore} then
//! activates **in-process** (copying the staged data over the live connection, no
//! restart). {@link recover_pending_restore} is the startup safety net that finishes
//! an interrupted confirm via a rollback-safe file swap before migrations run.
//!
//! Fail-closed: an uncertain activation state never lets SQLite create an empty DB —
//! the original data is kept and a clear error is surfaced.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sea_orm::{
    ConnectOptions, ConnectionTrait, Database, DatabaseBackend,
    DatabaseConnection, Statement,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

#[cfg(desktop)]
use tauri_plugin_dialog::DialogExt;

use crate::dtos::knowledge;
use crate::error::MyError;
use crate::DbState;

/// Directory under the cache dir where the frontend drops picked archives.
pub const RESTORE_INBOX: &str = "restore-inbox";
/// Staging / rollback / journal names under the app data dir.
const STAGING_DIR: &str = ".restore-staging";
const ROLLBACK_DIR: &str = ".restore-rollback";
const JOURNAL_FILE: &str = ".restore-pending.json";
/// Live DB file name (also the staged database entry).
const DB_NAME: &str = "iron_thread.db";
/// Persisted settings file name.
const SETTINGS_NAME: &str = "settings.json";
/// Manifest file name at the archive root.
const MANIFEST_NAME: &str = "manifest.json";
/// Backup format identifier (must match the export).
const FORMAT_ID: &str = "iron-thread-backup";
/// The only supported manifest schema version.
const SUPPORTED_FORMAT_VERSION: u32 = 1;
/// Media subdirectories allowed in the archive (fixed by the format).
const MEDIA_SUBDIRS: [&str; 6] = [
    "fabric",
    "project",
    "pattern",
    "pattern-thumbs",
    "person",
    "knowledge",
];

/// Safety bounds for the untrusted archive.
const MAX_ENTRIES: usize = 200_000;
const MAX_TOTAL_BYTES: u64 = 20 * 1024 * 1024 * 1024; // 20 GiB
const MAX_ENTRY_BYTES: u64 = 8 * 1024 * 1024 * 1024; // 8 GiB
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024; // 1 MiB

/// Throttle restore progress events (same cadence as the export).
const PROGRESS_BYTES_STEP: u64 = 256 * 1024;
const PROGRESS_TIME_STEP: Duration = Duration::from_millis(100);

/// Serializes stage/confirm/cancel: a second prepare cannot overwrite the single
/// journal, and a stale cancel cannot race a confirm.
static RESTORE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Progress payload emitted on `restore-progress` (serialized camelCase).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RestoreProgress {
    phase: &'static str,
    current_bytes: u64,
    total_bytes: u64,
}

/// Preview returned to the frontend after a successful staging (camelCase).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RestorePreview {
    created_at: u64,
    app_version: String,
    format_version: u32,
    file_count: u64,
    counts: Counts,
}

/// Row counts per entity (camelCase).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Counts {
    patterns: u64,
    fabrics: u64,
    projects: u64,
    files: u64,
    #[serde(default)]
    knowledge: u64,
}

/// Result of the desktop picker: the staged job id plus its preview (camelCase).
///
/// The chosen file path is never returned; only the generated job id, which the
/// frontend passes back to {@link confirm_restore} / {@link cancel_restore}.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PickedRestore {
    job_id: String,
    preview: RestorePreview,
}

/// Manifest as read from the archive (its export shape). Extra fields are ignored.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format_id: String,
    format_version: u32,
    app_version: String,
    created_at: u64,
    migration_version: Option<String>,
    file_count: u64,
    counts: Counts,
}

/// Journal lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum JournalState {
    /// Staged and validated; waiting for user confirmation.
    Prepared,
    /// Confirmed; activation happens at the next startup.
    Confirmed,
}

/// Pending-restore journal persisted in the app data dir.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Journal {
    state: JournalState,
    job_id: String,
    staging_dir: String,
    rollback_dir: String,
    created_at: u64,
}

/// Emits throttled `restore-progress` events for one phase.
struct ProgressThrottle {
    last_phase: &'static str,
    last_bytes: u64,
    last_at: Instant,
}

impl ProgressThrottle {
    fn new() -> Self {
        Self {
            last_phase: "",
            last_bytes: 0,
            last_at: Instant::now(),
        }
    }

    fn maybe_emit(
        &mut self,
        app: &AppHandle,
        phase: &'static str,
        current: u64,
        total: u64,
        force: bool,
    ) {
        // Always emit the first event of a new phase.
        let phase_due = phase != self.last_phase;
        let bytes_due =
            current.saturating_sub(self.last_bytes) >= PROGRESS_BYTES_STEP;
        let time_due = self.last_at.elapsed() >= PROGRESS_TIME_STEP;
        if !force && !phase_due && !bytes_due && !time_due {
            return;
        }
        self.last_phase = phase;
        self.last_bytes = current;
        self.last_at = Instant::now();
        emit_progress(app, phase, current, total);
    }
}

/// Emit a `restore-progress` event, logging (not failing) on emit errors.
fn emit_progress(
    app: &AppHandle,
    phase: &'static str,
    current: u64,
    total: u64,
) {
    let payload = RestoreProgress {
        phase,
        current_bytes: current,
        total_bytes: total,
    };
    if let Err(e) = app.emit("restore-progress", payload) {
        log::warn!("restore: cannot emit progress ({phase}): {e}");
    }
}

/// Strict UUID-shape validator (equivalent to `^[0-9a-fA-F-]{36}$`).
fn is_valid_job_id(id: &str) -> bool {
    id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// Whether `rel` is a canonical, relative, forward-slash path with no traversal.
///
/// Rejects absolute paths, `..`, `.` components, empty components and backslashes.
fn is_safe_relative(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with('/') || rel.contains('\\') {
        return false;
    }
    rel.split('/')
        .all(|c| !c.is_empty() && c != "." && c != "..")
}

/// Whether `rel` is one of the expected top-level archive entries.
///
/// Allowed: `manifest.json`, `iron_thread.db`, `settings.json`, and
/// `media/<fabric|project|pattern|pattern-thumbs|person|knowledge>/…`.
fn is_allowed_entry(rel: &str) -> bool {
    match rel {
        MANIFEST_NAME | DB_NAME | SETTINGS_NAME => true,
        _ => match rel.split_once('/') {
            Some(("media", rest)) => {
                rest.split_once('/').is_some_and(|(sub, name)| {
                    MEDIA_SUBDIRS.contains(&sub)
                        && !name.is_empty()
                        && !name.contains('/')
                })
            }
            _ => false,
        },
    }
}

pub(super) fn is_allowed_media_path(path: &str) -> bool {
    is_safe_relative(path) && is_allowed_entry(&format!("media/{path}"))
}

/// The ordered list of migration names the running app knows about.
fn migration_registry() -> Vec<String> {
    use migration::MigratorTrait;
    migration::Migrator::migrations()
        .iter()
        .map(|m| m.name().to_string())
        .collect()
}

/// Whether the backup's migration history is consistent with the app registry.
///
/// Rejects an unknown version or a history that introduces migrations the app does
/// not know (i.e. the backup is newer). Older schemas are fine.
fn migration_is_compatible(applied: &[String]) -> bool {
    let registry = migration_registry();
    applied
        .iter()
        .all(|v| registry.iter().any(|known| known == v))
}

/// Remove a path (file or dir), ignoring "not found".
fn remove_quiet(path: &Path) {
    if path.is_dir() {
        fs::remove_dir_all(path).ok();
    } else {
        fs::remove_file(path).ok();
    }
}

/// Remove a directory only if it exists and is empty (ignoring errors).
fn remove_dir_if_empty(path: &Path) {
    if path.is_dir() {
        // `remove_dir` fails on a non-empty dir, which is exactly what we want.
        fs::remove_dir(path).ok();
    }
}

/// Escape single quotes for interpolation into a SQL string literal.
fn escape_sql_literal(value: &str) -> String {
    value.replace('\'', "''")
}

/// Remove a job's staging + rollback dirs and prune the shared parent dirs when empty,
/// so `.restore-staging` / `.restore-rollback` do not accumulate per-job leftovers.
fn cleanup_job_dirs(journal: &Journal) {
    let staging = PathBuf::from(&journal.staging_dir);
    let rollback = PathBuf::from(&journal.rollback_dir);
    remove_quiet(&staging);
    remove_quiet(&rollback);
    if let Some(parent) = staging.parent() {
        remove_dir_if_empty(parent);
    }
    if let Some(parent) = rollback.parent() {
        remove_dir_if_empty(parent);
    }
}

/// fsync a file at `path` (best effort, error on real failure).
fn fsync_file(path: &Path) -> Result<(), MyError> {
    File::open(path)?.sync_all()?;
    Ok(())
}

/// fsync a directory so a rename inside it is durable.
fn fsync_dir(path: &Path) -> Result<(), MyError> {
    // Opening a directory read-only and syncing is how rename durability is achieved
    // on Unix; on other platforms it may be a no-op, which is acceptable.
    match File::open(path) {
        Ok(f) => f.sync_all().map_err(MyError::from),
        Err(e) => {
            log::warn!("restore: cannot fsync dir {}: {}", path.display(), e);
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------
// Journal
// ---------------------------------------------------------------------------

fn journal_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join(JOURNAL_FILE)
}

/// Read the journal, treating a missing file as "no pending restore".
fn read_journal(app_data_dir: &Path) -> Result<Option<Journal>, MyError> {
    let path = journal_path(app_data_dir);
    match fs::read(&path) {
        Ok(bytes) => {
            let journal: Journal =
                serde_json::from_slice(&bytes).map_err(|e| {
                    MyError::Validation(format!("corrupt restore journal: {e}"))
                })?;
            Ok(Some(journal))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Write the journal durably: temp file + rename + fsync file and directory.
fn write_journal(
    app_data_dir: &Path,
    journal: &Journal,
) -> Result<(), MyError> {
    let path = journal_path(app_data_dir);
    let tmp = app_data_dir.join(format!("{JOURNAL_FILE}.tmp"));
    let json = serde_json::to_vec_pretty(journal).map_err(|e| {
        MyError::Validation(format!("journal serialize failed: {e}"))
    })?;
    {
        let mut f = File::create(&tmp)?;
        f.write_all(&json)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, &path)?;
    fsync_dir(app_data_dir)?;
    Ok(())
}

/// Delete the journal and fsync the directory.
fn remove_journal(app_data_dir: &Path) -> Result<(), MyError> {
    remove_quiet(&journal_path(app_data_dir));
    fsync_dir(app_data_dir)?;
    Ok(())
}

/// Reject a new stage while any restore is already pending (prepared or confirmed).
fn ensure_no_pending(journal: Option<&Journal>) -> Result<(), MyError> {
    if journal.is_some() {
        return Err(MyError::Validation(
            "a restore is already pending; confirm or cancel it first".into(),
        ));
    }
    Ok(())
}

/// Reject a confirm/cancel whose job id does not match the pending journal, so a
/// stale request can never touch a different job.
fn ensure_job_matches(journal: &Journal, job_id: &str) -> Result<(), MyError> {
    if journal.job_id != job_id {
        return Err(MyError::Validation(
            "restore job id does not match the pending restore".into(),
        ));
    }
    Ok(())
}

/// Persist a `prepared` journal for a staged job (durable before the preview is shown).
fn write_prepared_journal(
    app_data_dir: &Path,
    job_id: &str,
    staging_dir: &Path,
    rollback_dir: &Path,
) -> Result<(), MyError> {
    let journal = Journal {
        state: JournalState::Prepared,
        job_id: job_id.to_string(),
        staging_dir: staging_dir.to_string_lossy().into_owned(),
        rollback_dir: rollback_dir.to_string_lossy().into_owned(),
        created_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    };
    write_journal(app_data_dir, &journal)
}

// ---------------------------------------------------------------------------
// Extraction (untrusted)
// ---------------------------------------------------------------------------

/// Core extraction with a progress callback (testable without a Tauri app handle).
///
/// Reads from an already-opened handle so the caller can drop the chosen path right
/// after opening (the path is never retained or exposed).
fn extract_archive_into(
    file: File,
    staging_dir: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<(u64, u64), MyError> {
    let reader = xz_native::XzReader::new(std::io::BufReader::new(file));
    let mut tar = tar::Archive::new(reader);
    // We validate entry types ourselves; do not let tar strip `..` silently.
    tar.set_ignore_zeros(false);

    on_progress(0, 0);

    let mut entries_seen = 0usize;
    let mut total_written = 0u64;
    let mut manifest_bytes = 0u64;
    let mut seen = std::collections::HashSet::<String>::new();
    let mut seen_lower = std::collections::HashSet::<String>::new();

    for entry in tar.entries().map_err(map_tar_err)? {
        let mut entry = entry.map_err(map_tar_err)?;
        entries_seen += 1;
        if entries_seen > MAX_ENTRIES {
            return Err(MyError::Validation(
                "archive has too many entries".into(),
            ));
        }

        let entry_type = entry.header().entry_type();
        // Directories are implied by file paths (the export writes only files); reject
        // everything that is not a regular file to keep the guard simple.
        if !entry_type.is_file() {
            return Err(MyError::Validation(format!(
                "archive entry is not a regular file: {entry_type:?}"
            )));
        }

        let rel = entry
            .path()
            .map_err(map_tar_err)?
            .to_string_lossy()
            .into_owned();
        if !is_safe_relative(&rel) {
            return Err(MyError::Validation(format!(
                "unsafe archive path: {rel}"
            )));
        }
        if !is_allowed_entry(&rel) {
            return Err(MyError::Validation(format!(
                "unexpected archive entry: {rel}"
            )));
        }
        if !seen.insert(rel.clone()) {
            return Err(MyError::Validation(format!(
                "duplicate archive entry: {rel}"
            )));
        }
        if !seen_lower.insert(rel.to_lowercase()) {
            return Err(MyError::Validation(format!(
                "case-colliding archive entry: {rel}"
            )));
        }

        let entry_size = entry.header().size().map_err(map_tar_err)?;
        if entry_size > MAX_ENTRY_BYTES {
            return Err(MyError::Validation(format!(
                "archive entry too large: {rel}"
            )));
        }
        if rel == MANIFEST_NAME && entry_size > MAX_MANIFEST_BYTES {
            return Err(MyError::Validation("manifest too large".into()));
        }
        total_written = total_written.saturating_add(entry_size);
        if total_written > MAX_TOTAL_BYTES {
            return Err(MyError::Validation(
                "archive exceeds the total size limit".into(),
            ));
        }

        let dest = staging_dir.join(&rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        // Copy manually (not `unpack`) so nothing escapes the staging dir and the
        // bytes are bounded even if the header lies about the size.
        let written = copy_bounded(&mut entry, &dest, MAX_ENTRY_BYTES)?;
        if rel == MANIFEST_NAME {
            manifest_bytes = written;
        }
        on_progress(total_written, 0);
    }

    // Consume the xz footer/checksum: a damaged archive must fail here, not silently.
    // `entries()` stops at the tar EOF; reading the rest validates the xz stream and
    // rejects an oversized decompressed tail (see {@link drain_reader}).
    drain_reader(tar.into_inner())?;

    on_progress(total_written, total_written);

    // The manifest, DB and settings are mandatory.
    for required in [MANIFEST_NAME, DB_NAME] {
        if !seen.contains(required) {
            return Err(MyError::Validation(format!(
                "archive is missing {required}"
            )));
        }
    }
    Ok((manifest_bytes, total_written))
}

/// Copy `reader` to `dest`, refusing to write more than `limit` bytes.
fn copy_bounded(
    reader: &mut impl Read,
    dest: &Path,
    limit: u64,
) -> Result<u64, MyError> {
    let mut out = File::create(dest)?;
    let mut buf = [0u8; 64 * 1024];
    let mut written = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        written = written.saturating_add(n as u64);
        if written > limit {
            return Err(MyError::Validation(
                "archive entry larger than its declared size".into(),
            ));
        }
        out.write_all(&buf[..n])?;
    }
    Ok(written)
}

/// Read the remainder of the (xz) reader to force checksum/footer validation.
///
/// A valid archive only has tar end-of-archive padding after the last entry, so a
/// large decompressed tail is rejected: it would otherwise let a crafted archive
/// burn unbounded CPU/time without writing anything to disk.
fn drain_reader(mut reader: impl Read) -> Result<(), MyError> {
    /// Tar EOF padding is at most one 10 KiB record; 1 MiB is a generous bound.
    const MAX_TAIL_BYTES: u64 = 1024 * 1024;
    let mut sink = [0u8; 64 * 1024];
    let mut drained = 0u64;
    loop {
        let n = reader.read(&mut sink)?;
        if n == 0 {
            return Ok(());
        }
        drained += n as u64;
        if drained > MAX_TAIL_BYTES {
            return Err(MyError::Validation(
                "archive has an oversized trailing tail".into(),
            ));
        }
    }
}

/// Map a tar error into a validation error (kept distinct from IO failures).
fn map_tar_err(e: std::io::Error) -> MyError {
    MyError::Validation(format!("invalid archive: {e}"))
}

// ---------------------------------------------------------------------------
// Staged DB validation
// ---------------------------------------------------------------------------

/// Open a SQLite file read-only (no creation) with a single connection.
pub(super) async fn open_readonly(
    db_path: &Path,
) -> Result<DatabaseConnection, MyError> {
    let url = format!("sqlite:{}?mode=ro", db_path.display());
    let mut opt = ConnectOptions::new(url);
    opt.max_connections(1);
    opt.sqlx_logging(false);
    Ok(Database::connect(opt).await?)
}

/// Open a SQLite file read-write (existing file only) with a single connection.
async fn open_readwrite(db_path: &Path) -> Result<DatabaseConnection, MyError> {
    let url = format!("sqlite:{}?mode=rw", db_path.display());
    let mut opt = ConnectOptions::new(url);
    opt.max_connections(1);
    opt.sqlx_logging(false);
    Ok(Database::connect(opt).await?)
}

/// Run `PRAGMA integrity_check` and `PRAGMA foreign_key_check`; both must be clean.
async fn check_db_integrity(db: &DatabaseConnection) -> Result<(), MyError> {
    let row = db
        .query_one_raw(Statement::from_string(
            DatabaseBackend::Sqlite,
            "PRAGMA integrity_check".to_owned(),
        ))
        .await?
        .ok_or_else(|| {
            MyError::Validation("integrity_check returned nothing".into())
        })?;
    let result: String = row.try_get("", "integrity_check")?;
    if result != "ok" {
        return Err(MyError::Validation(format!("integrity_check: {result}")));
    }

    let fk = db
        .query_all_raw(Statement::from_string(
            DatabaseBackend::Sqlite,
            "PRAGMA foreign_key_check".to_owned(),
        ))
        .await?;
    if !fk.is_empty() {
        return Err(MyError::Validation(
            "foreign_key_check found violations".into(),
        ));
    }
    Ok(())
}

/// The object names (tables, views, triggers, indices) defined in the schema.
async fn schema_objects(
    db: &DatabaseConnection,
) -> Result<Vec<(String, String)>, MyError> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT type, name FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'"
                .to_owned(),
        ))
        .await?;
    let mut out = Vec::new();
    for row in rows {
        let ty: String = row.try_get("", "type")?;
        let name: String = row.try_get("", "name")?;
        out.push((ty, name));
    }
    Ok(out)
}

/// Whether the staged schema looks like a real Iron Thread DB and nothing else:
/// the expected tables must exist and no triggers/views may be present.
async fn validate_schema(db: &DatabaseConnection) -> Result<(), MyError> {
    const EXPECTED_TABLES: [&str; 8] = [
        "fabric",
        "project",
        "pattern",
        "file",
        "kind_of_fabric",
        "fabric_x_project",
        "pattern_x_project",
        "seaql_migrations",
    ];
    let objects = schema_objects(db).await?;
    for (ty, name) in &objects {
        match ty.as_str() {
            "table" => {}
            "trigger" | "view" => {
                return Err(MyError::Validation(format!(
                    "unexpected {ty} in backup: {name}"
                )));
            }
            // Indices are legitimate (migrations create them); other types are not.
            "index" => {}
            other => {
                return Err(MyError::Validation(format!(
                    "unexpected schema object ({other}): {name}"
                )));
            }
        }
    }
    let tables: std::collections::HashSet<&str> = objects
        .iter()
        .filter(|(ty, _)| ty == "table")
        .map(|(_, name)| name.as_str())
        .collect();
    for expected in EXPECTED_TABLES {
        if !tables.contains(expected) {
            return Err(MyError::Validation(format!(
                "backup is missing table: {expected}"
            )));
        }
    }
    Ok(())
}

/// The migration versions recorded in the staged DB, in registry order.
async fn applied_migrations(
    db: &DatabaseConnection,
) -> Result<Vec<String>, MyError> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT version FROM seaql_migrations".to_owned(),
        ))
        .await?;
    let mut versions = Vec::new();
    for row in rows {
        versions.push(row.try_get::<String>("", "version")?);
    }
    Ok(versions)
}

/// Collect the stored `file` paths, validating each like a tar path.
///
/// Absolute paths are rejected outright (the DB is untrusted); every relative path
/// must be safe, allowed and present under the staging `media/` tree.
async fn validate_stored_media_paths(
    db: &DatabaseConnection,
    staging_dir: &Path,
) -> Result<u64, MyError> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DatabaseBackend::Sqlite,
            format!("SELECT path, preview_path FROM {table}", table = "file"),
        ))
        .await?;
    let mut count = 0u64;
    for row in rows {
        count += 1;
        let path: String = row.try_get("", "path")?;
        let preview: Option<String> = row.try_get("", "preview_path").ok();

        for stored in std::iter::once(&path).chain(preview.as_ref()) {
            if Path::new(stored).is_absolute() {
                return Err(MyError::Validation(format!(
                    "backup stores an absolute path: {stored}"
                )));
            }
            if !is_allowed_media_path(stored) {
                return Err(MyError::Validation(format!(
                    "backup stores an unsafe media path: {stored}"
                )));
            }
            if !staging_dir.join("media").join(stored).is_file() {
                return Err(MyError::Validation(format!(
                    "backup is missing referenced file: {stored}"
                )));
            }
        }
    }
    Ok(count)
}

/// Validate the manifest against the format contract.
fn validate_manifest(manifest: &Manifest) -> Result<(), MyError> {
    if manifest.format_id != FORMAT_ID {
        return Err(MyError::Validation(format!(
            "unknown backup format: {}",
            manifest.format_id
        )));
    }
    if manifest.format_version != SUPPORTED_FORMAT_VERSION {
        return Err(MyError::Validation(format!(
            "unsupported backup version: {}",
            manifest.format_version
        )));
    }
    Ok(())
}

async fn validate_restored_knowledge(
    db: &DatabaseConnection,
    media_root: &Path,
) -> Result<(), MyError> {
    use crate::entities::prelude::File as FileEntity;
    use sea_orm::EntityTrait;
    let files = FileEntity::find().all(db).await?;
    knowledge::validate_snapshot(db, &files, media_root).await
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Stage and validate a picked backup, returning a preview for the user to confirm.
///
/// `job_id` must be a UUID; the archive is read from `<cache>/restore-inbox/<job_id>.tar.xz`.
/// The live DB is untouched until a confirmed restart activates the staged set.
#[tauri::command]
pub async fn import_backup(
    _state: State<'_, DbState>,
    app: AppHandle,
    job_id: String,
) -> Result<RestorePreview, MyError> {
    let _guard = RESTORE_LOCK.lock().await;
    if !is_valid_job_id(&job_id) {
        return Err(MyError::Validation("invalid restore job id".into()));
    }
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))?;
    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| MyError::Validation(format!("no cache dir: {e}")))?;
    let archive = inbox_archive_path(&cache_dir, &job_id);
    if !archive.is_file() {
        return Err(MyError::Validation("restore archive not found".into()));
    }
    // Never overwrite a pending restore with a second prepare.
    ensure_no_pending(read_journal(&app_data_dir)?.as_ref())?;

    let staging_dir = app_data_dir.join(STAGING_DIR).join(&job_id);
    let rollback_dir = app_data_dir.join(ROLLBACK_DIR).join(&job_id);

    // Open off the async worker; this is a regular file we staged ourselves.
    let file = tokio::task::block_in_place(|| File::open(&archive))?;

    // Throttle so a large extraction/copy does not spam the webview.
    let throttle = std::sync::Mutex::new(ProgressThrottle::new());
    let result =
        stage_and_validate(file, &staging_dir, &mut |phase, cur, total| {
            if let Ok(mut t) = throttle.lock() {
                t.maybe_emit(&app, phase, cur, total, cur >= total);
            }
        })
        .await;

    match result {
        Ok(preview) => {
            if let Err(e) = write_prepared_journal(
                &app_data_dir,
                &job_id,
                &staging_dir,
                &rollback_dir,
            ) {
                remove_quiet(&staging_dir);
                return Err(e);
            }
            Ok(preview)
        }
        Err(e) => {
            remove_quiet(&staging_dir);
            Err(e)
        }
    }
}

/// Extract, validate and prepare the staged set. On error the caller removes staging.
///
/// `on_progress` receives `(phase, currentBytes, totalBytes)` — an `AppHandle` is not
/// needed, so this is testable headlessly.
async fn stage_and_validate(
    file: File,
    staging_dir: &Path,
    on_progress: &mut (dyn FnMut(&'static str, u64, u64) + Send),
) -> Result<RestorePreview, MyError> {
    // Fresh staging dir, then strict extraction.
    remove_quiet(staging_dir);
    fs::create_dir_all(staging_dir)?;
    on_progress("extract", 0, 0);
    // Extraction is blocking (the archive is untrusted and can be large); keep it off
    // the async worker. The caller already opened and validated the handle.
    tokio::task::block_in_place(|| {
        extract_archive_into(file, staging_dir, &mut |cur, total| {
            on_progress("extract", cur, total);
        })
    })?;

    // Manifest.
    on_progress("validate", 0, 0);
    let manifest_bytes = fs::read(staging_dir.join(MANIFEST_NAME))?;
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| MyError::Validation(format!("invalid manifest: {e}")))?;
    validate_manifest(&manifest)?;
    if let Some(v) = &manifest.migration_version {
        if !migration_is_compatible(std::slice::from_ref(v)) {
            return Err(MyError::Validation(format!(
                "backup migration {v} is newer than this app"
            )));
        }
    }

    // Staged DB as untrusted input.
    let staged_db = staging_dir.join(DB_NAME);
    let db = open_readonly(&staged_db).await?;
    check_db_integrity(&db).await?;
    validate_schema(&db).await?;
    let applied = applied_migrations(&db).await?;
    if !migration_is_compatible(&applied) {
        db.close().await.ok();
        return Err(MyError::Validation(
            "backup migration history is unknown to this app".into(),
        ));
    }
    let media_files = validate_stored_media_paths(&db, staging_dir).await?;
    // Close the read-only connection before migrating (the migration must write).
    db.close().await?;

    // Migrate the staged DB to the current schema, then re-check integrity.
    on_progress("migrate", 0, 0);
    {
        use migration::MigratorTrait;
        let rw = open_readwrite(&staged_db).await?;
        migration::Migrator::up(&rw, None).await?;
        check_db_integrity(&rw).await?;
        validate_schema(&rw).await?;
        validate_restored_knowledge(&rw, &staging_dir.join("media")).await?;
        rw.close().await?; // close before activation
    }
    fsync_file(&staged_db)?;

    on_progress("done", 0, 0);
    log::info!("import_backup: staged {} media file(s)", media_files);

    Ok(RestorePreview {
        created_at: manifest.created_at,
        app_version: manifest.app_version,
        format_version: manifest.format_version,
        file_count: manifest.file_count,
        counts: manifest.counts,
    })
}

/// Confirm and immediately activate the staged restore **in-process**.
///
/// The journal is marked `confirmed` durably first (crash safety). Activation then
/// copies the staged data over the live data while the connection stays open (no
/// process restart, no DB file swap); see {@link activate_in_place}. If the current
/// process is killed mid-activation, the durable `confirmed` journal makes the next
/// startup run {@link recover_pending_restore} (file-swap safety net).
///
/// Returns `Ok(true)` on success, `Err` after a rollback back to the original data.
///
/// `job_id` must match the pending journal, so a stale confirm cannot activate a
/// different job.
#[tauri::command]
pub async fn confirm_restore(
    app: AppHandle,
    state: State<'_, DbState>,
    job_id: String,
) -> Result<bool, MyError> {
    let _guard = RESTORE_LOCK.lock().await;
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))?;

    confirm_staged_restore(&app_data_dir, &state.db, &job_id, |id| {
        cleanup_inbox(&app, id);
    })
    .await
}

async fn confirm_staged_restore(
    app_data_dir: &Path,
    db: &DatabaseConnection,
    job_id: &str,
    cleanup_source: impl FnOnce(&str) + Send,
) -> Result<bool, MyError> {
    let mut journal = read_journal(app_data_dir)?
        .ok_or_else(|| MyError::Validation("no pending restore".into()))?;
    ensure_job_matches(&journal, job_id)?;
    if journal.state != JournalState::Prepared {
        return Err(MyError::Validation(
            "restore is not in a confirmable state".into(),
        ));
    }
    // Prepare against the latest live counter, not the counter when the file
    // picker opened. A failure at this point cannot modify live data.
    initialize_legacy_sync(db, &Path::new(&journal.staging_dir).join(DB_NAME))
        .await?;
    journal.state = JournalState::Confirmed;
    // Durable first: if we crash during activation the next startup recovers.
    write_journal(app_data_dir, &journal)?;

    match activate_in_place(app_data_dir, &journal, db).await {
        Ok(()) => {
            log::info!(
                "confirm_restore: activated restore {} in-process",
                journal.job_id
            );
            cleanup_job_dirs(&journal);
            cleanup_source(&journal.job_id);
            remove_journal(app_data_dir)?;
            Ok(true)
        }
        Err(failure) => {
            // Only the rollback decides whether the originals are back. If it was
            // incomplete, preserve the journal + backups so the next startup fails
            // closed instead of silently continuing with broken data.
            if failure.original_intact {
                log::error!(
                    "confirm_restore: activation failed, rolled back to original data: {}",
                    failure.source
                );
                cleanup_job_dirs(&journal);
                cleanup_source(&journal.job_id);
                remove_journal(app_data_dir)?;
                Err(MyError::Validation(format!(
                    "restore failed and was rolled back: {}",
                    failure.source
                )))
            } else {
                log::error!(
                    "confirm_restore: rollback incomplete, preserving journal and backups: {}",
                    failure.source
                );
                Err(MyError::Validation(format!(
                    "restore failed and could not be fully rolled back; a restart is required: {}",
                    failure.source
                )))
            }
        }
    }
}

async fn initialize_legacy_sync(
    live: &DatabaseConnection,
    staged_path: &Path,
) -> Result<(), MyError> {
    use crate::entities::{device, prelude::Device};
    use sea_orm::{
        ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter,
        TransactionTrait,
    };
    let staged = open_readwrite(staged_path).await?;
    let txn = staged.begin().await?;
    let local_device =
        || Device::find().filter(device::Column::IsLocal.eq(true));
    if local_device().one(&txn).await?.is_none() {
        let current = local_device().one(live).await?.ok_or_else(|| {
            MyError::Validation(
                "no live local device row for legacy restore".into(),
            )
        })?;
        let active: device::ActiveModel = current.into();
        active.insert(&txn).await?;
        crate::sync::backfill::backfill_in_transaction(&txn).await?;
        txn.commit().await?;
        staged.close().await?;
        fsync_file(staged_path)?;
    }
    Ok(())
}

/// Cancel a prepared (not yet confirmed) restore: remove staging + journal.
///
/// `job_id` must match the pending journal, so a stale cancel cannot discard a
/// different job.
#[tauri::command]
pub async fn cancel_restore(
    app: AppHandle,
    job_id: String,
) -> Result<(), MyError> {
    let _guard = RESTORE_LOCK.lock().await;
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))?;

    let Some(journal) = read_journal(&app_data_dir)? else {
        return Ok(());
    };
    ensure_job_matches(&journal, &job_id)?;
    if journal.state == JournalState::Confirmed {
        return Err(MyError::Validation(
            "restore is already confirmed and cannot be cancelled".into(),
        ));
    }
    remove_quiet(Path::new(&journal.staging_dir));
    // Prune the shared parent dir if it is now empty.
    if let Some(parent) = Path::new(&journal.staging_dir).parent() {
        remove_dir_if_empty(parent);
    }
    // Clean only this job's staged inbox archive, never other jobs' files.
    cleanup_inbox(&app, &journal.job_id);
    remove_journal(&app_data_dir)?;
    log::info!(
        "cancel_restore: discarding staged restore {}",
        journal.job_id
    );
    Ok(())
}

/// Pick a backup archive with the native desktop dialog, stage and validate it, and
/// return the generated job id plus its preview (or `None` when the user cancels).
///
/// Desktop-only: the frontend never sees or supplies the file path; the backend opens
/// the chosen regular file, drops the path, and reads from the handle. The live DB is
/// untouched until a matching {@link confirm_restore}.
#[tauri::command]
pub async fn pick_restore_backup(
    app: AppHandle,
) -> Result<Option<PickedRestore>, MyError> {
    pick_restore_backup_impl(app).await
}

/// Desktop implementation: native open dialog + staged validation.
#[cfg(desktop)]
async fn pick_restore_backup_impl(
    app: AppHandle,
) -> Result<Option<PickedRestore>, MyError> {
    let _guard = RESTORE_LOCK.lock().await;
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))?;
    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| MyError::Validation(format!("no cache dir: {e}")))?;
    // Never overwrite a pending restore with a second prepare.
    ensure_no_pending(read_journal(&app_data_dir)?.as_ref())?;

    let Some(path) = pick_restore_path(&app).await else {
        return Ok(None);
    };
    // Open + validate the chosen source, then drop the path: the handle is all we keep.
    let file = open_desktop_source(&path, &app_data_dir, &cache_dir)?;
    drop(path);

    let job_id = uuid::Uuid::new_v4().to_string();
    let staging_dir = app_data_dir.join(STAGING_DIR).join(&job_id);
    let rollback_dir = app_data_dir.join(ROLLBACK_DIR).join(&job_id);

    let throttle = std::sync::Mutex::new(ProgressThrottle::new());
    let result =
        stage_and_validate(file, &staging_dir, &mut |phase, cur, total| {
            if let Ok(mut t) = throttle.lock() {
                t.maybe_emit(&app, phase, cur, total, cur >= total);
            }
        })
        .await;

    match result {
        Ok(preview) => {
            if let Err(e) = write_prepared_journal(
                &app_data_dir,
                &job_id,
                &staging_dir,
                &rollback_dir,
            ) {
                remove_quiet(&staging_dir);
                return Err(e);
            }
            Ok(Some(PickedRestore { job_id, preview }))
        }
        Err(e) => {
            remove_quiet(&staging_dir);
            Err(e)
        }
    }
}

/// Mobile has no native open dialog; the frontend stages into the inbox and calls
/// {@link import_backup} instead.
#[cfg(not(desktop))]
async fn pick_restore_backup_impl(
    _app: AppHandle,
) -> Result<Option<PickedRestore>, MyError> {
    Err(MyError::Validation(
        "picking a backup file is only supported on desktop".into(),
    ))
}

/// Show the native "Open" dialog and return the chosen path (`None` on cancel).
#[cfg(desktop)]
async fn pick_restore_path(app: &AppHandle) -> Option<PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("Backup archive", &["tar.xz"])
        .pick_file(move |path| {
            let _ = tx.send(path.and_then(|p| p.into_path().ok()));
        });
    rx.await.ok().flatten()
}

/// Open and validate the desktop-chosen backup source.
///
/// Rejects a source that resolves inside the app data/cache dirs: activation swaps or
/// deletes those, so the file could vanish mid-extraction. The path is canonicalized
/// first (symlinks resolved), then the handle is opened with `O_NONBLOCK` on Unix so a
/// FIFO can never block while the restore lock is held. The **opened handle** is
/// validated (not the path), so there is no check-then-open race. The source is never
/// mutated.
#[cfg(desktop)]
fn open_desktop_source(
    path: &Path,
    app_data_dir: &Path,
    cache_dir: &Path,
) -> Result<File, MyError> {
    let canonical = fs::canonicalize(path).map_err(|e| {
        MyError::Validation(format!("cannot open the selected backup: {e}"))
    })?;
    for root in [app_data_dir, cache_dir] {
        let root =
            fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        if canonical.starts_with(&root) {
            return Err(MyError::Validation(
                "the selected backup is inside the app's own storage and cannot be restored"
                    .into(),
            ));
        }
    }

    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // O_NONBLOCK: a FIFO opens immediately instead of blocking the restore lock.
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(&canonical).map_err(|e| {
        MyError::Validation(format!("cannot open the selected backup: {e}"))
    })?;
    if !file.metadata()?.is_file() {
        return Err(MyError::Validation(
            "the selected backup is not a regular file".into(),
        ));
    }
    Ok(file)
}

// ---------------------------------------------------------------------------
// Startup recovery / activation
// ---------------------------------------------------------------------------

/// The managed live set that activation swaps: DB (+ sidecars), media dirs, settings.
fn managed_entries(app_data_dir: &Path) -> Vec<PathBuf> {
    let mut entries = vec![
        app_data_dir.join(DB_NAME),
        app_data_dir.join(format!("{DB_NAME}-wal")),
        app_data_dir.join(format!("{DB_NAME}-shm")),
        app_data_dir.join(SETTINGS_NAME),
    ];
    for sub in MEDIA_SUBDIRS {
        entries.push(app_data_dir.join(sub));
    }
    entries
}

/// The staged counterparts to promote into the app data dir.
fn staged_entries(staging_dir: &Path) -> Vec<PathBuf> {
    let mut entries =
        vec![staging_dir.join(DB_NAME), staging_dir.join(SETTINGS_NAME)];
    for sub in MEDIA_SUBDIRS {
        entries.push(staging_dir.join("media").join(sub));
    }
    entries
}

/// Recover from an interrupted/finished restore. MUST run before migrations.
///
/// This is the **startup safety net**: the normal confirm path activates in-process
/// ({@link activate_in_place}); if the process was killed mid-activation the durable
/// `confirmed` journal is still present, and this file-swap path finishes the job.
///
/// - no journal → no-op
/// - `prepared` → discard (user never confirmed)
/// - `confirmed` → activate with rollback; fail closed on any uncertainty
pub fn recover_pending_restore(app: &AppHandle) -> Result<(), MyError> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))?;

    let Some(journal) = read_journal(&app_data_dir)? else {
        return Ok(());
    };

    match journal.state {
        JournalState::Prepared => {
            log::info!(
                "recover_pending_restore: discarding unconfirmed restore {}",
                journal.job_id
            );
            cleanup_job_dirs(&journal);
            remove_journal(&app_data_dir)?;
            Ok(())
        }
        JournalState::Confirmed => {
            let rollback_dir = PathBuf::from(&journal.rollback_dir);
            // Fault boundary: a prior activation may have been killed after moving the
            // originals aside. `activate` clears the rollback dir first, so re-running it
            // would destroy those sole originals. Fail closed and preserve everything.
            ensure_recovery_safe(&journal)?;

            match activate(&app_data_dir, &journal) {
                Ok(()) => {
                    log::info!(
                        "recover_pending_restore: activated restore {}",
                        journal.job_id
                    );
                    // Cleanup after a successful swap.
                    cleanup_job_dirs(&journal);
                    cleanup_inbox(app, &journal.job_id);
                    remove_journal(&app_data_dir)?;
                    Ok(())
                }
                Err(e) => {
                    // `activate` moves the originals back on rollback; artifacts left in
                    // the rollback dir mean the rollback was incomplete. Preserve the
                    // journal + backups then, so the next startup fails closed instead of
                    // continuing with broken data. An inspection error also preserves.
                    if rollback_has_artifacts(&rollback_dir).unwrap_or(true) {
                        log::error!(
                            "recover_pending_restore: rollback incomplete, preserving journal and backups: {e}"
                        );
                    } else {
                        log::error!(
                            "recover_pending_restore: activation failed, rolled back: {e}"
                        );
                        cleanup_job_dirs(&journal);
                        cleanup_inbox(app, &journal.job_id);
                        remove_journal(&app_data_dir)?;
                    }
                    Err(MyError::Validation(format!("restore failed: {e}")))
                }
            }
        }
    }
}

/// Whether a rollback dir already holds artifacts from a prior (interrupted) activation.
///
/// Fails closed: only a missing path or a demonstrably empty directory counts as "no
/// artifacts". A symlink or an inspection error never counts as an empty directory.
fn rollback_has_artifacts(rollback_dir: &Path) -> Result<bool, MyError> {
    match fs::symlink_metadata(rollback_dir) {
        Ok(metadata) if metadata.file_type().is_symlink() => Ok(true),
        Ok(_) => Ok(fs::read_dir(rollback_dir)?.next().transpose()?.is_some()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(MyError::Validation(format!(
            "cannot inspect the restore rollback dir: {e}"
        ))),
    }
}

/// Fail closed when a `confirmed` journal already has rollback artifacts: a prior
/// activation was interrupted after moving the originals aside, so re-running
/// `activate` (which would clear the rollback dir) would destroy the sole originals.
fn ensure_recovery_safe(journal: &Journal) -> Result<(), MyError> {
    if rollback_has_artifacts(Path::new(&journal.rollback_dir))? {
        return Err(MyError::Validation(
            "restore recovery found prior rollback artifacts; refusing to activate and preserving all data"
                .into(),
        ));
    }
    Ok(())
}

/// Swap the staged set into place with a rollback dir; fail closed.
///
/// Steps: move live set → rollback; move staged set → live; verify the promoted DB
/// opens and passes `integrity_check`. On failure, restore the rollback set.
fn activate(app_data_dir: &Path, journal: &Journal) -> Result<(), MyError> {
    let staging_dir = PathBuf::from(&journal.staging_dir);
    let rollback_dir = PathBuf::from(&journal.rollback_dir);

    if !staging_dir.is_dir() {
        return Err(MyError::Validation(
            "staging directory is missing; refusing to activate".into(),
        ));
    }
    // Fail closed: the staged DB must exist before we touch the live data.
    if !staging_dir.join(DB_NAME).is_file() {
        return Err(MyError::Validation(
            "staged database is missing; refusing to activate".into(),
        ));
    }

    // The caller's `ensure_recovery_safe` already proved the rollback dir is empty or
    // missing, so never delete a pre-existing one here (it could hold sole originals).
    fs::create_dir_all(&rollback_dir)?;

    // 1. Move the current managed set into the rollback dir.
    let mut rolled_back: Vec<(PathBuf, PathBuf)> = Vec::new();
    for live in managed_entries(app_data_dir) {
        if !live.exists() {
            continue;
        }
        let name = live.file_name().ok_or_else(|| {
            MyError::Validation("managed entry has no file name".into())
        })?;
        let dest = rollback_dir.join(name);
        fs::rename(&live, &dest)?;
        rolled_back.push((live, dest));
    }
    fsync_dir(app_data_dir)?;
    fsync_dir(&rollback_dir)?;

    // 2. Move the staged set into place.
    let mut promoted: Vec<(PathBuf, PathBuf)> = Vec::new();
    for staged in staged_entries(&staging_dir) {
        if !staged.exists() {
            continue;
        }
        let name = staged.file_name().ok_or_else(|| {
            MyError::Validation("staged entry has no name".into())
        })?;
        let dest = app_data_dir.join(name);
        if let Err(e) = fs::rename(&staged, &dest) {
            rollback(&rolled_back, &promoted);
            return Err(e.into());
        }
        promoted.push((dest, staged));
    }
    fsync_dir(app_data_dir)?;

    // 3. Verify the promoted DB before declaring success.
    if let Err(e) = verify_promoted_db(app_data_dir) {
        rollback(&rolled_back, &promoted);
        return Err(e);
    }
    Ok(())
}

/// Open the promoted DB and run `integrity_check`. A missing/empty DB fails closed.
fn verify_promoted_db(app_data_dir: &Path) -> Result<(), MyError> {
    let db_path = app_data_dir.join(DB_NAME);
    if !db_path.is_file() {
        return Err(MyError::Validation(
            "promoted database is missing after activation".into(),
        ));
    }
    tauri::async_runtime::block_on(async {
        let db = open_readonly(&db_path).await?;
        check_db_integrity(&db).await?;
        Ok::<(), MyError>(())
    })
}

/// Best-effort rollback: remove promoted files, move the rollback set back into place.
fn rollback(
    rolled_back: &[(PathBuf, PathBuf)],
    promoted: &[(PathBuf, PathBuf)],
) {
    for (live, _staged) in promoted {
        remove_quiet(live);
    }
    for (live, saved) in rolled_back {
        if saved.exists() {
            if let Err(e) = fs::rename(saved, live) {
                log::error!(
                    "restore rollback: cannot restore {}: {}",
                    live.display(),
                    e
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// In-process activation (used by `confirm_restore`)
// ---------------------------------------------------------------------------

/// A failed in-place activation plus whether the original data is intact.
///
/// `original_intact == false` means the rollback could not fully restore the
/// originals; the journal and rollback artifacts are then preserved so the next
/// startup fails closed instead of silently continuing with broken data.
#[derive(Debug)]
struct ActivationFailure {
    source: MyError,
    original_intact: bool,
}

/// Prep-phase failures never touch the live data, so the originals are still intact.
impl From<MyError> for ActivationFailure {
    fn from(source: MyError) -> Self {
        Self {
            source,
            original_intact: true,
        }
    }
}

/// Back up the live `settings.json` into the rollback dir, returning whether it existed.
///
/// Must run before any live mutation, so a failure leaves the originals intact.
fn backup_settings(
    live_settings: &Path,
    rollback_dir: &Path,
) -> Result<bool, MyError> {
    let had_settings = live_settings.is_file();
    if had_settings {
        fs::copy(live_settings, rollback_dir.join(SETTINGS_NAME))?;
    }
    Ok(had_settings)
}

/// Activate the staged restore in-place, keeping the live connection valid.
///
/// The live DB file is **not** replaced (the connection stays open), so the data is
/// copied table-by-table instead. The live settings and media dirs are snapshotted
/// into the rollback dir first, then the staged ones are moved into place. On any
/// failure everything is rolled back; the returned {@link ActivationFailure} reports
/// whether that rollback fully restored the originals.
async fn activate_in_place(
    app_data_dir: &Path,
    journal: &Journal,
    db: &DatabaseConnection,
) -> Result<(), ActivationFailure> {
    let staging_dir = PathBuf::from(&journal.staging_dir);
    let rollback_dir = PathBuf::from(&journal.rollback_dir);

    if !staging_dir.is_dir() || !staging_dir.join(DB_NAME).is_file() {
        return Err(ActivationFailure {
            source: MyError::Validation(
                "staging directory or staged database is missing; refusing to activate"
                    .into(),
            ),
            original_intact: true,
        });
    }

    // 1. Rollback prep: snapshot the live state before touching anything. The media
    // move below is the first live mutation, so every step before it may fail with the
    // originals still intact. Never delete a pre-existing rollback dir: the per-job dir
    // is fresh (a `prepared` journal means no prior activation), so nothing to preserve.
    fs::create_dir_all(rollback_dir.join("media")).map_err(MyError::from)?;

    // 1a. Snapshot the live DB via VACUUM INTO (consistent, no file swap).
    let rollback_db = rollback_dir.join(DB_NAME);
    let vacuum_sql = format!(
        "VACUUM INTO '{}'",
        escape_sql_literal(&rollback_db.to_string_lossy())
    );
    db.execute_unprepared(&vacuum_sql)
        .await
        .map_err(MyError::from)?;
    fsync_dir(&rollback_dir)?;

    // 1b. Back up the live settings.json **before** any live mutation, so a copy
    // failure can never be mistaken for an intact original set.
    let live_settings = app_data_dir.join(SETTINGS_NAME);
    let had_settings = backup_settings(&live_settings, &rollback_dir)?;

    // 1c. Move the live media dirs into <rollback>/media/. This mutates the live set,
    // so a failure here may leave the originals split and is not "intact".
    let moved_media =
        match move_media_dirs(app_data_dir, &rollback_dir.join("media")) {
            Ok(moved) => moved,
            Err(source) => {
                return Err(ActivationFailure {
                    source,
                    original_intact: false,
                })
            }
        };

    // 2. Copy the staged DB content over the live DB (connection stays valid).
    let live_db = app_data_dir.join(DB_NAME);
    if let Err(e) = copy_db_content(&live_db, &staging_dir.join(DB_NAME)).await
    {
        let original_intact = rollback_in_place(
            app_data_dir,
            &rollback_dir,
            &moved_media,
            had_settings,
        )
        .await;
        return Err(ActivationFailure {
            source: e,
            original_intact,
        });
    }

    // 3. Move the staged media dirs into place.
    let mut promoted_media: Vec<(PathBuf, PathBuf)> = Vec::new();
    for sub in MEDIA_SUBDIRS {
        let staged = staging_dir.join("media").join(sub);
        if !staged.exists() {
            continue;
        }
        let dest = app_data_dir.join(sub);
        if let Err(e) = fs::rename(&staged, &dest) {
            remove_quiet(&dest); // staged dir is still in staging; drop the partial dest
            let original_intact = rollback_in_place(
                app_data_dir,
                &rollback_dir,
                &moved_media,
                had_settings,
            )
            .await;
            return Err(ActivationFailure {
                source: e.into(),
                original_intact,
            });
        }
        promoted_media.push((dest, staged));
    }

    // 4. Copy the staged settings.json over the live one.
    let staged_settings = staging_dir.join(SETTINGS_NAME);
    let settings_result = if staged_settings.is_file() {
        fs::copy(&staged_settings, &live_settings).map(|_| ())
    } else {
        // A staged restore without settings means "no preferences": keep the backup's
        // absence explicit by writing the empty stub (matches the export stub).
        fs::write(&live_settings, br#"{"app":{}}"#)
    };
    if let Err(e) = settings_result {
        for (dest, _staged) in &promoted_media {
            remove_quiet(dest);
        }
        let original_intact = rollback_in_place(
            app_data_dir,
            &rollback_dir,
            &moved_media,
            had_settings,
        )
        .await;
        return Err(ActivationFailure {
            source: e.into(),
            original_intact,
        });
    }

    Ok(())
}

/// Copy every user table from the staged DB (`attach_path`) into the live DB at
/// `live_db_path`.
///
/// A **dedicated single-connection** handle is opened to the live file so the
/// `foreign_keys` pragma, the transaction and the copy all run on the same SQLite
/// connection (a pooled handle would route each statement to a different one). Only
/// rows change — the live file is never replaced, so the app's pooled connection
/// stays valid.
async fn copy_db_content(
    live_db_path: &Path,
    attach_path: &Path,
) -> Result<(), MyError> {
    let db = open_readwrite(live_db_path).await?;
    let result = copy_db_content_on(&db, attach_path).await;
    db.close().await.ok();
    result
}

/// The copy itself, on a single-connection handle.
async fn copy_db_content_on(
    db: &DatabaseConnection,
    attach_path: &Path,
) -> Result<(), MyError> {
    let tables = user_tables(db).await?;
    if tables.is_empty() {
        return Err(MyError::Validation(
            "staged database has no tables to copy".into(),
        ));
    }

    let attach_sql = format!(
        "ATTACH DATABASE '{}' AS src",
        escape_sql_literal(&attach_path.to_string_lossy())
    );
    db.execute_unprepared(&attach_sql).await?;

    // FKs must be toggled outside a transaction, on this connection.
    db.execute_unprepared("PRAGMA foreign_keys=OFF").await?;

    let result = copy_tables_from_src(db, &tables).await;

    // Always re-enable FKs, even on a copy error.
    let reenable = db.execute_unprepared("PRAGMA foreign_keys=ON").await;
    let detach = db.execute_unprepared("DETACH DATABASE src").await;

    result?;
    reenable?;
    detach?;

    // Foreign-key integrity must hold after the copy.
    let fk = db
        .query_all_raw(Statement::from_string(
            DatabaseBackend::Sqlite,
            "PRAGMA foreign_key_check".to_owned(),
        ))
        .await?;
    if !fk.is_empty() {
        return Err(MyError::Validation(
            "foreign_key_check failed after copy".into(),
        ));
    }
    Ok(())
}

/// Clear and refill every given table from the attached `src` schema in one transaction.
async fn copy_tables_from_src(
    db: &DatabaseConnection,
    tables: &[String],
) -> Result<(), MyError> {
    db.execute_unprepared("BEGIN").await?;
    let mut result = Ok(());
    for table in tables {
        if let Err(e) = db
            .execute_unprepared(&format!("DELETE FROM main.\"{table}\""))
            .await
        {
            result = Err(e.into());
            break;
        }
        if let Err(e) = db
            .execute_unprepared(&format!(
                "INSERT INTO main.\"{table}\" SELECT * FROM src.\"{table}\""
            ))
            .await
        {
            result = Err(e.into());
            break;
        }
    }
    if result.is_err() {
        db.execute_unprepared("ROLLBACK").await.ok();
        return result;
    }
    db.execute_unprepared("COMMIT").await?;
    Ok(())
}

/// The user tables (all `sqlite_master` tables except SQLite internals).
async fn user_tables(db: &DatabaseConnection) -> Result<Vec<String>, MyError> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'"
                .to_owned(),
        ))
        .await?;
    let mut tables = Vec::new();
    for row in rows {
        tables.push(row.try_get::<String>("", "name")?);
    }
    Ok(tables)
}

/// Move the live media dirs into `dest_root` (creating it), returning what moved.
fn move_media_dirs(
    app_data_dir: &Path,
    dest_root: &Path,
) -> Result<Vec<(PathBuf, PathBuf)>, MyError> {
    fs::create_dir_all(dest_root)?;
    let mut moved = Vec::new();
    for sub in MEDIA_SUBDIRS {
        let live = app_data_dir.join(sub);
        if !live.is_dir() {
            continue;
        }
        let dest = dest_root.join(sub);
        fs::rename(&live, &dest)?;
        moved.push((live, dest));
    }
    Ok(moved)
}

/// Restore the original media dirs and settings from the rollback dir, and copy the
/// rollback DB snapshot back into the live DB.
///
/// Returns whether every step succeeded. A `false` result means the originals could
/// not be fully restored, so the caller must preserve the journal + backups.
async fn rollback_in_place(
    app_data_dir: &Path,
    rollback_dir: &Path,
    moved_media: &[(PathBuf, PathBuf)],
    had_settings: bool,
) -> bool {
    let mut intact = true;
    // Remove any staged media that was already promoted into place.
    for sub in MEDIA_SUBDIRS {
        remove_quiet(&app_data_dir.join(sub));
    }
    // Move the original media dirs back. Every entry here was moved aside, so a missing
    // or unreadable `saved` is a real failure — attempt the rename regardless.
    for (live, saved) in moved_media {
        if let Err(e) = fs::rename(saved, live) {
            log::error!(
                "restore rollback: cannot restore media {}: {}",
                live.display(),
                e
            );
            intact = false;
        }
    }
    // Restore settings.
    let live_settings = app_data_dir.join(SETTINGS_NAME);
    if had_settings {
        let saved = rollback_dir.join(SETTINGS_NAME);
        if saved.is_file() {
            if let Err(e) = fs::copy(&saved, &live_settings) {
                log::error!("restore rollback: cannot restore settings: {}", e);
                intact = false;
            }
        } else {
            intact = false;
        }
    } else {
        // The original had no settings; the staged copy (or stub) must go. Only a
        // NotFound means it is already gone — any other failure leaves the live state
        // wrong, so it is not "intact".
        if let Err(e) = fs::remove_file(&live_settings) {
            if e.kind() != std::io::ErrorKind::NotFound {
                log::error!("restore rollback: cannot remove settings: {}", e);
                intact = false;
            }
        }
    }
    // Restore the DB content from the rollback snapshot.
    let rollback_db = rollback_dir.join(DB_NAME);
    if rollback_db.is_file() {
        if let Err(e) =
            copy_db_content(&app_data_dir.join(DB_NAME), &rollback_db).await
        {
            log::error!(
                "restore rollback: cannot restore database content: {}",
                e
            );
            intact = false;
        }
    } else {
        intact = false;
    }
    intact
}

/// The staged inbox archive path for one job (mobile flow).
fn inbox_archive_path(cache_dir: &Path, job_id: &str) -> PathBuf {
    cache_dir
        .join(RESTORE_INBOX)
        .join(format!("{job_id}.tar.xz"))
}

/// Remove only this job's staged inbox archive (never other jobs' files).
fn remove_inbox_archive(cache_dir: &Path, job_id: &str) {
    remove_quiet(&inbox_archive_path(cache_dir, job_id));
}

/// Remove this job's staged inbox archive from the app cache dir.
fn cleanup_inbox(app: &AppHandle, job_id: &str) {
    if let Ok(cache) = app.path().app_cache_dir() {
        remove_inbox_archive(&cache, job_id);
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("iron-thread-{tag}-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn job_id_accepts_hex_uuid_shape_only() {
        assert!(is_valid_job_id("123e4567-e89b-12d3-a456-426614174000"));
        assert!(is_valid_job_id("ABCDEF01-2345-6789-abcd-ef0123456789"));
        assert!(!is_valid_job_id("too-short"));
        assert!(!is_valid_job_id("123e4567-e89b-12d3-a456-42661417400g")); // 'g'
        assert!(!is_valid_job_id("../../../etc/passwd"));
        assert!(!is_valid_job_id("123e4567-e89b-12d3-a456-4266141740000"));
    }

    #[test]
    fn safe_relative_rejects_traversal_and_absolute() {
        assert!(is_safe_relative("media/fabric/a.jpg"));
        assert!(is_safe_relative("iron_thread.db"));
        assert!(!is_safe_relative("/etc/passwd"));
        assert!(!is_safe_relative("../escape"));
        assert!(!is_safe_relative("media/../../escape"));
        assert!(!is_safe_relative("media/./a.jpg"));
        assert!(!is_safe_relative("media//a.jpg"));
        assert!(!is_safe_relative("media\\fabric\\a.jpg"));
        assert!(!is_safe_relative(""));
    }

    #[test]
    fn allowed_entry_enforces_top_level_set() {
        assert!(is_allowed_entry("manifest.json"));
        assert!(is_allowed_entry("iron_thread.db"));
        assert!(is_allowed_entry("settings.json"));
        assert!(is_allowed_entry("media/fabric/a.jpg"));
        assert!(is_allowed_entry("media/person/a.jpg"));
        assert!(is_allowed_entry("media/pattern-thumbs/p.x.thumb.png"));
        // Rejected.
        assert!(!is_allowed_entry("media/evil/a.jpg"));
        assert!(!is_allowed_entry("media/fabric/nested/x.jpg"));
        assert!(!is_allowed_entry("media/fabric"));
        assert!(!is_allowed_entry("media"));
        assert!(!is_allowed_entry("other/a.jpg"));
        assert!(!is_allowed_entry("secret.txt"));
    }

    #[test]
    fn migration_compatibility_accepts_older_rejects_newer_and_unknown() {
        let registry = migration_registry();
        assert!(!registry.is_empty());
        // Nothing applied is fine (empty history).
        assert!(migration_is_compatible(&[]));
        // A subset of the registry (older schema) is fine.
        assert!(migration_is_compatible(&registry[..1]));
        // The full registry is fine.
        assert!(migration_is_compatible(&registry));
        // Unknown / newer is rejected.
        assert!(!migration_is_compatible(
            &["m99999999_999999_future".into()]
        ));
    }

    #[test]
    fn validate_manifest_enforces_id_and_version() {
        let ok = Manifest {
            format_id: FORMAT_ID.into(),
            format_version: SUPPORTED_FORMAT_VERSION,
            app_version: "1.1.0".into(),
            created_at: 0,
            migration_version: None,
            file_count: 0,
            counts: Counts {
                patterns: 0,
                fabrics: 0,
                projects: 0,
                files: 0,
                knowledge: 0,
            },
        };
        assert!(validate_manifest(&ok).is_ok());

        let wrong_id = Manifest {
            format_id: "other".into(),
            ..clone_manifest(&ok)
        };
        assert!(validate_manifest(&wrong_id).is_err());

        let wrong_version = Manifest {
            format_version: 2,
            ..clone_manifest(&ok)
        };
        assert!(validate_manifest(&wrong_version).is_err());
    }

    fn clone_manifest(m: &Manifest) -> Manifest {
        Manifest {
            format_id: m.format_id.clone(),
            format_version: m.format_version,
            app_version: m.app_version.clone(),
            created_at: m.created_at,
            migration_version: m.migration_version.clone(),
            file_count: m.file_count,
            counts: m.counts.clone(),
        }
    }

    #[test]
    fn journal_roundtrips_and_transitions() {
        let dir = temp_dir("journal");
        assert!(read_journal(&dir).unwrap().is_none());

        let journal = Journal {
            state: JournalState::Prepared,
            job_id: "123e4567-e89b-12d3-a456-426614174000".into(),
            staging_dir: dir.join("staging").to_string_lossy().into_owned(),
            rollback_dir: dir.join("rollback").to_string_lossy().into_owned(),
            created_at: 42,
        };
        write_journal(&dir, &journal).unwrap();
        let read = read_journal(&dir).unwrap().unwrap();
        assert_eq!(read.state, JournalState::Prepared);
        assert_eq!(read.job_id, journal.job_id);

        let confirmed = Journal {
            state: JournalState::Confirmed,
            ..read
        };
        write_journal(&dir, &confirmed).unwrap();
        assert_eq!(
            read_journal(&dir).unwrap().unwrap().state,
            JournalState::Confirmed
        );

        remove_journal(&dir).unwrap();
        assert!(read_journal(&dir).unwrap().is_none());
        fs::remove_dir_all(&dir).ok();
    }

    /// Build a minimal `.tar.xz` from `(name, content)` entries.
    fn write_archive(path: &Path, entries: &[(&str, &[u8])]) {
        write_archive_typed(
            path,
            &entries
                .iter()
                .map(|(n, c)| (*n, *c, tar::EntryType::Regular))
                .collect::<Vec<_>>(),
        );
    }

    fn write_archive_typed(
        path: &Path,
        entries: &[(&str, &[u8], tar::EntryType)],
    ) {
        write_archive_raw(path, entries, false);
    }

    /// Write a tar where names bypass the builder's path safety, so malicious entries
    /// (traversal/absolute) can be crafted for the guard tests.
    ///
    /// The name is written straight into the 512-byte header (offset 0, length 100),
    /// since both `set_path` and `set_path_absolute` reject `..`.
    fn write_archive_raw(
        path: &Path,
        entries: &[(&str, &[u8], tar::EntryType)],
        raw_names: bool,
    ) {
        let file = File::create(path).unwrap();
        let xz = xz_native::XzWriter::new(file, 6).unwrap();
        let mut tar = tar::Builder::new(xz);
        for (name, content, ty) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_entry_type(*ty);
            header.set_mode(0o644);
            if raw_names {
                let bytes = header.as_mut_bytes();
                let name_bytes = name.as_bytes();
                bytes[..name_bytes.len()].copy_from_slice(name_bytes);
            } else {
                header.set_path(name).unwrap();
            }
            header.set_cksum();
            tar.append(&header, &mut &content[..]).unwrap();
        }
        tar.finish().unwrap();
        tar.into_inner().unwrap().finish().unwrap();
    }

    fn extract(archive: &Path) -> Result<PathBuf, MyError> {
        let staging = temp_dir("staging");
        extract_archive_into(
            File::open(archive).unwrap(),
            &staging,
            &mut |_, _| {},
        )?;
        Ok(staging)
    }

    #[test]
    fn extract_rejects_traversal_and_absolute_paths() {
        let dir = temp_dir("guard-traversal");
        let archive = dir.join("evil.tar.xz");
        write_archive_raw(
            &archive,
            &[
                ("manifest.json", b"{}", tar::EntryType::Regular),
                ("../escape.txt", b"x", tar::EntryType::Regular),
            ],
            true,
        );
        assert!(extract(&archive).is_err(), "traversal must be rejected");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn extract_rejects_absolute_paths() {
        let dir = temp_dir("guard-abs");
        let archive = dir.join("evil.tar.xz");
        write_archive_raw(
            &archive,
            &[
                ("manifest.json", b"{}", tar::EntryType::Regular),
                ("/etc/passwd", b"x", tar::EntryType::Regular),
            ],
            true,
        );
        assert!(extract(&archive).is_err(), "absolute path must be rejected");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn extract_rejects_symlinks() {
        let dir = temp_dir("guard-symlink");
        let archive = dir.join("evil.tar.xz");
        write_archive_typed(
            &archive,
            &[
                ("manifest.json", b"{}", tar::EntryType::Regular),
                (
                    "media/fabric/link.jpg",
                    b"/etc/passwd",
                    tar::EntryType::Symlink,
                ),
            ],
        );
        assert!(extract(&archive).is_err(), "symlink must be rejected");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn extract_rejects_duplicates_and_unexpected_entries() {
        let dir = temp_dir("guard-unexpected");
        let dup = dir.join("dup.tar.xz");
        write_archive(
            &dup,
            &[("manifest.json", b"{}"), ("manifest.json", b"{}")],
        );
        assert!(extract(&dup).is_err(), "duplicate must be rejected");

        let unexpected = dir.join("unexpected.tar.xz");
        write_archive(
            &unexpected,
            &[("manifest.json", b"{}"), ("secret.txt", b"x")],
        );
        assert!(extract(&unexpected).is_err(), "unexpected entry rejected");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn extract_accepts_a_valid_minimal_archive() {
        let dir = temp_dir("guard-ok");
        let archive = dir.join("ok.tar.xz");
        write_archive(
            &archive,
            &[
                ("manifest.json", br#"{"formatId":"iron-thread-backup"}"#),
                ("iron_thread.db", b"sqlite"),
                ("settings.json", br#"{"app":{}}"#),
                ("media/fabric/a.jpg", b"jpg"),
            ],
        );
        let staging = extract(&archive).expect("valid archive extracts");
        assert!(staging.join("manifest.json").is_file());
        assert!(staging.join("media/fabric/a.jpg").is_file());
        fs::remove_dir_all(&dir).ok();
        fs::remove_dir_all(&staging).ok();
    }

    #[test]
    fn extract_rejects_a_corrupt_archive() {
        let dir = temp_dir("guard-corrupt");
        let archive = dir.join("corrupt.tar.xz");
        // Valid gzip-less garbage: not a valid xz stream.
        fs::write(&archive, b"not-xz-at-all").unwrap();
        assert!(extract(&archive).is_err(), "corrupt archive must fail");
        fs::remove_dir_all(&dir).ok();
    }

    /// Write a valid archive (manifest + db) followed by `tail_len` decompressed bytes
    /// after the tar end-of-archive marker.
    fn write_archive_with_tail(path: &Path, tail_len: usize) {
        let file = File::create(path).unwrap();
        let xz = xz_native::XzWriter::new(file, 6).unwrap();
        let mut tar = tar::Builder::new(xz);
        for (name, content) in
            [("manifest.json", &b"{}"[..]), (DB_NAME, &b"sqlite"[..])]
        {
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_mode(0o644);
            header.set_path(name).unwrap();
            header.set_cksum();
            tar.append(&header, content).unwrap();
        }
        tar.finish().unwrap();
        // Append a large decompressed tail after the tar EOF.
        let mut xz = tar.into_inner().unwrap();
        let chunk = vec![0u8; 64 * 1024];
        let mut written = 0usize;
        while written < tail_len {
            xz.write_all(&chunk).unwrap();
            written += chunk.len();
        }
        xz.finish().unwrap();
    }

    #[test]
    fn extract_rejects_an_oversized_decompressed_tail() {
        let dir = temp_dir("guard-tail");
        let archive = dir.join("tail.tar.xz");
        write_archive_with_tail(&archive, 2 * 1024 * 1024);
        let err = extract(&archive).unwrap_err();
        assert!(
            err.to_string().contains("trailing tail"),
            "oversized decompressed tail must be rejected: {err}"
        );
        fs::remove_dir_all(&dir).ok();
    }

    fn sample_journal(job_id: &str) -> Journal {
        Journal {
            state: JournalState::Prepared,
            job_id: job_id.to_string(),
            staging_dir: "/tmp/staging".into(),
            rollback_dir: "/tmp/rollback".into(),
            created_at: 0,
        }
    }

    #[test]
    fn rollback_has_artifacts_detects_only_non_empty_dirs() {
        let dir = temp_dir("rollback-artifacts");
        assert!(!rollback_has_artifacts(&dir.join("missing")).unwrap());
        let empty = dir.join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert!(
            !rollback_has_artifacts(&empty).unwrap(),
            "an empty dir is no artifact"
        );
        fs::write(empty.join("db"), b"x").unwrap();
        assert!(rollback_has_artifacts(&empty).unwrap());
        // A non-directory is not "demonstrably empty": fail closed.
        let file = dir.join("file");
        fs::write(&file, b"x").unwrap();
        assert!(
            rollback_has_artifacts(&file).is_err(),
            "a non-directory must fail closed"
        );
        // A dangling symlink reports NotFound on read_dir; it must still fail closed.
        #[cfg(unix)]
        {
            let link = dir.join("dangling");
            std::os::unix::fs::symlink(dir.join("nope"), &link).unwrap();
            assert!(
                rollback_has_artifacts(&link).unwrap(),
                "a dangling symlink is artifacts"
            );
        }
        fs::remove_dir_all(&dir).ok();
    }

    /// Simulate an interrupted activation (originals already moved into rollback) and
    /// assert recovery fails closed without touching those artifacts.
    #[test]
    fn recovery_fails_closed_on_prior_rollback_artifacts() {
        let dir = temp_dir("recovery-artifacts");
        let rollback = dir.join("rollback");
        let journal = Journal {
            state: JournalState::Confirmed,
            job_id: "123e4567-e89b-12d3-a456-426614174000".into(),
            staging_dir: dir.join("staging").to_string_lossy().into_owned(),
            rollback_dir: rollback.to_string_lossy().into_owned(),
            created_at: 0,
        };

        // No rollback dir yet: recovery may proceed.
        assert!(ensure_recovery_safe(&journal).is_ok());

        // Interrupted activation: the sole originals live in the rollback dir.
        fs::create_dir_all(&rollback).unwrap();
        fs::write(rollback.join(DB_NAME), b"sole-original").unwrap();
        assert!(
            ensure_recovery_safe(&journal).is_err(),
            "prior rollback artifacts must fail closed"
        );
        // The artifacts are preserved untouched.
        assert_eq!(fs::read(rollback.join(DB_NAME)).unwrap(), b"sole-original");

        fs::remove_dir_all(&dir).ok();
    }

    /// A settings-backup failure must happen before any live mutation, so the original
    /// media is preserved and the failure is reported as "intact".
    #[test]
    fn activate_in_place_preserves_media_when_settings_backup_fails() {
        let root = temp_dir("settings-backup-fail");
        let app_data = root.join("appdata");
        let staging = root.join("staging");
        let rollback = root.join("rollback");
        fs::create_dir_all(app_data.join("fabric")).unwrap();
        fs::create_dir_all(staging.join("media/fabric")).unwrap();

        // Live state: settings + a media file.
        fs::write(app_data.join(SETTINGS_NAME), br#"{"app":{"theme":"live"}}"#)
            .unwrap();
        fs::write(app_data.join("fabric/original.jpg"), b"original").unwrap();
        seed_live_db(&app_data.join(DB_NAME));

        // Staged state.
        seed_staged_db(&staging.join(DB_NAME));
        fs::write(
            staging.join(SETTINGS_NAME),
            br#"{"app":{"theme":"restored"}}"#,
        )
        .unwrap();
        fs::write(staging.join("media/fabric/new.jpg"), b"new").unwrap();

        // Make the settings backup fail: a directory sits at the rollback settings path.
        fs::create_dir_all(rollback.join(SETTINGS_NAME)).unwrap();

        let journal = Journal {
            state: JournalState::Confirmed,
            job_id: "123e4567-e89b-12d3-a456-426614174000".into(),
            staging_dir: staging.to_string_lossy().into_owned(),
            rollback_dir: rollback.to_string_lossy().into_owned(),
            created_at: 0,
        };

        let live_db = app_data.join(DB_NAME);
        let failure = tauri::async_runtime::block_on(async {
            let db = open_readwrite(&live_db).await.unwrap();
            let result = activate_in_place(&app_data, &journal, &db).await;
            db.close().await.ok();
            result
        })
        .expect_err("settings backup failure must fail activation");
        assert!(
            failure.original_intact,
            "a pre-mutation failure leaves the originals intact"
        );

        // The original media was never moved, and no staged media landed.
        assert!(app_data.join("fabric/original.jpg").is_file());
        assert!(!app_data.join("fabric/new.jpg").exists());
        assert_eq!(
            fs::read(app_data.join(SETTINGS_NAME)).unwrap(),
            br#"{"app":{"theme":"live"}}"#
        );
        fs::remove_dir_all(&root).ok();
    }

    /// A moved original that is missing from the rollback dir must not report "intact".
    #[test]
    fn rollback_in_place_is_not_intact_when_a_moved_original_is_missing() {
        let root = temp_dir("rollback-missing-original");
        let app_data = root.join("appdata");
        let rollback = root.join("rollback");
        fs::create_dir_all(&app_data).unwrap();
        seed_live_db(&app_data.join(DB_NAME));
        fs::create_dir_all(&rollback).unwrap();
        seed_live_db(&rollback.join(DB_NAME));
        fs::write(rollback.join(SETTINGS_NAME), br#"{"app":{"theme":"live"}}"#)
            .unwrap();

        // `moved_media` claims a dir was moved, but it is gone from the rollback dir.
        let moved =
            vec![(app_data.join("fabric"), rollback.join("media/fabric"))];
        let intact = tauri::async_runtime::block_on(async {
            rollback_in_place(&app_data, &rollback, &moved, true).await
        });

        assert!(!intact, "a missing moved original must not report intact");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn inbox_cleanup_removes_only_the_target_job() {
        let cache = temp_dir("inbox-cleanup");
        let inbox = cache.join(RESTORE_INBOX);
        fs::create_dir_all(&inbox).unwrap();
        let target =
            inbox_archive_path(&cache, "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa");
        let other =
            inbox_archive_path(&cache, "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb");
        fs::write(&target, b"a").unwrap();
        fs::write(&other, b"b").unwrap();
        fs::write(inbox.join("unrelated.txt"), b"keep").unwrap();

        remove_inbox_archive(&cache, "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa");

        assert!(!target.exists(), "the target job archive is removed");
        assert!(other.exists(), "another job archive is preserved");
        assert!(
            inbox.join("unrelated.txt").exists(),
            "unrelated files are preserved"
        );
        fs::remove_dir_all(&cache).ok();
    }

    #[cfg(desktop)]
    #[test]
    fn open_desktop_source_rejects_sources_inside_app_storage() {
        let root = temp_dir("open-source");
        let app_data = root.join("appdata");
        let cache = root.join("cache");
        fs::create_dir_all(app_data.join("fabric")).unwrap();
        fs::create_dir_all(&cache).unwrap();

        // A backup inside app data (e.g. managed media) is rejected.
        let inside = app_data.join("fabric").join("backup.tar.xz");
        fs::write(&inside, b"x").unwrap();
        assert!(
            open_desktop_source(&inside, &app_data, &cache).is_err(),
            "a source inside app data must be rejected"
        );

        // A symlink resolving into app storage is rejected too.
        #[cfg(unix)]
        {
            let link = root.join("link.tar.xz");
            std::os::unix::fs::symlink(&inside, &link).unwrap();
            assert!(
                open_desktop_source(&link, &app_data, &cache).is_err(),
                "a symlink into app storage must be rejected"
            );
        }

        // A regular file outside app storage is accepted.
        let outside = root.join("backup.tar.xz");
        fs::write(&outside, b"x").unwrap();
        assert!(open_desktop_source(&outside, &app_data, &cache).is_ok());

        // A directory is rejected (not a regular file).
        let subdir = root.join("subdir");
        fs::create_dir_all(&subdir).unwrap();
        assert!(
            open_desktop_source(&subdir, &app_data, &cache).is_err(),
            "a directory is not a regular file"
        );

        fs::remove_dir_all(&root).ok();
    }

    /// A FIFO must not block the open while the restore lock is held (`O_NONBLOCK`).
    #[cfg(all(desktop, unix))]
    #[test]
    fn open_desktop_source_does_not_block_on_a_fifo() {
        use std::ffi::CString;
        let root = temp_dir("open-fifo");
        let app_data = root.join("appdata");
        let cache = root.join("cache");
        fs::create_dir_all(&app_data).unwrap();
        fs::create_dir_all(&cache).unwrap();
        let fifo = root.join("backup.tar.xz");
        let c = CString::new(fifo.to_string_lossy().as_bytes()).unwrap();
        // SAFETY: `c` is a valid NUL-terminated path.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);

        // With O_NONBLOCK this returns immediately; a plain open would block forever.
        assert!(
            open_desktop_source(&fifo, &app_data, &cache).is_err(),
            "a FIFO is not a regular file"
        );
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn pending_guard_rejects_a_second_prepare() {
        assert!(ensure_no_pending(None).is_ok());
        let journal = sample_journal("123e4567-e89b-12d3-a456-426614174000");
        assert!(
            ensure_no_pending(Some(&journal)).is_err(),
            "a second prepare must be rejected while one is pending"
        );
    }

    #[test]
    fn job_id_guard_rejects_a_stale_request() {
        let journal = sample_journal("123e4567-e89b-12d3-a456-426614174000");
        assert!(ensure_job_matches(
            &journal,
            "123e4567-e89b-12d3-a456-426614174000"
        )
        .is_ok());
        assert!(
            ensure_job_matches(
                &journal,
                "00000000-0000-0000-0000-000000000000"
            )
            .is_err(),
            "a stale job id must not match a different job"
        );
    }

    #[test]
    fn picked_restore_serializes_camel_case() {
        let picked = PickedRestore {
            job_id: "123e4567-e89b-12d3-a456-426614174000".into(),
            preview: RestorePreview {
                created_at: 1,
                app_version: "1.1.0".into(),
                format_version: 1,
                file_count: 0,
                counts: Counts {
                    patterns: 0,
                    fabrics: 0,
                    projects: 0,
                    files: 0,
                    knowledge: 0,
                },
            },
        };
        let json = serde_json::to_value(&picked).unwrap();
        let obj = json.as_object().expect("picked restore is an object");
        let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, vec!["jobId", "preview"]);
        assert_eq!(obj["jobId"], "123e4567-e89b-12d3-a456-426614174000");
        assert!(obj["preview"].is_object());
    }

    /// Create a fully-migrated SQLite file at `path` and insert a `file` row.
    fn create_migrated_db(
        path: &Path,
        file_rows: &[(&str, Option<&str>)],
        version: Option<&str>,
    ) {
        let path = path.to_path_buf();
        let steps = version.and_then(|name| {
            migration_registry()
                .iter()
                .position(|v| v == name)
                .map(|i| (i + 1) as u32)
        });
        let rows: Vec<(String, Option<String>)> = file_rows
            .iter()
            .map(|(p, pv)| (p.to_string(), pv.map(str::to_string)))
            .collect();
        tauri::async_runtime::block_on(async {
            use migration::MigratorTrait;
            let mut opt = ConnectOptions::new(format!(
                "sqlite:{}?mode=rwc",
                path.display()
            ));
            opt.max_connections(1);
            let db = Database::connect(opt).await.unwrap();
            migration::Migrator::up(&db, steps).await.unwrap();
            for (p, pv) in rows {
                let preview = match pv {
                    Some(v) => format!("'{v}'"),
                    None => "NULL".into(),
                };
                db.execute_unprepared(&format!(
                    "INSERT INTO file (id, path, preview_path, is_main) VALUES ('{p}', '{p}', {preview}, 0)"
                ))
                .await
                .unwrap();
                if p.starts_with("knowledge/") {
                    db.execute_unprepared("INSERT OR IGNORE INTO knowledge (id, name, notes) VALUES ('kb', 'Reference', 'Some notes')")
                        .await.unwrap();
                    db.execute_unprepared(&format!(
                        "UPDATE file SET knowledge_id='kb' WHERE id='{p}'"
                    ))
                    .await
                    .unwrap();
                }
            }
            db.close().await.unwrap();
        });
    }
    #[test]
    fn staging_accepts_a_valid_backup_and_returns_preview() {
        let dir = temp_dir("stage-ok");
        let archive = dir.join("ok.tar.xz");
        // The DB references an original + a preview; both must exist under media/.
        let rows: [(&str, Option<&str>); 2] = [
            ("fabric/a.jpg", Some("fabric/a.preview.jpg")),
            ("pattern/a.pdf", None),
        ];
        let media = ["fabric/a.jpg", "fabric/a.preview.jpg", "pattern/a.pdf"];
        build_archive(&archive, &media, &rows, None);

        let staging = dir.join("staging");
        let preview = tauri::async_runtime::block_on(async {
            stage_and_validate(
                File::open(&archive).unwrap(),
                &staging,
                &mut |_, _, _| {},
            )
            .await
        })
        .expect("staging succeeds");

        assert_eq!(preview.format_version, 1);
        assert_eq!(preview.file_count, 2);
        assert_eq!(preview.app_version, "1.1.0");
        assert_eq!(preview.created_at, 1_700_000_000);
        assert!(staging.join(DB_NAME).is_file());
        fs::remove_dir_all(&dir).ok();
        fs::remove_dir_all(&staging).ok();
    }

    #[test]
    fn knowledge_backup_stages_and_activates_and_accepts_pre_knowledge_archives(
    ) {
        let dir = temp_dir("knowledge-backup");
        let app_data = dir.join("appdata");
        fs::create_dir_all(&app_data).unwrap();
        create_migrated_db(&app_data.join(DB_NAME), &[], None);

        let path = "knowledge/01234567-89ab-4cde-8f01-234567890abc.pdf";
        let thumbnail =
            "knowledge/01234567-89ab-4cde-8f01-234567890abc.thumb.png";
        for (stage, version, rows, media) in [
            (
                "current",
                None,
                vec![(path, Some(thumbnail))],
                vec![path, thumbnail],
            ),
            (
                "older",
                Some("m20261229_000001_add_folders_and_categories"),
                vec![("fabric/old.jpg", None)],
                vec!["fabric/old.jpg"],
            ),
        ] {
            let archive = dir.join(format!("{stage}.tar.xz"));
            build_archive(&archive, &media, &rows, version);
            let staging = dir.join(stage);
            let preview = tauri::async_runtime::block_on(stage_and_validate(
                File::open(&archive).unwrap(),
                &staging,
                &mut |_, _, _| {},
            ))
            .unwrap();
            assert_eq!(preview.counts.knowledge, u64::from(stage == "current"));
            let journal = Journal {
                state: JournalState::Confirmed,
                job_id: "123e4567-e89b-12d3-a456-426614174000".into(),
                staging_dir: staging.to_string_lossy().into_owned(),
                rollback_dir: dir
                    .join(format!("rollback-{stage}"))
                    .to_string_lossy()
                    .into_owned(),
                created_at: 0,
            };
            activate(&app_data, &journal).unwrap();
            tauri::async_runtime::block_on(async {
                let db = open_readonly(&app_data.join(DB_NAME)).await.unwrap();
                let entries =
                    crate::dtos::knowledge::get_knowledge(&db, &app_data)
                        .await
                        .unwrap();
                if stage == "current" {
                    assert_eq!(entries[0].name, "Reference");
                    assert_eq!(entries[0].notes.as_deref(), Some("Some notes"));
                    assert_eq!(entries[0].files.len(), 1);
                    assert!(Path::new(&entries[0].files[0].path).is_file());
                    assert!(Path::new(
                        entries[0].files[0].preview_path.as_ref().unwrap()
                    )
                    .is_file());
                } else {
                    assert!(entries.is_empty());
                    assert!(!app_data.join(path).exists());
                    assert!(app_data.join("fabric/old.jpg").is_file());
                }
            });
        }
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn knowledge_restore_rejects_mismatched_media_and_invalid_ownership() {
        let root = temp_dir("knowledge-restore-validation");
        let db_path = root.join(DB_NAME);
        let path = "knowledge/01234567-89ab-4cde-8f01-234567890abc.pdf";
        create_migrated_db(&db_path, &[(path, None)], None);
        let media = root.join("media");
        fs::create_dir_all(media.join("knowledge")).unwrap();
        fs::write(media.join(path), b"this is not a PDF").unwrap();
        tauri::async_runtime::block_on(async {
            let db = open_readwrite(&db_path).await.unwrap();
            assert!(validate_restored_knowledge(&db, &media).await.is_err());
            fs::write(media.join(path), b"%PDF-1.4\nknowledge fixture\n%%EOF")
                .unwrap();
            assert!(validate_restored_knowledge(&db, &media).await.is_ok());
            db.execute_unprepared("UPDATE file SET is_main=1")
                .await
                .unwrap();
            assert!(validate_restored_knowledge(&db, &media).await.is_err());
            db.execute_unprepared(
                "UPDATE file SET is_main=0, knowledge_id=NULL",
            )
            .await
            .unwrap();
            assert!(validate_restored_knowledge(&db, &media).await.is_err());
        });
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn knowledge_review_restore_rejects_invalid_titles_folders_and_shared_media(
    ) {
        let root = temp_dir("knowledge-invariants");
        let db_path = root.join(DB_NAME);
        let media = root.join("media");
        fs::create_dir_all(media.join("knowledge")).unwrap();
        let stem = "knowledge/01234567-89ab-4cde-8f01-234567890abc";
        let jpg = format!("{stem}.jpg");
        let png = format!("{stem}.png");
        let preview = format!("{stem}.preview.jpg");
        let image = image::DynamicImage::new_rgb8(4, 4);
        for path in [&jpg, &png, &preview] {
            image.save(media.join(path)).unwrap();
        }
        create_migrated_db(&db_path, &[(&jpg, Some(&preview))], None);
        tauri::async_runtime::block_on(async {
            let db = open_readwrite(&db_path).await.unwrap();
            validate_restored_knowledge(&db, &media).await.unwrap();
            for (insert, undo) in [
                ("UPDATE knowledge SET name='  '", "UPDATE knowledge SET name='Reference'"),
                ("INSERT INTO folder (id, scope, name) VALUES ('f', 'pattern', 'Other'); UPDATE knowledge SET folder_id='f'",
                    "UPDATE knowledge SET folder_id=NULL; DELETE FROM folder"),
                ("UPDATE knowledge SET folder_id='missing'", "UPDATE knowledge SET folder_id=NULL"),
                ("INSERT INTO folder (id, scope, name, parent_id) VALUES ('cycle', 'knowledge', 'Cycle', 'cycle')", "DELETE FROM folder"),
                ("PRAGMA foreign_keys=OFF; INSERT INTO folder (id, scope, name, parent_id) VALUES ('orphan', 'knowledge', 'Orphan', 'missing')",
                    "DELETE FROM folder; PRAGMA foreign_keys=ON"),
                (&format!("INSERT INTO file (id, path, is_main, knowledge_id) VALUES ('duplicate','{jpg}',0,'kb')"), "DELETE FROM file WHERE id='duplicate'"),
                (&format!("INSERT INTO file (id, path, preview_path, is_main, knowledge_id) VALUES ('duplicate','{png}','{preview}',0,'kb')"), "DELETE FROM file WHERE id='duplicate'"),
                (&format!("INSERT INTO file (id, path, is_main) VALUES ('duplicate','{preview}',0)"), "DELETE FROM file WHERE id='duplicate'"),
            ] {
                db.execute_unprepared(insert).await.unwrap();
                let result = validate_restored_knowledge(&db, &media).await;
                db.execute_unprepared(undo).await.unwrap();
                assert!(result.is_err(), "accepted invalid snapshot: {insert}");
            }
        });
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn staging_rejects_unknown_migration_and_missing_media() {
        // Unknown migration version in the manifest.
        let dir = temp_dir("stage-bad-mig");
        let archive = dir.join("bad.tar.xz");
        build_archive(&archive, &[], &[], Some("m99999999_999999_future"));
        let staging = dir.join("staging");
        let err = tauri::async_runtime::block_on(async {
            stage_and_validate(
                File::open(&archive).unwrap(),
                &staging,
                &mut |_, _, _| {},
            )
            .await
        });
        assert!(err.is_err(), "unknown migration must be rejected");
        fs::remove_dir_all(&dir).ok();

        // DB references a file that is not present in media/.
        let dir = temp_dir("stage-missing");
        let archive = dir.join("missing.tar.xz");
        let rows: [(&str, Option<&str>); 1] = [("fabric/ghost.jpg", None)];
        build_archive(&archive, &[], &rows, None);
        let staging = dir.join("staging");
        let err = tauri::async_runtime::block_on(async {
            stage_and_validate(
                File::open(&archive).unwrap(),
                &staging,
                &mut |_, _, _| {},
            )
            .await
        });
        assert!(err.is_err(), "missing referenced media must be rejected");
        fs::remove_dir_all(&dir).ok();
    }

    /// Bundle a freshly-migrated DB (with `file` rows) and `media` into an archive.
    fn build_archive(
        archive: &Path,
        media: &[&str],
        file_rows: &[(&str, Option<&str>)],
        migration_version: Option<&str>,
    ) {
        let work = temp_dir("build-archive");
        let db_path = work.join(DB_NAME);
        create_migrated_db(&db_path, file_rows, migration_version);
        let mut manifest = serde_json::json!({
            "formatId": FORMAT_ID,
            "formatVersion": SUPPORTED_FORMAT_VERSION,
            "appVersion": "1.1.0",
            "createdAt": 1_700_000_000u64,
            "migrationVersion": migration_version.map(str::to_string)
                .or_else(|| migration_registry().last().cloned()),
            "fileCount": file_rows.len(),
            "uncompressedBytes": 0,
            "counts": {"patterns": 0, "fabrics": 0, "projects": 0, "files": file_rows.len()},
        });
        if file_rows
            .iter()
            .any(|(path, _)| path.starts_with("knowledge/"))
        {
            manifest["counts"]["knowledge"] = 1.into();
        }
        let file = File::create(archive).unwrap();
        let xz = xz_native::XzWriter::new(file, 6).unwrap();
        let mut tar = tar::Builder::new(xz);
        let mut push = |name: &str, content: &[u8]| {
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, name, &mut &content[..])
                .unwrap();
        };
        push(MANIFEST_NAME, manifest.to_string().as_bytes());
        push(DB_NAME, &fs::read(&db_path).unwrap());
        push(SETTINGS_NAME, br#"{"app":{}}"#);
        for media_path in media {
            let archive_path = format!("media/{media_path}");
            if media_path.starts_with("knowledge/")
                && media_path.ends_with(".pdf")
            {
                push(&archive_path, b"%PDF-1.4\nknowledge fixture\n%%EOF");
            } else if media_path.starts_with("knowledge/")
                && media_path.ends_with(".png")
            {
                let mut png = std::io::Cursor::new(Vec::new());
                image::DynamicImage::new_rgb8(4, 4)
                    .write_to(&mut png, image::ImageFormat::Png)
                    .unwrap();
                push(&archive_path, png.get_ref());
            } else {
                push(&archive_path, b"media-bytes");
            }
        }
        tar.finish().unwrap();
        tar.into_inner().unwrap().finish().unwrap();
        fs::remove_dir_all(&work).ok();
    }

    #[test]
    fn recover_discards_unconfirmed_prepared_restore() {
        let dir = temp_dir("recover-prepared");
        let staging = dir.join("staging");
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("iron_thread.db"), b"x").unwrap();
        write_journal(
            &dir,
            &Journal {
                state: JournalState::Prepared,
                job_id: "123e4567-e89b-12d3-a456-426614174000".into(),
                staging_dir: staging.to_string_lossy().into_owned(),
                rollback_dir: dir
                    .join("rollback")
                    .to_string_lossy()
                    .into_owned(),
                created_at: 0,
            },
        )
        .unwrap();

        // Exercise the same branch recover_pending_restore takes without an AppHandle.
        let journal = read_journal(&dir).unwrap().unwrap();
        assert_eq!(journal.state, JournalState::Prepared);
        if journal.state == JournalState::Prepared {
            remove_quiet(Path::new(&journal.staging_dir));
            remove_journal(&dir).unwrap();
        }
        assert!(!staging.exists(), "staging dir removed");
        assert!(read_journal(&dir).unwrap().is_none(), "journal removed");
        fs::remove_dir_all(&dir).ok();
    }

    /// Activation rename/rollback sequence against temp dirs (no real AppHandle).
    #[test]
    fn activate_swaps_sets_and_produces_a_verifiable_db() {
        let root = temp_dir("activate");
        let app_data = root.join("appdata");
        let staging = root.join("staging");
        fs::create_dir_all(&app_data).unwrap();
        fs::create_dir_all(staging.join("media/fabric")).unwrap();
        fs::create_dir_all(staging.join("media/pattern")).unwrap();

        // Live set.
        create_sqlite(&app_data.join(DB_NAME));
        fs::write(app_data.join(SETTINGS_NAME), br#"{"app":{"theme":"live"}}"#)
            .unwrap();
        fs::create_dir_all(app_data.join("fabric")).unwrap();
        fs::write(app_data.join("fabric/old.jpg"), b"old").unwrap();

        // Staged set.
        create_sqlite(&staging.join(DB_NAME));
        fs::write(
            staging.join(SETTINGS_NAME),
            br#"{"app":{"theme":"restored"}}"#,
        )
        .unwrap();
        fs::write(staging.join("media/fabric/new.jpg"), b"new").unwrap();

        let journal = Journal {
            state: JournalState::Confirmed,
            job_id: "123e4567-e89b-12d3-a456-426614174000".into(),
            staging_dir: staging.to_string_lossy().into_owned(),
            rollback_dir: root.join("rollback").to_string_lossy().into_owned(),
            created_at: 0,
        };

        activate(&app_data, &journal).expect("activation succeeds");

        // Promoted set is in place.
        assert_eq!(
            fs::read(app_data.join(SETTINGS_NAME)).unwrap(),
            br#"{"app":{"theme":"restored"}}"#
        );
        assert!(app_data.join("fabric/new.jpg").is_file());
        // The rolled-back original moved into the rollback dir.
        assert!(Path::new(&journal.rollback_dir)
            .join("fabric/old.jpg")
            .is_file());
        // The promoted DB is valid.
        verify_promoted_db(&app_data).expect("promoted db verifies");

        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn activate_fails_closed_when_staged_db_is_missing() {
        let root = temp_dir("activate-missing");
        let app_data = root.join("appdata");
        let staging = root.join("staging");
        fs::create_dir_all(&app_data).unwrap();
        fs::create_dir_all(&staging).unwrap();
        create_sqlite(&app_data.join(DB_NAME));

        let journal = Journal {
            state: JournalState::Confirmed,
            job_id: "123e4567-e89b-12d3-a456-426614174000".into(),
            staging_dir: staging.to_string_lossy().into_owned(),
            rollback_dir: root.join("rollback").to_string_lossy().into_owned(),
            created_at: 0,
        };

        assert!(activate(&app_data, &journal).is_err());
        // The original DB is untouched and no empty DB was created by `mode=rwc`.
        assert!(app_data.join(DB_NAME).is_file());
        fs::remove_dir_all(&root).ok();
    }

    /// Create a minimal valid SQLite DB file at `path`.
    fn create_sqlite(path: &Path) {
        let path = path.to_path_buf();
        tauri::async_runtime::block_on(async {
            let mut opt = ConnectOptions::new(format!(
                "sqlite:{}?mode=rwc",
                path.display()
            ));
            opt.max_connections(1);
            let db = Database::connect(opt).await.unwrap();
            db.execute_unprepared("CREATE TABLE t (id INTEGER)")
                .await
                .unwrap();
            db.close().await.unwrap();
        });
    }

    /// Run an async DB block against a migrated SQLite file at `path`.
    fn with_migrated_db(
        path: &Path,
        f: impl FnOnce(
            &DatabaseConnection,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = ()> + '_>,
        >,
    ) {
        let path = path.to_path_buf();
        tauri::async_runtime::block_on(async {
            let mut opt = ConnectOptions::new(format!(
                "sqlite:{}?mode=rwc",
                path.display()
            ));
            opt.max_connections(1);
            opt.sqlx_logging(false);
            let db = Database::connect(opt).await.unwrap();
            f(&db).await;
            db.close().await.unwrap();
        });
    }

    /// Build a live DB (migrated) with a few `kind_of_fabric` rows.
    fn seed_live_db(path: &Path) {
        with_migrated_db(path, |db| {
            Box::pin(async move {
                use migration::MigratorTrait;
                migration::Migrator::up(db, None).await.unwrap();
                db.execute_unprepared(
                    "INSERT INTO kind_of_fabric (id, name) VALUES ('k-live-1', 'LiveCotton')",
                )
                .await
                .unwrap();
            })
        });
    }

    /// Build a staged DB (migrated) with different `kind_of_fabric` rows.
    fn seed_staged_db(path: &Path) {
        with_migrated_db(path, |db| {
            Box::pin(async move {
                use migration::MigratorTrait;
                migration::Migrator::up(db, None).await.unwrap();
                db.execute_unprepared("DELETE FROM kind_of_fabric")
                    .await
                    .unwrap();
                db.execute_unprepared(
                    "INSERT INTO kind_of_fabric (id, name) VALUES ('k-silk', 'StagedSilk'), ('k-wool', 'StagedWool')",
                )
                .await
                .unwrap();
            })
        });
    }

    /// Read the `kind_of_fabric` names from a DB file (sorted).
    fn read_kind_names(path: &Path) -> Vec<String> {
        let path = path.to_path_buf();
        tauri::async_runtime::block_on(async {
            let db = open_readonly(&path).await.unwrap();
            let rows = db
                .query_all_raw(Statement::from_string(
                    DatabaseBackend::Sqlite,
                    "SELECT name FROM kind_of_fabric ORDER BY name".to_owned(),
                ))
                .await
                .unwrap();
            let mut names = Vec::new();
            for row in rows {
                names.push(row.try_get::<String>("", "name").unwrap());
            }
            names
        })
    }

    /// The migration row count + latest version of a DB file.
    fn read_migration_versions(path: &Path) -> Vec<String> {
        let path = path.to_path_buf();
        tauri::async_runtime::block_on(async {
            let db = open_readonly(&path).await.unwrap();
            applied_migrations(&db).await.unwrap()
        })
    }

    #[test]
    fn copy_db_content_replaces_live_rows_with_staged_rows() {
        let root = temp_dir("copy-content");
        let live = root.join("live.db");
        let staged = root.join("staged.db");
        seed_live_db(&live);
        seed_staged_db(&staged);

        let live_path = live.clone();
        let staged_path = staged.clone();
        tauri::async_runtime::block_on(async {
            copy_db_content(&live_path, &staged_path)
                .await
                .expect("copy");
        });
        // fk_check must pass after the copy.
        tauri::async_runtime::block_on(async {
            let db = open_readonly(&live_path).await.unwrap();
            check_db_integrity(&db).await.expect("integrity after copy");
            db.close().await.unwrap();
        });

        assert_eq!(
            read_kind_names(&live),
            vec!["StagedSilk".to_string(), "StagedWool".to_string()],
            "live rows must be replaced by the staged rows"
        );
        // seaql_migrations was copied too and is non-empty.
        assert!(!read_migration_versions(&live).is_empty());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn copy_db_content_fails_and_rolls_back_when_a_table_is_missing() {
        let root = temp_dir("copy-rollback");
        let live = root.join("live.db");
        let staged = root.join("staged.db");
        seed_live_db(&live);
        // A staged DB without one of the live tables makes the copy fail mid-way.
        with_migrated_db(&staged, |db| {
            Box::pin(async move {
                use migration::MigratorTrait;
                migration::Migrator::up(db, None).await.unwrap();
                db.execute_unprepared("DROP TABLE pattern_x_project")
                    .await
                    .unwrap();
                db.execute_unprepared(
                    "INSERT INTO kind_of_fabric (id, name) VALUES ('k-should', 'ShouldNotLand')",
                )
                .await
                .unwrap();
            })
        });

        let before = read_kind_names(&live);
        let live_path = live.clone();
        let staged_path = staged.clone();
        let err = tauri::async_runtime::block_on(async {
            let result = copy_db_content(&live_path, &staged_path).await;
            // The transaction rolled back; the file is still usable and consistent.
            let db = open_readonly(&live_path).await.unwrap();
            check_db_integrity(&db).await.unwrap();
            db.close().await.unwrap();
            result
        });
        assert!(err.is_err(), "copy must fail when a table is missing");
        assert_eq!(read_kind_names(&live), before, "original rows preserved");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn rollback_in_place_restores_media_settings_and_db() {
        let root = temp_dir("rollback-full");
        let app_data = root.join("appdata");
        let rollback = root.join("rollback");
        fs::create_dir_all(&app_data).unwrap();

        // Live state.
        let live_db = app_data.join(DB_NAME);
        seed_live_db(&live_db);
        let before_kind = read_kind_names(&live_db);
        fs::write(app_data.join(SETTINGS_NAME), br#"{"app":{"theme":"live"}}"#)
            .unwrap();

        // Pretend activation got partway: rollback holds the originals, live holds
        // the staged-looking state we must undo.
        let rollback_db = rollback.join(DB_NAME);
        fs::create_dir_all(&rollback).unwrap();
        seed_live_db(&rollback_db);
        fs::write(rollback.join(SETTINGS_NAME), br#"{"app":{"theme":"live"}}"#)
            .unwrap();
        fs::create_dir_all(rollback.join("media/fabric")).unwrap();
        fs::write(rollback.join("media/fabric/old.jpg"), b"old").unwrap();

        // Simulate a half-applied activation: overwrite live rows + media + settings.
        let live_path = live_db.clone();
        let staged_like = root.join("stagedlike.db");
        seed_staged_db(&staged_like);
        tauri::async_runtime::block_on(async {
            copy_db_content(&live_path, &staged_like).await.unwrap();
        });
        fs::create_dir_all(app_data.join("fabric")).unwrap();
        fs::write(app_data.join("fabric/new.jpg"), b"new").unwrap();
        fs::write(
            app_data.join(SETTINGS_NAME),
            br#"{"app":{"theme":"restored"}}"#,
        )
        .unwrap();

        // Roll back.
        let moved_media =
            vec![(app_data.join("fabric"), rollback.join("media/fabric"))];
        tauri::async_runtime::block_on(async {
            rollback_in_place(&app_data, &rollback, &moved_media, true).await;
        });

        // DB rows restored to the original content (staged rows gone).
        let after = read_kind_names(&app_data.join(DB_NAME));
        assert_eq!(after, before_kind, "original rows restored");
        assert!(after.contains(&"LiveCotton".to_string()));
        // Settings restored.
        assert_eq!(
            fs::read(app_data.join(SETTINGS_NAME)).unwrap(),
            br#"{"app":{"theme":"live"}}"#
        );
        // Media restored (old back, new gone).
        assert!(app_data.join("fabric/old.jpg").is_file());
        assert!(!app_data.join("fabric/new.jpg").exists());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn activate_in_place_applies_db_media_and_settings() {
        let root = temp_dir("activate-inplace");
        let app_data = root.join("appdata");
        let staging = root.join("staging");
        fs::create_dir_all(&app_data).unwrap();
        fs::create_dir_all(staging.join("media/fabric")).unwrap();

        // Live state.
        let live_db = app_data.join(DB_NAME);
        seed_live_db(&live_db);
        fs::write(app_data.join(SETTINGS_NAME), br#"{"app":{"theme":"live"}}"#)
            .unwrap();

        // Staged state.
        seed_staged_db(&staging.join(DB_NAME));
        fs::write(
            staging.join(SETTINGS_NAME),
            br#"{"app":{"theme":"restored"}}"#,
        )
        .unwrap();
        fs::write(staging.join("media/fabric/new.jpg"), b"new").unwrap();

        let journal = Journal {
            state: JournalState::Confirmed,
            job_id: "123e4567-e89b-12d3-a456-426614174000".into(),
            staging_dir: staging.to_string_lossy().into_owned(),
            rollback_dir: root.join("rollback").to_string_lossy().into_owned(),
            created_at: 0,
        };

        let live_path = live_db.clone();
        tauri::async_runtime::block_on(async {
            let db = open_readwrite(&live_path).await.unwrap();
            activate_in_place(&app_data, &journal, &db)
                .await
                .expect("activate");
            // The live connection is still valid and consistent.
            check_db_integrity(&db).await.unwrap();
            db.close().await.unwrap();
        });

        // Live DB now holds the staged rows.
        assert_eq!(
            read_kind_names(&app_data.join(DB_NAME)),
            vec!["StagedSilk".to_string(), "StagedWool".to_string()]
        );
        // Media promoted, settings applied.
        assert!(app_data.join("fabric/new.jpg").is_file());
        assert_eq!(
            fs::read(app_data.join(SETTINGS_NAME)).unwrap(),
            br#"{"app":{"theme":"restored"}}"#
        );
        // The rollback snapshot holds the original DB + settings.
        assert!(Path::new(&journal.rollback_dir).join(DB_NAME).is_file());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn knowledge_review_release_1_2_0_restore_is_immediately_writable_and_sendable(
    ) {
        const RELEASE_MIGRATION: &str =
            "m20261227_000001_add_file_display_name";
        let root = temp_dir("release-1-2-0-confirm");
        let app_data = root.join("appdata");
        let staging = root.join("staging");
        let rollback = root.join("rollback");
        fs::create_dir_all(&app_data).unwrap();
        let live_db = app_data.join(DB_NAME);
        seed_live_db(&live_db);
        let legacy = root.join("legacy.db");
        create_migrated_db(&legacy, &[], Some(RELEASE_MIGRATION));
        with_migrated_db(&legacy, |db| {
            Box::pin(async move {
                assert_eq!(
                    applied_migrations(db).await.unwrap().last().unwrap(),
                    RELEASE_MIGRATION
                );
                db.execute_unprepared("INSERT INTO fabric (id, name) VALUES (41, 'Restored cotton')").await.unwrap();
            })
        });
        let archive = root.join("release-1.2.0.tar.xz");
        let manifest = serde_json::json!({
            "formatId": FORMAT_ID, "formatVersion": SUPPORTED_FORMAT_VERSION,
            "appVersion": "1.2.0", "migrationVersion": RELEASE_MIGRATION, "createdAt": 0,
            "fileCount": 0, "uncompressedBytes": 0,
            "counts": {"patterns": 0, "fabrics": 1, "projects": 0, "files": 0}
        });
        write_archive(
            &archive,
            &[
                (MANIFEST_NAME, manifest.to_string().as_bytes()),
                (DB_NAME, &fs::read(legacy).unwrap()),
            ],
        );
        let job = "123e4567-e89b-12d3-a456-426614174000";
        tauri::async_runtime::block_on(async {
            let db = open_readwrite(&live_db).await.unwrap();
            crate::database::ensure_local_device(&db).await.unwrap();
            let device = crate::sync::local_device_id(&db).await.unwrap();
            stage_and_validate(
                File::open(&archive).unwrap(),
                &staging,
                &mut |_, _, _| {},
            )
            .await
            .unwrap();
            write_prepared_journal(&app_data, job, &staging, &rollback)
                .unwrap();
            db.execute_unprepared(
                "UPDATE device SET local_seq=73 WHERE is_local=1",
            )
            .await
            .unwrap();
            let settings = app_data.join(SETTINGS_NAME);
            fs::write(&settings, b"live settings").unwrap();
            let staged_path = staging.join(DB_NAME);
            let staged = open_readwrite(&staged_path).await.unwrap();
            staged.execute_unprepared("CREATE TRIGGER reject_backfill BEFORE INSERT ON row_version BEGIN SELECT RAISE(ABORT, 'test backfill failure'); END").await.unwrap();
            staged.close().await.unwrap();
            let failure = confirm_staged_restore(&app_data, &db, job, |_| {
                panic!("failed initialization must not consume source")
            })
            .await
            .unwrap_err();
            assert!(failure.to_string().contains("test backfill failure"));
            assert_eq!(
                crate::sync::local_device_id(&db).await.unwrap(),
                device
            );
            assert_eq!(fs::read(settings).unwrap(), b"live settings");
            assert_eq!(
                read_journal(&app_data).unwrap().unwrap().state,
                JournalState::Prepared
            );
            assert!(!rollback.exists());
            let staged = open_readwrite(&staged_path).await.unwrap();
            assert!(
                crate::sync::local_device_id(&staged).await.is_err(),
                "failed backfill must roll back device seeding"
            );
            staged
                .execute_unprepared("DROP TRIGGER reject_backfill")
                .await
                .unwrap();
            staged.close().await.unwrap();
            assert!(confirm_staged_restore(&app_data, &db, job, |_| {})
                .await
                .unwrap());
            assert_eq!(
                crate::sync::local_device_id(&db).await.unwrap(),
                device
            );
            let entry = knowledge::save_knowledge(
                &db,
                &app_data,
                knowledge::KnowledgeDTO {
                    name: "Immediately writable".into(),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            let sent = crate::sync::changes::to_send(
                &db,
                &[(device.clone(), 73)].into(),
            )
            .await
            .unwrap();
            assert!(sent.iter().any(|change| change.entity == "fabric"
                && change.fields.as_ref().unwrap()["name"]
                    == "Restored cotton"
                && change.vector[&device] > 73));
            assert!(sent.iter().any(|change| change.entity == "knowledge"
                && change.row_uid == entry.id));
            assert!(read_journal(&app_data).unwrap().is_none());
            db.close().await.unwrap();
        });
        fs::remove_dir_all(root).unwrap();
    }
}
