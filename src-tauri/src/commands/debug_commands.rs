//! Export the app's log files as a `.tar.xz` archive, so a bug report can be sent
//! from a device where the log directory is not otherwise reachable.
//!
//! Alongside the logs the archive carries an `info.txt` with technical context
//! (app version, platform, DB migration state, a small settings whitelist), so a
//! report can be triaged without follow-up questions.
//!
//! Privacy: that file holds technical values only. It must never include user
//! content such as fabric/pattern/project names, photo paths or notes. The app's
//! privacy statement already covers the log export.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sea_orm::{
    ConnectionTrait, DatabaseBackend, DatabaseConnection, Statement,
};
use tauri::{AppHandle, Manager, State};

use crate::error::MyError;
use crate::DbState;

#[cfg(desktop)]
use crate::utils::desktop_files::{
    pick_save_path, publish_no_overwrite, remove_file_quiet, reserve_exclusive,
};

/// Settings keys bundled into `info.txt`, in a fixed order. A whitelist, so no
/// unrelated preference leaks into the report.
const SETTINGS_KEYS: [&str; 5] = [
    "photoQuality",
    "autoDeleteUnusedFabrics",
    "orientation",
    "theme",
    "locale",
];

/// The `*.log` files directly under `log_dir`, so the count is known before the
/// archive is written.
fn collect_log_files(log_dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(log_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("log"))
                    .unwrap_or(false)
        })
        .collect()
}

/// Bundle every `*.log` file under `log_dir` plus an in-memory `info.txt` into a
/// `.tar.xz` written to `file`. Returns the number of log files added and the file
/// handle (so the caller can sync it before publishing).
fn bundle_logs(
    log_dir: &Path,
    info: &str,
    file: fs::File,
) -> Result<(usize, fs::File), MyError> {
    let logs = collect_log_files(log_dir);
    let count = logs.len();

    let xz = xz_native::XzWriter::new(file, 6)
        .map_err(|e| MyError::Validation(format!("xz init failed: {e}")))?;
    let mut tar = tar::Builder::new(xz);

    // `info.txt` first (in-memory entry), then the log files.
    let mut header = tar::Header::new_gnu();
    header.set_size(info.len() as u64);
    header.set_entry_type(tar::EntryType::Regular);
    header.set_mode(0o644);
    header.set_path("info.txt")?;
    header.set_cksum();
    tar.append(&header, info.as_bytes())?;

    for path in &logs {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "app.log".into());
        tar.append_path_with_name(path, name)?;
    }

    tar.finish()?;
    let file = tar
        .into_inner()?
        .finish()
        .map_err(|e| MyError::Validation(format!("xz finish failed: {e}")))?;
    Ok((count, file))
}

/// Technical fields written as `key: value` lines into `info.txt`.
///
/// Kept dependency-free (plain owned values) so {@link info_text} stays pure and
/// testable without a Tauri app or a database.
struct InfoFields {
    exported_at_unix: u64,
    app_version: String,
    bundle_identifier: String,
    platform: String,
    /// Real OS version from `tauri-plugin-os` (the webview's user agent freezes it).
    os_version: String,
    user_agent: Option<String>,
    db_path: String,
    db_size_bytes: Option<u64>,
    migrations: Vec<String>,
    settings: Vec<(String, String)>,
    log_files: usize,
}

/// Render {@link InfoFields} as deterministic `key: value` lines (fixed order).
///
/// Privacy: technical values only — never user content (see the module doc).
fn info_text(fields: &InfoFields) -> String {
    let mut out = String::new();
    out.push_str(&format!("exported_at_unix: {}\n", fields.exported_at_unix));
    out.push_str(&format!("app_version: {}\n", fields.app_version));
    out.push_str(&format!(
        "bundle_identifier: {}\n",
        fields.bundle_identifier
    ));
    out.push_str(&format!("platform: {}\n", fields.platform));
    out.push_str(&format!("os_version: {}\n", fields.os_version));
    if let Some(agent) = &fields.user_agent {
        out.push_str(&format!("user_agent: {agent}\n"));
    }
    out.push_str(&format!("db_path: {}\n", fields.db_path));
    out.push_str(&format!(
        "db_size_bytes: {}\n",
        fields
            .db_size_bytes
            .map(|b| b.to_string())
            .unwrap_or_else(|| "unknown".into())
    ));
    out.push_str(&format!("migrations_count: {}\n", fields.migrations.len()));
    out.push_str(&format!("migrations: {}\n", fields.migrations.join(",")));
    for (key, value) in &fields.settings {
        out.push_str(&format!("{key}: {value}\n"));
    }
    out.push_str(&format!("log_files: {}\n", fields.log_files));
    out
}

/// The applied migration `version` values in application order, or an empty vec
/// when the `seaql_migrations` table does not exist yet (fresh DB).
async fn applied_migrations(db: &DatabaseConnection) -> Vec<String> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT version FROM seaql_migrations ORDER BY version ASC"
                .to_owned(),
        ))
        .await
        .unwrap_or_default();
    rows.iter()
        .filter_map(|row| row.try_get::<String>("", "version").ok())
        .collect()
}

/// Read the {@link SETTINGS_KEYS} whitelist from `settings.json`.
///
/// Tolerates a missing or corrupt file: each key then falls back to `unknown`.
fn read_settings(app_data_dir: &Path) -> Vec<(String, String)> {
    let app = fs::read_to_string(app_data_dir.join("settings.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|value| value.get("app").cloned());

    SETTINGS_KEYS
        .iter()
        .map(|key| {
            let value = app
                .as_ref()
                .and_then(|a| a.get(*key))
                .map(|v| match v {
                    serde_json::Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .unwrap_or_else(|| "unknown".into());
            ((*key).to_string(), value)
        })
        .collect()
}

/// Current Unix time in seconds, or `0` when the clock is before the epoch.
fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Collect the technical `info.txt` fields shared by both export commands.
///
/// Privacy: technical values only — never user content (see the module doc).
async fn build_info_fields(
    app: &AppHandle,
    db: &DatabaseConnection,
    log_dir: &Path,
    app_data_dir: &Path,
    user_agent: Option<String>,
    exported_at_unix: u64,
) -> InfoFields {
    let db_path = app_data_dir.join("iron_thread.db");
    let db_size_bytes = fs::metadata(&db_path).map(|m| m.len()).ok();
    InfoFields {
        exported_at_unix,
        app_version: app.package_info().version.to_string(),
        bundle_identifier: app.config().identifier.clone(),
        platform: tauri_plugin_os::platform().to_string(),
        os_version: tauri_plugin_os::version().to_string(),
        user_agent: user_agent.filter(|s| !s.trim().is_empty()),
        db_path: db_path.to_string_lossy().into_owned(),
        db_size_bytes,
        migrations: applied_migrations(db).await,
        settings: read_settings(app_data_dir),
        log_files: collect_log_files(log_dir).len(),
    }
}

/// Bundle all log files plus an `info.txt` into a `.tar.xz` in the cache directory
/// and return its path.
///
/// Android's WebView cannot reach the log directory and `tauri-plugin-log` has no path
/// API, so the archive is built here; the frontend then hands it to the system share
/// sheet. `.tar.xz` is produced with pure-Rust crates, so it needs no C toolchain on
/// Android.
#[tauri::command]
pub async fn export_debug_logs(
    app: AppHandle,
    state: State<'_, DbState>,
    user_agent: Option<String>,
) -> Result<String, MyError> {
    let log_dir = app
        .path()
        .app_log_dir()
        .map_err(|e| MyError::Validation(format!("no log dir: {e}")))?;
    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| MyError::Validation(format!("no cache dir: {e}")))?;
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))?;
    fs::create_dir_all(&cache_dir)?;

    let ts = now_unix();
    let out = cache_dir.join(format!("iron-thread-logs-{ts}.tar.xz"));

    let fields = build_info_fields(
        &app,
        &state.db,
        &log_dir,
        &app_data_dir,
        user_agent,
        ts,
    )
    .await;

    let file = fs::File::create(&out)?;
    let (count, _file) = bundle_logs(&log_dir, &info_text(&fields), file)?;
    log::info!(
        "export_debug_logs: bundled {count} log file(s) into {}",
        out.display()
    );
    Ok(out.to_string_lossy().into_owned())
}

/// Save the log bundle to a user-chosen file (desktop only).
///
/// Returns `None` when the user cancels the native save dialog (nothing is written
/// and no archive is generated); otherwise the saved path. Never overwrites an
/// existing file.
#[tauri::command]
pub async fn save_debug_logs(
    app: AppHandle,
    state: State<'_, DbState>,
    user_agent: Option<String>,
) -> Result<Option<String>, MyError> {
    save_debug_logs_impl(&app, &state.db, user_agent).await
}

#[cfg(desktop)]
async fn save_debug_logs_impl(
    app: &AppHandle,
    db: &DatabaseConnection,
    user_agent: Option<String>,
) -> Result<Option<String>, MyError> {
    let ts = now_unix();
    let default_name = format!("iron-thread-logs-{ts}.tar.xz");
    // Ask for the destination first: a cancel allocates nothing.
    let Some(dest) = pick_save_path(app, default_name).await else {
        return Ok(None);
    };

    let log_dir = app
        .path()
        .app_log_dir()
        .map_err(|e| MyError::Validation(format!("no log dir: {e}")))?;
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))?;

    let fields =
        build_info_fields(app, db, &log_dir, &app_data_dir, user_agent, ts)
            .await;
    write_logs_archive(&log_dir, &info_text(&fields), &dest)?;
    log::info!("save_debug_logs: archive saved");
    Ok(Some(dest.to_string_lossy().into_owned()))
}

#[cfg(mobile)]
async fn save_debug_logs_impl(
    _app: &AppHandle,
    _db: &DatabaseConnection,
    _user_agent: Option<String>,
) -> Result<Option<String>, MyError> {
    Err(MyError::Validation(
        "save_debug_logs is only available on desktop".into(),
    ))
}

/// Build the archive into an exclusively reserved temp file next to `dest`, sync it,
/// then publish it without overwriting. Only the temp file we created is removed.
#[cfg(desktop)]
fn write_logs_archive(
    log_dir: &Path,
    info: &str,
    dest: &Path,
) -> Result<(), MyError> {
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| {
            MyError::Validation(format!(
                "no destination folder for {}",
                dest.display()
            ))
        })?;
    let tmp = parent.join(format!(
        ".iron-thread-logs-{}.tar.xz.partial",
        uuid::Uuid::new_v4()
    ));
    // Reserve exclusively: never truncate or overwrite a colliding file.
    let file = reserve_exclusive(&tmp)?;
    let file = match bundle_logs(log_dir, info, file) {
        Ok((_count, file)) => file,
        Err(e) => {
            remove_file_quiet(&tmp);
            return Err(e);
        }
    };
    // Sync the same handle, then close it before linking (Windows sharing).
    let synced = file.sync_all();
    drop(file);
    if let Err(e) = synced {
        remove_file_quiet(&tmp);
        return Err(e.into());
    }
    publish_no_overwrite(&tmp, dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("iron-thread-{name}-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn bundle_logs_writes_a_readable_tar_xz_with_logs_and_info() {
        let dir = temp_dir("logs");
        fs::write(dir.join("app.log"), b"current\n").unwrap();
        fs::write(dir.join("app_2026-01-01.log"), b"rotated\n").unwrap();
        fs::write(dir.join("ignore.txt"), b"not a log\n").unwrap();
        let out = dir.join("out.tar.xz");

        let file = fs::File::create(&out).unwrap();
        let (count, _file) = bundle_logs(&dir, "app_version: 0.1.0\n", file)
            .expect("bundle should succeed");
        assert_eq!(count, 2, "only *.log files are counted");
        assert!(out.exists());

        // The archive must be a valid .tar.xz holding info.txt + exactly the log files.
        let file = fs::File::open(&out).unwrap();
        let reader = xz_native::XzReader::new(std::io::BufReader::new(file));
        let mut archive = tar::Archive::new(reader);
        let mut names: Vec<String> = Vec::new();
        let mut info = String::new();
        for entry in archive.entries().unwrap() {
            let mut entry = entry.unwrap();
            let name = entry.path().unwrap().to_string_lossy().into_owned();
            if name == "info.txt" {
                use std::io::Read;
                entry.read_to_string(&mut info).unwrap();
            }
            names.push(name);
        }
        assert_eq!(names.len(), 3);
        assert!(names.iter().any(|n| n == "info.txt"));
        assert!(names.iter().any(|n| n.ends_with("app.log")));
        assert!(names.iter().any(|n| n.ends_with("app_2026-01-01.log")));
        assert!(!names.iter().any(|n| n.ends_with("ignore.txt")));
        assert_eq!(info, "app_version: 0.1.0\n");

        fs::remove_dir_all(&dir).ok();
    }

    fn sample_fields() -> InfoFields {
        InfoFields {
            exported_at_unix: 1_700_000_000,
            app_version: "1.2.3".into(),
            bundle_identifier: "de.ironthread.app".into(),
            platform: "android".into(),
            os_version: "16".into(),
            user_agent: Some("TestAgent/1.0".into()),
            db_path: "/data/iron_thread.db".into(),
            db_size_bytes: Some(4096),
            migrations: vec!["m1".into(), "m2".into()],
            settings: vec![
                ("photoQuality".into(), "original".into()),
                ("theme".into(), "system".into()),
            ],
            log_files: 2,
        }
    }

    #[test]
    fn info_text_lists_all_fields_in_fixed_order() {
        let text = info_text(&sample_fields());
        let lines: Vec<&str> = text.lines().collect();

        assert_eq!(lines[0], "exported_at_unix: 1700000000");
        assert_eq!(lines[1], "app_version: 1.2.3");
        assert_eq!(lines[2], "bundle_identifier: de.ironthread.app");
        assert_eq!(lines[3], "platform: android");
        assert_eq!(lines[4], "os_version: 16");
        assert_eq!(lines[5], "user_agent: TestAgent/1.0");
        assert_eq!(lines[6], "db_path: /data/iron_thread.db");
        assert_eq!(lines[7], "db_size_bytes: 4096");
        assert_eq!(lines[8], "migrations_count: 2");
        assert_eq!(lines[9], "migrations: m1,m2");
        assert_eq!(lines[10], "photoQuality: original");
        assert_eq!(lines[11], "theme: system");
        assert_eq!(lines[12], "log_files: 2");
    }

    #[test]
    fn info_text_degrades_without_settings_migrations_or_user_agent() {
        let fields = InfoFields {
            user_agent: None,
            db_size_bytes: None,
            migrations: Vec::new(),
            settings: vec![("photoQuality".into(), "unknown".into())],
            ..sample_fields()
        };
        let text = info_text(&fields);

        assert!(
            !text.contains("user_agent"),
            "no user agent line when absent"
        );
        assert!(text.contains("db_size_bytes: unknown\n"));
        assert!(text.contains("migrations_count: 0\n"));
        assert!(text.contains("migrations: \n"));
        assert!(text.contains("photoQuality: unknown\n"));
    }

    #[test]
    fn read_settings_whitelists_keys_and_tolerates_missing_or_corrupt_file() {
        let dir = temp_dir("settings");

        // No file: every whitelisted key defaults to `unknown`.
        let missing = read_settings(&dir);
        assert_eq!(missing.len(), SETTINGS_KEYS.len());
        assert!(missing.iter().all(|(_, v)| v == "unknown"));

        // Valid file: known keys are read, absent keys default to `unknown`.
        fs::write(
            dir.join("settings.json"),
            br#"{"app":{"photoQuality":"high","theme":"dark"}}"#,
        )
        .unwrap();
        let present = read_settings(&dir);
        assert!(present.contains(&("photoQuality".into(), "high".into())));
        assert!(present.contains(&("theme".into(), "dark".into())));
        assert!(present.contains(&("locale".into(), "unknown".into())));

        // Corrupt file: tolerated, falls back to `unknown`.
        fs::write(dir.join("settings.json"), b"{ not json").unwrap();
        assert!(read_settings(&dir).iter().all(|(_, v)| v == "unknown"));

        fs::remove_dir_all(&dir).ok();
    }

    #[cfg(desktop)]
    #[test]
    fn write_logs_archive_publishes_a_valid_archive_without_overwriting() {
        let dir = temp_dir("desktop-save");
        fs::write(dir.join("app.log"), b"current\n").unwrap();
        let dest = dir.join("out.tar.xz");

        write_logs_archive(&dir, "app_version: 1.0.0\n", &dest).unwrap();

        // Valid .tar.xz holding info.txt + the log file.
        let file = fs::File::open(&dest).unwrap();
        let reader = xz_native::XzReader::new(std::io::BufReader::new(file));
        let mut archive = tar::Archive::new(reader);
        let names: Vec<String> = archive
            .entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.iter().any(|n| n == "info.txt"));
        assert!(names.iter().any(|n| n.ends_with("app.log")));

        // No leftover temp file in the destination folder.
        let leftovers = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".partial"))
            .count();
        assert_eq!(leftovers, 0, "temp file must be cleaned up");

        // A second save to the same destination must refuse to overwrite.
        let err = write_logs_archive(&dir, "app_version: 1.0.0\n", &dest)
            .unwrap_err();
        assert!(
            err.to_string().contains("already exists"),
            "unexpected error: {err}"
        );

        fs::remove_dir_all(&dir).ok();
    }
}
