//! Export the app's log files as a `.tar.xz` archive, so a bug report can be sent
//! from a device where the log directory is not otherwise reachable.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager};

use crate::error::MyError;

/// Bundle every `*.log` file directly under `log_dir` into a `.tar.xz` at `out`.
/// Returns the number of files added.
fn bundle_logs(log_dir: &Path, out: &Path) -> Result<usize, MyError> {
    let file = fs::File::create(out)?;
    let xz = xz_native::XzWriter::new(file, 6)
        .map_err(|e| MyError::Validation(format!("xz init failed: {e}")))?;
    let mut tar = tar::Builder::new(xz);

    let mut count = 0usize;
    for entry in fs::read_dir(log_dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let is_log = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("log"))
            .unwrap_or(false);
        if !is_log || !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "app.log".into());
        tar.append_path_with_name(&path, name)?;
        count += 1;
    }

    tar.finish()?;
    tar.into_inner()?
        .finish()
        .map_err(|e| MyError::Validation(format!("xz finish failed: {e}")))?;
    Ok(count)
}

/// Bundle all log files into a `.tar.xz` in the cache directory and return its path.
///
/// Android's WebView cannot reach the log directory and `tauri-plugin-log` has no path
/// API, so the archive is built here; the frontend then hands it to the system share
/// sheet. `.tar.xz` is produced with pure-Rust crates, so it needs no C toolchain on
/// Android.
#[tauri::command]
pub async fn export_debug_logs(app: AppHandle) -> Result<String, MyError> {
    let log_dir = app
        .path()
        .app_log_dir()
        .map_err(|e| MyError::Validation(format!("no log dir: {e}")))?;
    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| MyError::Validation(format!("no cache dir: {e}")))?;
    fs::create_dir_all(&cache_dir)?;

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let out = cache_dir.join(format!("iron-thread-logs-{ts}.tar.xz"));

    let count = bundle_logs(&log_dir, &out)?;
    log::info!(
        "export_debug_logs: bundled {count} log file(s) into {}",
        out.display()
    );
    Ok(out.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_logs_writes_a_readable_tar_xz_with_only_log_files() {
        let dir = std::env::temp_dir()
            .join(format!("iron-thread-logs-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("app.log"), b"current\n").unwrap();
        fs::write(dir.join("app_2026-01-01.log"), b"rotated\n").unwrap();
        fs::write(dir.join("ignore.txt"), b"not a log\n").unwrap();
        let out = dir.join("out.tar.xz");

        let count = bundle_logs(&dir, &out).expect("bundle should succeed");
        assert_eq!(count, 2, "only *.log files are bundled");
        assert!(out.exists());

        // The archive must be a valid .tar.xz holding exactly the log files.
        let file = fs::File::open(&out).unwrap();
        let reader = xz_native::XzReader::new(std::io::BufReader::new(file));
        let mut archive = tar::Archive::new(reader);
        let names: Vec<String> = archive
            .entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 2);
        assert!(names.iter().any(|n| n.ends_with("app.log")));
        assert!(names.iter().any(|n| n.ends_with("app_2026-01-01.log")));
        assert!(!names.iter().any(|n| n.ends_with("ignore.txt")));

        fs::remove_dir_all(&dir).ok();
    }
}
