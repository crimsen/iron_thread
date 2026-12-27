//! Export a full app backup (Phase 1) as a `.tar.xz` archive.
//!
//! The backup is a job directory assembled in the cache dir and then streamed into
//! a tarball: a consistent SQLite snapshot (`VACUUM INTO`), the referenced media
//! files (originals + previews), the persisted settings and a `manifest.json`.
//! The frontend flushes the settings store before calling; this command only copies
//! the file.
//!
//! On desktop the native save dialog picks the destination first (cancel = no-op) and
//! the archive is published there without overwriting; on mobile it is written to the
//! cache dir for the frontend to share.
//!
//! No free-space preflight in v1 — a full disk surfaces as an `IOError` and the job
//! dir / partial archive are cleaned up.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sea_orm::{ConnectionTrait, DatabaseBackend, EntityTrait, Statement};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

#[cfg(desktop)]
use tauri_plugin_dialog::DialogExt;

use crate::entities::{file, prelude::File as FileEntity};
use crate::error::MyError;
use crate::utils::fotos::relativize_path;
use crate::DbState;

/// Identifier written into the manifest so a restore can tell the format apart.
const FORMAT_ID: &str = "iron-thread-backup";
/// Manifest schema version.
const FORMAT_VERSION: u32 = 1;
/// Throttle progress events to roughly every 256 KiB.
const PROGRESS_BYTES_STEP: u64 = 256 * 1024;
/// Throttle progress events to roughly every 100 ms.
const PROGRESS_TIME_STEP: Duration = Duration::from_millis(100);

/// Progress payload emitted on `backup-progress` (serialized camelCase).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupProgress {
    phase: &'static str,
    current_bytes: u64,
    total_bytes: u64,
}

/// Result of a successful export: the written archive and whether the frontend
/// should hand it to the system share sheet (mobile) or just confirm the save
/// (desktop, where the user already chose the destination).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: String,
    pub share: bool,
}

/// Manifest written as pretty JSON at the archive root.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format_id: &'static str,
    format_version: u32,
    app_version: String,
    created_at: u64,
    migration_version: Option<String>,
    file_count: u64,
    uncompressed_bytes: u64,
    counts: Counts,
}

/// Row counts per entity, all `COUNT(*)`.
#[derive(Debug, Clone, Serialize)]
struct Counts {
    patterns: u64,
    fabrics: u64,
    projects: u64,
    files: u64,
}

/// A media file to copy into the backup: its path relative to the app data dir.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MediaRef {
    relative: String,
}

/// Emits throttled progress events for one phase.
struct ProgressThrottle {
    step: u64,
    last_emitted_bytes: u64,
    last_emitted_at: Instant,
}

impl ProgressThrottle {
    fn new() -> Self {
        Self {
            step: PROGRESS_BYTES_STEP,
            last_emitted_bytes: 0,
            last_emitted_at: Instant::now(),
        }
    }

    /// Emit when enough bytes or time have passed since the last emit.
    fn maybe_emit(
        &mut self,
        app: &AppHandle,
        phase: &'static str,
        current: u64,
        total: u64,
        force: bool,
    ) {
        let bytes_due =
            current.saturating_sub(self.last_emitted_bytes) >= self.step;
        let time_due = self.last_emitted_at.elapsed() >= PROGRESS_TIME_STEP;
        if !force && !bytes_due && !time_due {
            return;
        }
        self.last_emitted_bytes = current;
        self.last_emitted_at = Instant::now();
        emit_progress(app, phase, current, total);
    }
}

/// Emit a `backup-progress` event, ignoring (but logging) emit failures.
fn emit_progress(
    app: &AppHandle,
    phase: &'static str,
    current_bytes: u64,
    total_bytes: u64,
) {
    let payload = BackupProgress {
        phase,
        current_bytes,
        total_bytes,
    };
    if let Err(e) = app.emit("backup-progress", payload) {
        log::warn!("backup: cannot emit progress ({phase}): {e}");
    }
}

/// Strict `yyyy-MM-dd` validator (equivalent to `^\d{4}-\d{2}-\d{2}$`).
fn is_valid_date_label(label: &str) -> bool {
    let bytes = label.as_bytes();
    if bytes.len() != 10 {
        return false;
    }
    bytes.iter().enumerate().all(|(i, b)| match i {
        4 | 7 => *b == b'-',
        _ => b.is_ascii_digit(),
    })
}

/// The fallback label used when the supplied one is not a valid `yyyy-MM-dd`.
fn sanitize_date_label(label: &str) -> String {
    if is_valid_date_label(label) {
        label.to_string()
    } else {
        "backup".to_string()
    }
}

/// Escape single quotes for interpolation into a SQL string literal.
fn escape_sql_literal(path: &str) -> String {
    path.replace('\'', "''")
}

/// Deduplicate a stream of stored paths into media refs (order preserved).
///
/// Pure helper so the selection logic is testable without a Tauri app handle.
fn dedup_media_refs(paths: impl Iterator<Item = String>) -> Vec<MediaRef> {
    let mut seen = std::collections::HashSet::new();
    let mut refs = Vec::new();
    for path in paths {
        if seen.insert(path.clone()) {
            refs.push(MediaRef { relative: path });
        }
    }
    refs
}

/// Collect the media files referenced by the `file` table (originals + previews).
///
/// Paths are returned relative to the app data dir; duplicates are collapsed so a
/// path shared by two rows is copied (and counted) once.
fn collect_media_refs(files: &[file::Model], app: &AppHandle) -> Vec<MediaRef> {
    let paths = files.iter().flat_map(|f| {
        std::iter::once(f.path.as_str())
            .chain(f.preview_path.as_deref())
            .map(|p| relativize_path(app, p))
    });
    dedup_media_refs(paths)
}

/// Copy referenced media into `<job>/media/<relative>` (same layout as the app data
/// dir), returning the number of files copied and the total bytes written.
///
/// Missing source files are skipped with a warning. Emits throttled `media` progress.
fn copy_media(
    app: &AppHandle,
    app_data_dir: &Path,
    media_root: &Path,
    refs: &[MediaRef],
) -> Result<(u64, u64), MyError> {
    let total_bytes: u64 = refs
        .iter()
        .filter_map(|r| fs::metadata(app_data_dir.join(&r.relative)).ok())
        .map(|m| m.len())
        .sum();

    let mut throttle = ProgressThrottle::new();
    throttle.maybe_emit(app, "media", 0, total_bytes, true);

    let mut copied = 0u64;
    let mut written = 0u64;
    for r in refs {
        let source = app_data_dir.join(&r.relative);
        if !source.is_file() {
            log::warn!(
                "backup: referenced media missing, skipping {}",
                r.relative
            );
            continue;
        }
        let dest = media_root.join(&r.relative);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&source, &dest)?;
        copied += 1;
        written += fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
        throttle.maybe_emit(app, "media", written, total_bytes, false);
    }
    throttle.maybe_emit(app, "media", written, total_bytes, true);
    Ok((copied, written))
}

/// Copy `settings.json` into the job dir, or write an empty stub so a restore does
/// not inherit the destination's preferences.
fn copy_settings(app_data_dir: &Path, job_dir: &Path) -> Result<(), MyError> {
    let src = app_data_dir.join("settings.json");
    let dst = job_dir.join("settings.json");
    if src.is_file() {
        fs::copy(&src, &dst)?;
    } else {
        fs::write(&dst, br#"{"app":{}}"#)?;
    }
    Ok(())
}

/// Read the newest applied migration version from `seaql_migrations`.
async fn migration_version(db: &sea_orm::DatabaseConnection) -> Option<String> {
    let row = db
        .query_one_raw(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT version FROM seaql_migrations ORDER BY version DESC LIMIT 1"
                .to_owned(),
        ))
        .await
        .ok()??;
    row.try_get::<String>("", "version").ok()
}

/// `COUNT(*)` for a table. Errors are logged and reported as 0 (non-fatal).
async fn count_rows(db: &sea_orm::DatabaseConnection, table: &str) -> u64 {
    let Ok(Some(row)) = db
        .query_one_raw(Statement::from_string(
            DatabaseBackend::Sqlite,
            format!("SELECT COUNT(*) AS n FROM {table}"),
        ))
        .await
    else {
        return 0;
    };
    row.try_get::<i64>("", "n").map(|n| n as u64).unwrap_or(0)
}

/// Build the `.tar.xz` archive into an already-opened file, emitting throttled
/// `archive` progress by bytes written. Returns the same file so the caller can
/// sync and publish it.
///
/// Top-level entries, in order: `manifest.json`, `iron_thread.db`, `settings.json`,
/// then the `media/` tree.
fn write_archive(
    app: &AppHandle,
    job_dir: &Path,
    file: File,
    total_uncompressed: u64,
) -> Result<File, MyError> {
    let mut throttle = ProgressThrottle::new();
    let mut on_progress = |current: u64, total: u64| {
        throttle.maybe_emit(app, "archive", current, total, false);
    };
    build_archive(job_dir, file, total_uncompressed, &mut on_progress)
}

/// Build the `.tar.xz` archive into `file`, reporting uncompressed bytes fed to tar
/// via `on_progress`. Separated from {@link write_archive} so it is testable without
/// a Tauri app handle.
fn build_archive(
    job_dir: &Path,
    file: File,
    total_uncompressed: u64,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<File, MyError> {
    let xz = xz_native::XzWriter::new(file, 6)
        .map_err(|e| MyError::Validation(format!("xz init failed: {e}")))?;
    let mut tar = tar::Builder::new(xz);

    on_progress(0, total_uncompressed);
    let mut fed = 0u64;

    // Fixed top-level entries first (the restore reads the manifest before the rest).
    for name in ["manifest.json", "iron_thread.db", "settings.json"] {
        append_job_file(
            &mut tar,
            job_dir,
            name,
            on_progress,
            &mut fed,
            total_uncompressed,
        )?;
    }

    // Then the media tree, preserving its `media/...` layout.
    let media_root = job_dir.join("media");
    if media_root.is_dir() {
        append_tree(
            &mut tar,
            &media_root,
            "media",
            on_progress,
            &mut fed,
            total_uncompressed,
        )?;
    }

    tar.finish()?;
    let file = tar
        .into_inner()?
        .finish()
        .map_err(|e| MyError::Validation(format!("xz finish failed: {e}")))?;
    on_progress(total_uncompressed, total_uncompressed);
    Ok(file)
}

/// Append `<job_dir>/<name>` to the tar as top-level entry `<name>`.
fn append_job_file(
    tar: &mut tar::Builder<xz_native::XzWriter<File>>,
    job_dir: &Path,
    name: &str,
    on_progress: &mut dyn FnMut(u64, u64),
    fed: &mut u64,
    total: u64,
) -> Result<(), MyError> {
    let src = job_dir.join(name);
    let len = fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
    tar.append_path_with_name(&src, name)?;
    *fed += len;
    on_progress(*fed, total);
    Ok(())
}

/// Append every file under `root` to the tar, preserving a `prefix/...` layout.
fn append_tree(
    tar: &mut tar::Builder<xz_native::XzWriter<File>>,
    root: &Path,
    prefix: &str,
    on_progress: &mut dyn FnMut(u64, u64),
    fed: &mut u64,
    total: u64,
) -> Result<(), MyError> {
    let mut stack = vec![(root.to_path_buf(), prefix.to_string())];
    while let Some((dir, rel_prefix)) = stack.pop() {
        for entry in fs::read_dir(&dir)?.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel = format!("{rel_prefix}/{name}");
            if path.is_dir() {
                stack.push((path, rel));
            } else if path.is_file() {
                let len = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                tar.append_path_with_name(&path, &rel)?;
                *fed += len;
                on_progress(*fed, total);
            }
        }
    }
    Ok(())
}

/// Remove a path (file or dir) ignoring "not found".
fn remove_quiet(path: &Path) {
    if path.is_dir() {
        fs::remove_dir_all(path).ok();
    } else {
        fs::remove_file(path).ok();
    }
}

/// Remove a file ignoring "not found" — never touches a directory, so a colliding
/// directory is never deleted.
fn remove_file_quiet(path: &Path) {
    fs::remove_file(path).ok();
}

/// Export a full backup archive.
///
/// `date_label` is the frontend-supplied `yyyy-MM-dd` (UTC); an invalid label falls
/// back to `"backup"`. Progress is reported on `backup-progress`.
///
/// Returns `None` when the user cancels the desktop save dialog (no work done);
/// otherwise the written archive plus whether the frontend should share it (mobile).
#[tauri::command]
pub async fn export_backup(
    state: State<'_, DbState>,
    app: AppHandle,
    date_label: String,
) -> Result<Option<ExportResult>, MyError> {
    export_impl(&app, &state.db, &date_label).await
}

/// Create a fresh job directory under the app cache dir.
///
/// Returns the cache dir (the mobile archive destination) and the job dir.
fn create_job_dir(app: &AppHandle) -> Result<(PathBuf, PathBuf), MyError> {
    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| MyError::Validation(format!("no cache dir: {e}")))?;
    fs::create_dir_all(&cache_dir)?;
    let job_dir =
        cache_dir.join(format!("backup-job-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&job_dir)?;
    Ok((cache_dir, job_dir))
}

/// Desktop export: ask for a destination first (a cancel allocates nothing), then
/// build and publish the archive there without overwriting an existing file.
#[cfg(desktop)]
async fn export_impl(
    app: &AppHandle,
    db: &sea_orm::DatabaseConnection,
    date_label: &str,
) -> Result<Option<ExportResult>, MyError> {
    let default_name = format!(
        "iron-thread-backup-{}.tar.xz",
        sanitize_date_label(date_label)
    );
    let Some(dest) = pick_save_path(app, default_name).await else {
        return Ok(None);
    };

    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))?;
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| {
            MyError::Validation(format!(
                "no destination folder for {}",
                dest.display()
            ))
        })?;

    let (_cache_dir, job_dir) = create_job_dir(app)?;
    let result =
        write_desktop_archive(app, db, &app_data_dir, &job_dir, parent, &dest)
            .await;
    remove_quiet(&job_dir);
    result
}

/// Reserve a temp file in the destination folder, build the archive into it, sync it,
/// then publish it without overwriting. Only the temp file we created is removed.
#[cfg(desktop)]
async fn write_desktop_archive(
    app: &AppHandle,
    db: &sea_orm::DatabaseConnection,
    app_data_dir: &Path,
    job_dir: &Path,
    parent: &Path,
    dest: &Path,
) -> Result<Option<ExportResult>, MyError> {
    let tmp = parent.join(format!(
        ".iron-thread-backup-{}.tar.xz.partial",
        uuid::Uuid::new_v4()
    ));
    // Reserve exclusively: never truncate or overwrite a colliding file.
    let file = reserve_exclusive(&tmp)?;
    let file = match build_backup(app, db, app_data_dir, job_dir, file).await {
        Ok(file) => file,
        Err(e) => {
            remove_file_quiet(&tmp);
            return Err(e);
        }
    };
    // Sync the same handle, then close it before linking (Windows sharing).
    if let Err(e) = file.sync_all() {
        remove_file_quiet(&tmp);
        return Err(e.into());
    }
    drop(file);
    publish_no_overwrite(&tmp, dest)?;

    Ok(Some(ExportResult {
        path: dest.to_string_lossy().into_owned(),
        share: false,
    }))
}

/// Mobile export: build in the cache dir and let the frontend open the share sheet.
#[cfg(mobile)]
async fn export_impl(
    app: &AppHandle,
    db: &sea_orm::DatabaseConnection,
    date_label: &str,
) -> Result<Option<ExportResult>, MyError> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))?;
    let (cache_dir, job_dir) = create_job_dir(app)?;
    let result = write_mobile_archive(
        app,
        db,
        &app_data_dir,
        &cache_dir,
        &job_dir,
        date_label,
    )
    .await;
    remove_quiet(&job_dir);
    result
}

/// Build the mobile archive into the cache dir and rename it into place.
#[cfg(mobile)]
async fn write_mobile_archive(
    app: &AppHandle,
    db: &sea_orm::DatabaseConnection,
    app_data_dir: &Path,
    cache_dir: &Path,
    job_dir: &Path,
    date_label: &str,
) -> Result<Option<ExportResult>, MyError> {
    let label = sanitize_date_label(date_label);
    let final_path =
        cache_dir.join(format!("iron-thread-backup-{label}.tar.xz"));
    let partial_path =
        cache_dir.join(format!("iron-thread-backup-{label}.tar.xz.partial"));

    let file = File::create(&partial_path)?;
    let file = match build_backup(app, db, app_data_dir, job_dir, file).await {
        Ok(file) => file,
        Err(e) => {
            remove_file_quiet(&partial_path);
            return Err(e);
        }
    };
    drop(file);
    if let Err(e) = fs::rename(&partial_path, &final_path) {
        remove_file_quiet(&partial_path);
        return Err(e.into());
    }

    Ok(Some(ExportResult {
        path: final_path.to_string_lossy().into_owned(),
        share: true,
    }))
}

/// Show the native "Save as" dialog and return the chosen path (`None` on cancel).
#[cfg(desktop)]
async fn pick_save_path(
    app: &AppHandle,
    default_name: String,
) -> Option<PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_file_name(default_name)
        .save_file(move |path| {
            let _ = tx.send(path.and_then(|p| p.into_path().ok()));
        });
    rx.await.ok().flatten()
}

/// Reserve a new file at `path` exclusively (`create_new`), owner-only on Unix, so a
/// colliding file/dir is never truncated or overwritten.
#[cfg(desktop)]
fn reserve_exclusive(path: &Path) -> Result<File, MyError> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            MyError::Validation(format!(
                "temp file already exists: {}",
                path.display()
            ))
        } else {
            MyError::Validation(format!(
                "could not create {}: {e}",
                path.display()
            ))
        }
    })
}

/// Publish `tmp` at `dest` without overwriting an existing destination.
///
/// A hard link creates the destination only if it does not exist yet, so there is no
/// check-then-rename race. Filesystems without hard-link support fail safely (the
/// destination is left untouched); the temp file is removed either way.
#[cfg(desktop)]
fn publish_no_overwrite(tmp: &Path, dest: &Path) -> Result<(), MyError> {
    let result = fs::hard_link(tmp, dest).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            MyError::Validation(format!(
                "destination already exists: {}",
                dest.display()
            ))
        } else {
            MyError::Validation(format!(
                "could not write {}: {e}",
                dest.display()
            ))
        }
    });
    remove_file_quiet(tmp);
    result
}

/// The backup pipeline: assemble the job dir and stream it into `archive_out`.
///
/// Returns `archive_out` so the caller can sync and publish it.
async fn build_backup(
    app: &AppHandle,
    db: &sea_orm::DatabaseConnection,
    app_data_dir: &Path,
    job_dir: &Path,
    archive_out: File,
) -> Result<File, MyError> {
    // 1. Consistent DB snapshot via VACUUM INTO.
    let snapshot_path = job_dir.join("iron_thread.db");
    let snapshot_sql = format!(
        "VACUUM INTO '{}'",
        escape_sql_literal(&snapshot_path.to_string_lossy())
    );
    db.execute_unprepared(&snapshot_sql).await?;
    emit_progress(app, "snapshot", 0, 0);

    // 2. Referenced media only.
    let files: Vec<file::Model> = FileEntity::find().all(db).await?;
    let refs = collect_media_refs(&files, app);
    let media_root = job_dir.join("media");
    fs::create_dir_all(&media_root)?;
    let (file_count, media_bytes) =
        copy_media(app, app_data_dir, &media_root, &refs)?;

    // 3. Settings (copied or empty stub).
    copy_settings(app_data_dir, job_dir)?;
    emit_progress(app, "settings", 0, 0);

    // 4. Manifest.
    let db_bytes = fs::metadata(&snapshot_path).map(|m| m.len()).unwrap_or(0);
    let settings_bytes = fs::metadata(job_dir.join("settings.json"))
        .map(|m| m.len())
        .unwrap_or(0);
    let uncompressed_bytes = db_bytes + settings_bytes + media_bytes;

    let version = app.package_info().version.to_string();
    let manifest = Manifest {
        format_id: FORMAT_ID,
        format_version: FORMAT_VERSION,
        app_version: version,
        created_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        migration_version: migration_version(db).await,
        file_count,
        uncompressed_bytes,
        counts: Counts {
            patterns: count_rows(db, "pattern").await,
            fabrics: count_rows(db, "fabric").await,
            projects: count_rows(db, "project").await,
            files: count_rows(db, "file").await,
        },
    };
    let manifest_json =
        serde_json::to_string_pretty(&manifest).map_err(|e| {
            MyError::Validation(format!("manifest serialize failed: {e}"))
        })?;
    let mut manifest_file = File::create(job_dir.join("manifest.json"))?;
    manifest_file.write_all(manifest_json.as_bytes())?;

    // 5. Archive into the caller-provided file (the caller syncs and publishes it).
    write_archive(app, job_dir, archive_out, uncompressed_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_label_accepts_strict_yyyy_mm_dd_only() {
        assert!(is_valid_date_label("2026-12-26"));
        assert!(is_valid_date_label("0000-00-00"));
        // Rejected: separators, length, non-digits.
        assert!(!is_valid_date_label("2026/12/26"));
        assert!(!is_valid_date_label("2026-1-26"));
        assert!(!is_valid_date_label("26-12-2026"));
        assert!(!is_valid_date_label("2026-12-2"));
        assert!(!is_valid_date_label("20261226"));
        assert!(!is_valid_date_label("abcd-ef-gh"));
        assert!(!is_valid_date_label(""));
    }

    #[test]
    fn sanitize_date_label_falls_back_to_backup() {
        assert_eq!(sanitize_date_label("2026-12-26"), "2026-12-26");
        assert_eq!(sanitize_date_label("../escape"), "backup");
        assert_eq!(sanitize_date_label("2026-12-26/x"), "backup");
    }

    #[test]
    fn escape_sql_literal_doubles_single_quotes() {
        assert_eq!(escape_sql_literal("/a/b.db"), "/a/b.db");
        assert_eq!(escape_sql_literal("/o'brien/x.db"), "/o''brien/x.db");
    }

    #[test]
    fn manifest_field_set_is_stable() {
        let manifest = Manifest {
            format_id: FORMAT_ID,
            format_version: FORMAT_VERSION,
            app_version: "1.1.0".into(),
            created_at: 1_700_000_000,
            migration_version: Some("m20261226_000001".into()),
            file_count: 3,
            uncompressed_bytes: 4096,
            counts: Counts {
                patterns: 1,
                fabrics: 2,
                projects: 3,
                files: 3,
            },
        };
        let json = serde_json::to_value(&manifest).unwrap();
        let obj = json.as_object().expect("manifest is an object");
        let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec![
                "appVersion",
                "counts",
                "createdAt",
                "fileCount",
                "formatId",
                "formatVersion",
                "migrationVersion",
                "uncompressedBytes",
            ]
        );
        assert_eq!(obj["formatId"], "iron-thread-backup");
        assert_eq!(obj["formatVersion"], 1);
        assert_eq!(obj["createdAt"], 1_700_000_000u64);
        assert_eq!(obj["fileCount"], 3);
        let counts = obj["counts"].as_object().unwrap();
        let mut count_keys: Vec<&str> =
            counts.keys().map(String::as_str).collect();
        count_keys.sort_unstable();
        assert_eq!(
            count_keys,
            vec!["fabrics", "files", "patterns", "projects"]
        );
    }

    #[test]
    fn dedup_media_refs_returns_originals_and_previews_without_duplicates() {
        let models = [
            file::Model {
                id: 1,
                path: "pattern/a.pdf".into(),
                preview_path: Some("pattern/a.thumb.png".into()),
                display_name: None,
                pattern_id: Some(1),
                fabric_id: None,
                project_id: None,
                is_main: false,
            },
            file::Model {
                id: 2,
                path: "fabric/b.jpg".into(),
                preview_path: Some("fabric/b.preview.jpg".into()),
                display_name: None,
                pattern_id: None,
                fabric_id: Some(1),
                project_id: None,
                is_main: false,
            },
            // No preview.
            file::Model {
                id: 3,
                path: "project/c.jpg".into(),
                preview_path: None,
                display_name: None,
                pattern_id: None,
                fabric_id: None,
                project_id: Some(1),
                is_main: true,
            },
            // Duplicate path must be collapsed.
            file::Model {
                id: 4,
                path: "fabric/b.jpg".into(),
                preview_path: None,
                display_name: None,
                pattern_id: None,
                fabric_id: Some(2),
                project_id: None,
                is_main: false,
            },
        ];

        // Mirror what `collect_media_refs` feeds in, minus the app-handle relativization
        // (which is a no-op for these already-relative paths).
        let paths = models.iter().flat_map(|f| {
            std::iter::once(f.path.clone()).chain(f.preview_path.clone())
        });
        let refs = dedup_media_refs(paths);
        let rels: Vec<&str> =
            refs.iter().map(|r| r.relative.as_str()).collect();
        assert_eq!(
            rels,
            vec![
                "pattern/a.pdf",
                "pattern/a.thumb.png",
                "fabric/b.jpg",
                "fabric/b.preview.jpg",
                "project/c.jpg",
            ]
        );
    }

    #[test]
    fn build_archive_contains_expected_top_level_entries() {
        let job_dir = std::env::temp_dir()
            .join(format!("iron-thread-backup-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(job_dir.join("media/pattern")).unwrap();
        fs::create_dir_all(job_dir.join("media/fabric")).unwrap();
        fs::write(
            job_dir.join("manifest.json"),
            br#"{"formatId":"iron-thread-backup"}"#,
        )
        .unwrap();
        fs::write(job_dir.join("iron_thread.db"), b"sqlite-snapshot").unwrap();
        fs::write(job_dir.join("settings.json"), br#"{"app":{}}"#).unwrap();
        fs::write(job_dir.join("media/pattern/a.pdf"), b"pdf").unwrap();
        fs::write(job_dir.join("media/fabric/b.jpg"), b"jpg").unwrap();
        fs::write(job_dir.join("media/fabric/b.preview.jpg"), b"jpg").unwrap();

        let out = job_dir.join("out.tar.xz");
        let mut progress_calls = 0usize;
        build_archive(
            &job_dir,
            File::create(&out).unwrap(),
            100,
            &mut |_, _| progress_calls += 1,
        )
        .expect("archive should build");
        assert!(progress_calls > 0, "progress callback should fire");

        // The archive must be a valid .tar.xz with the expected top-level entries.
        let file = File::open(&out).unwrap();
        let reader = xz_native::XzReader::new(std::io::BufReader::new(file));
        let mut archive = tar::Archive::new(reader);
        let names: Vec<String> = archive
            .entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().to_string_lossy().into_owned())
            .collect();

        for expected in [
            "manifest.json",
            "iron_thread.db",
            "settings.json",
            "media/pattern/a.pdf",
            "media/fabric/b.jpg",
            "media/fabric/b.preview.jpg",
        ] {
            assert!(
                names.iter().any(|n| n == expected),
                "missing {expected}: {names:?}"
            );
        }
        assert_eq!(names.len(), 6, "no stray entries: {names:?}");

        fs::remove_dir_all(&job_dir).ok();
    }

    fn publish_test_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("iron-thread-publish-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(desktop)]
    #[test]
    fn publish_no_overwrite_creates_destination_and_removes_temp() {
        let dir = publish_test_dir();
        let tmp = dir.join(".tmp.partial");
        let dest = dir.join("out.tar.xz");
        fs::write(&tmp, b"archive").unwrap();

        publish_no_overwrite(&tmp, &dest).unwrap();

        assert_eq!(fs::read(&dest).unwrap(), b"archive");
        assert!(!tmp.exists(), "temp file should be removed");
        fs::remove_dir_all(&dir).ok();
    }

    #[cfg(desktop)]
    #[test]
    fn publish_no_overwrite_refuses_existing_destination_and_cleans_temp() {
        let dir = publish_test_dir();
        let tmp = dir.join(".tmp.partial");
        let dest = dir.join("out.tar.xz");
        fs::write(&tmp, b"new").unwrap();
        fs::write(&dest, b"existing").unwrap();

        let err = publish_no_overwrite(&tmp, &dest).unwrap_err();

        assert!(
            err.to_string().contains("already exists"),
            "unexpected error: {err}"
        );
        assert_eq!(
            fs::read(&dest).unwrap(),
            b"existing",
            "destination must stay untouched"
        );
        assert!(!tmp.exists(), "temp file should be removed");
        fs::remove_dir_all(&dir).ok();
    }

    #[cfg(desktop)]
    #[test]
    fn publish_no_overwrite_fails_safely_when_destination_dir_missing() {
        let dir = publish_test_dir();
        let tmp = dir.join(".tmp.partial");
        fs::write(&tmp, b"data").unwrap();
        let dest = dir.join("missing").join("out.tar.xz");

        let err = publish_no_overwrite(&tmp, &dest).unwrap_err();

        assert!(!dest.exists(), "destination must not be created");
        assert!(!tmp.exists(), "temp file should be removed");
        assert!(
            err.to_string().contains("could not write"),
            "unexpected error: {err}"
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[cfg(desktop)]
    #[test]
    fn reserve_exclusive_refuses_colliding_file_and_keeps_bytes() {
        let dir = publish_test_dir();
        let tmp = dir.join(".tmp.partial");
        fs::write(&tmp, b"existing").unwrap();

        let err = reserve_exclusive(&tmp).unwrap_err();

        assert!(
            err.to_string().contains("already exists"),
            "unexpected error: {err}"
        );
        assert_eq!(
            fs::read(&tmp).unwrap(),
            b"existing",
            "colliding file must stay untouched"
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[cfg(desktop)]
    #[test]
    fn reserve_exclusive_creates_new_file_owner_only_on_unix() {
        let dir = publish_test_dir();
        let tmp = dir.join(".tmp.partial");

        let file = reserve_exclusive(&tmp).unwrap();
        drop(file);

        assert!(tmp.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&tmp).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "owner-only permissions");
        }
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn remove_file_quiet_never_removes_a_directory() {
        let dir = publish_test_dir();
        let sub = dir.join("subdir");
        fs::create_dir_all(&sub).unwrap();

        remove_file_quiet(&sub);

        assert!(sub.is_dir(), "directory must survive cleanup");
        fs::remove_dir_all(&dir).ok();
    }
}
