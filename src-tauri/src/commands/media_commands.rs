//! Desktop "Save a copy" for managed media (photos and pattern PDFs).
//!
//! The frontend passes the absolute path of a managed original; this command copies
//! it to a user-chosen destination via the native save dialog. Only a real, regular
//! original directly inside the canonical `$APPDATA/{fabric,project,pattern}`
//! directories is accepted — never an arbitrary path, a symlink escaping those
//! directories, a derived preview/thumbnail or a file with a non-media extension.
//! The copy is streamed from an opened handle and published atomically without
//! overwriting an existing destination.

use tauri::{AppHandle, State};

use crate::DbState;

#[cfg(desktop)]
use std::fs::File;
#[cfg(desktop)]
use std::path::{Path, PathBuf};

#[cfg(desktop)]
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
#[cfg(desktop)]
use tauri::Manager;

#[cfg(desktop)]
use crate::entities::{file, prelude::File as FileEntity};
#[cfg(desktop)]
use crate::error::MyError;
#[cfg(desktop)]
use crate::utils::desktop_files::{
    pick_save_path, publish_no_overwrite, remove_file_quiet, reserve_exclusive,
};
#[cfg(desktop)]
use crate::utils::fotos::relativize_path;

/// Managed subdirectories that hold copyable originals (never `pattern-thumbs`).
#[cfg(desktop)]
const MANAGED_SUBDIRS: [&str; 3] = ["fabric", "project", "pattern"];

/// Max length of a sanitized suggested file name.
#[cfg(desktop)]
const MAX_NAME_CHARS: usize = 200;

/// Copy a managed original to a user-chosen destination.
///
/// Returns `None` when the user cancels the desktop save dialog (nothing written);
/// otherwise the path the copy was written to. Desktop only.
#[tauri::command]
pub async fn save_media_copy(
    app: AppHandle,
    state: State<'_, DbState>,
    source: String,
    suggested_name: Option<String>,
) -> Result<Option<String>, MyError> {
    save_media_copy_impl(&app, &state.db, &source, suggested_name.as_deref())
        .await
}

#[cfg(desktop)]
async fn save_media_copy_impl(
    app: &AppHandle,
    db: &sea_orm::DatabaseConnection,
    source: &str,
    suggested_name: Option<&str>,
) -> Result<Option<String>, MyError> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))?;
    let base = app_data_dir
        .canonicalize()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))?;

    let original = canonical_managed_original(&base, Path::new(source))?;
    let source_name = original
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    // Prefer the caller's suggestion; otherwise the registered display name (the TS
    // DTOs expose only paths, no file id). Filesystem confinement above is the
    // security boundary — a missing DB row is not an error.
    let default_name =
        match suggested_name.map(str::trim).filter(|s| !s.is_empty()) {
            Some(name) => sanitize_file_name(name, &source_name),
            None => match lookup_display_name(db, app, &original).await {
                Some(name) => sanitize_file_name(&name, &source_name),
                None => source_name,
            },
        };

    let Some(dest) = pick_save_path(app, default_name).await else {
        return Ok(None);
    };
    copy_original(&original, &dest)?;
    Ok(Some(dest.to_string_lossy().into_owned()))
}

#[cfg(mobile)]
async fn save_media_copy_impl(
    _app: &AppHandle,
    _db: &sea_orm::DatabaseConnection,
    _source: &str,
    _suggested_name: Option<&str>,
) -> Result<Option<String>, MyError> {
    Err(MyError::Validation(
        "save_media_copy is only available on desktop".into(),
    ))
}

/// Validate that `source` is a copyable managed original and return its canonical
/// path. `base` must already be canonical (the app data dir).
///
/// Rejects anything that is not a regular file directly inside
/// `base/{fabric,project,pattern}` (a symlink resolving outside is therefore
/// rejected), a derived preview/thumbnail, a hidden/partial file and any
/// non-media extension.
#[cfg(desktop)]
fn canonical_managed_original(
    base: &Path,
    source: &Path,
) -> Result<PathBuf, MyError> {
    let canonical = source
        .canonicalize()
        .map_err(|_| MyError::Validation("source file not found".into()))?;
    if !canonical.is_file() {
        return Err(MyError::Validation("source is not a regular file".into()));
    }

    let parent = canonical
        .parent()
        .ok_or_else(|| MyError::Validation("source has no parent".into()))?;
    let rel_parent = parent.strip_prefix(base).map_err(|_| {
        MyError::Validation("source is not a managed original".into())
    })?;
    let managed = rel_parent.components().count() == 1
        && rel_parent
            .to_str()
            .is_some_and(|s| MANAGED_SUBDIRS.contains(&s));
    if !managed {
        return Err(MyError::Validation(
            "source is not a managed original".into(),
        ));
    }

    let name = canonical
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if name.starts_with('.') || is_derived_media(&name) {
        return Err(MyError::Validation(
            "source is not a managed original".into(),
        ));
    }
    let ext = canonical
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    if !is_supported_media(ext) {
        return Err(MyError::Validation(format!(
            "unsupported media type: {name}"
        )));
    }
    Ok(canonical)
}

/// Whether `name` is a derived sidecar (preview/thumbnail) rather than an original.
#[cfg(desktop)]
fn is_derived_media(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".preview.jpg") || lower.ends_with(".thumb.png")
}

/// Whether `ext` is a supported image or PDF extension.
///
/// Uses the `image` crate's own extension table plus HEIC/HEIF (iOS gallery photos,
/// which the crate cannot decode but the app still stores) and PDF.
#[cfg(desktop)]
fn is_supported_media(ext: &str) -> bool {
    let ext = ext.to_ascii_lowercase();
    ext == "pdf"
        || ext == "heic"
        || ext == "heif"
        || image::ImageFormat::from_extension(ext.as_str()).is_some()
}

/// Reduce a proposed name to a safe basename: drop any path separators, control
/// characters and leading dots, cap the length and append the source extension when
/// the result has none. Falls back to `source_name` when nothing usable remains.
#[cfg(desktop)]
fn sanitize_file_name(raw: &str, source_name: &str) -> String {
    let segment = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    let cleaned: String = segment.chars().filter(|c| !c.is_control()).collect();
    let cleaned = cleaned.trim().trim_start_matches('.');
    let cleaned: String = cleaned.chars().take(MAX_NAME_CHARS).collect();
    if cleaned.is_empty() {
        return source_name.to_string();
    }
    if Path::new(&cleaned).extension().is_none() {
        let ext = Path::new(source_name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        if ext.is_empty() {
            cleaned
        } else {
            format!("{cleaned}.{ext}")
        }
    } else {
        cleaned
    }
}

/// The registered `display_name` for `original`, if any (best effort).
#[cfg(desktop)]
async fn lookup_display_name(
    db: &sea_orm::DatabaseConnection,
    app: &AppHandle,
    original: &Path,
) -> Option<String> {
    let rel = relativize_path(app, &original.to_string_lossy());
    if Path::new(&rel).is_absolute() {
        return None;
    }
    FileEntity::find()
        .filter(file::Column::Path.eq(rel))
        .one(db)
        .await
        .ok()
        .flatten()
        .and_then(|f| f.display_name)
        .filter(|n| !n.trim().is_empty())
}

/// Stream `source` into a fresh temp file next to `dest`, then publish it without
/// overwriting. Only the temp file this call created is removed on failure.
#[cfg(desktop)]
fn copy_original(source: &Path, dest: &Path) -> Result<(), MyError> {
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
        ".iron-thread-media-{}.partial",
        uuid::Uuid::new_v4()
    ));
    let mut out = reserve_exclusive(&tmp)?;
    let mut input = File::open(source)?;
    if let Err(e) = std::io::copy(&mut input, &mut out) {
        remove_file_quiet(&tmp);
        return Err(e.into());
    }
    if let Err(e) = out.sync_all() {
        remove_file_quiet(&tmp);
        return Err(e.into());
    }
    drop(out);
    publish_no_overwrite(&tmp, dest)
}

#[cfg(all(test, desktop))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    /// A canonical temp app-data dir with the managed subdirectories.
    fn test_base() -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("iron-thread-media-{}", uuid::Uuid::new_v4()));
        for sub in MANAGED_SUBDIRS {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        dir.canonicalize().unwrap()
    }

    /// A plain temp dir for copy tests.
    fn test_dir() -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("iron-thread-copy-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The `.partial` leftovers in `dir` (must be empty after a finished copy).
    fn partials(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".partial"))
            .collect()
    }

    #[test]
    fn accepts_a_managed_original() {
        let base = test_base();
        let original = base.join("fabric").join("abc.jpg");
        fs::write(&original, b"photo").unwrap();

        let canonical = canonical_managed_original(&base, &original).unwrap();

        assert_eq!(canonical, original.canonicalize().unwrap());
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn rejects_preview_and_thumb_sidecars() {
        let base = test_base();
        for name in ["abc.preview.jpg", "abc.thumb.png"] {
            let path = base.join("fabric").join(name);
            fs::write(&path, b"x").unwrap();
            assert!(
                canonical_managed_original(&base, &path).is_err(),
                "{name} must be rejected"
            );
        }
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn rejects_paths_outside_or_nested_below_the_managed_dirs() {
        let base = test_base();
        let outside = base.join("outside.jpg");
        fs::write(&outside, b"x").unwrap();
        assert!(canonical_managed_original(&base, &outside).is_err());

        let nested = base.join("fabric").join("nested").join("x.jpg");
        fs::create_dir_all(nested.parent().unwrap()).unwrap();
        fs::write(&nested, b"x").unwrap();
        assert!(canonical_managed_original(&base, &nested).is_err());

        fs::remove_dir_all(&base).ok();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_a_symlink_escaping_the_managed_dir() {
        let base = test_base();
        let outside = base.join("outside.jpg");
        fs::write(&outside, b"secret").unwrap();
        let link = base.join("fabric").join("link.jpg");
        std::os::unix::fs::symlink(&outside, &link).unwrap();

        assert!(canonical_managed_original(&base, &link).is_err());
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn rejects_unsupported_extensions() {
        let base = test_base();
        let notes = base.join("fabric").join("notes.txt");
        fs::write(&notes, b"x").unwrap();

        assert!(canonical_managed_original(&base, &notes).is_err());
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn sanitize_file_name_strips_paths_and_keeps_media_extension() {
        assert_eq!(
            sanitize_file_name("Schnittmuster.pdf", "abc.pdf"),
            "Schnittmuster.pdf"
        );
        assert_eq!(
            sanitize_file_name("Mein Schnittmuster", "abc.pdf"),
            "Mein Schnittmuster.pdf"
        );
        assert_eq!(
            sanitize_file_name("../../etc/passwd", "abc.jpg"),
            "passwd.jpg"
        );
        assert_eq!(sanitize_file_name("a/b.pdf", "abc.pdf"), "b.pdf");
        // Windows-style separators never survive as a path.
        assert_eq!(
            sanitize_file_name(r"C:\Users\x\photo.jpg", "abc.jpg"),
            "photo.jpg"
        );
        assert_eq!(sanitize_file_name("   ", "abc.jpg"), "abc.jpg");
        assert_eq!(sanitize_file_name(".hidden", "abc.jpg"), "hidden.jpg");
    }

    #[test]
    fn is_supported_media_accepts_images_and_pdf() {
        for ext in ["jpg", "JPEG", "png", "webp", "heic", "pdf"] {
            assert!(is_supported_media(ext), "{ext} should be supported");
        }
        for ext in ["txt", "db", "partial", ""] {
            assert!(!is_supported_media(ext), "{ext} should be rejected");
        }
    }

    #[test]
    fn copy_original_copies_bytes_without_leaving_a_temp() {
        let dir = test_dir();
        let source = dir.join("source.jpg");
        fs::write(&source, b"photo-bytes").unwrap();
        let dest = dir.join("copy.jpg");

        copy_original(&source, &dest).unwrap();

        assert_eq!(fs::read(&dest).unwrap(), b"photo-bytes");
        assert_eq!(fs::read(&source).unwrap(), b"photo-bytes");
        assert!(partials(&dir).is_empty(), "no temp file may remain");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn copy_original_preserves_an_existing_destination() {
        let dir = test_dir();
        let source = dir.join("source.jpg");
        fs::write(&source, b"new").unwrap();
        let dest = dir.join("copy.jpg");
        fs::write(&dest, b"existing").unwrap();

        let err = copy_original(&source, &dest).unwrap_err();

        assert!(
            err.to_string().contains("already exists"),
            "unexpected error: {err}"
        );
        assert_eq!(
            fs::read(&dest).unwrap(),
            b"existing",
            "destination must stay untouched"
        );
        assert!(partials(&dir).is_empty(), "no temp file may remain");
        fs::remove_dir_all(&dir).ok();
    }
}
