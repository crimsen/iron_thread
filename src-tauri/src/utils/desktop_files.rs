//! Shared file-publication helpers for desktop save flows.
//!
//! Extracted from the backup export so a second desktop "Save a copy" flow reuses
//! the same approval-reviewed pieces: the native save dialog, an exclusive
//! owner-only temp reservation and an atomic no-overwrite publication. The cleanup
//! helper is platform-independent (the mobile export uses it too).

use std::fs;
use std::path::Path;

#[cfg(desktop)]
use std::fs::File;
#[cfg(desktop)]
use std::path::PathBuf;

use crate::error::MyError;

#[cfg(desktop)]
use tauri::AppHandle;
#[cfg(desktop)]
use tauri_plugin_dialog::DialogExt;

/// Remove a file ignoring "not found" — never touches a directory, so a colliding
/// directory is never deleted.
pub fn remove_file_quiet(path: &Path) {
    fs::remove_file(path).ok();
}

/// Show the native "Save as" dialog and return the chosen path (`None` on cancel).
#[cfg(desktop)]
pub async fn pick_save_path(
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
pub fn reserve_exclusive(path: &Path) -> Result<File, MyError> {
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
pub fn publish_no_overwrite(tmp: &Path, dest: &Path) -> Result<(), MyError> {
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

#[cfg(all(test, desktop))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn publish_test_dir() -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("iron-thread-publish-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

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
