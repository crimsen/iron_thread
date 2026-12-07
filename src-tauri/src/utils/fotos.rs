//! Utility for creating and managing file storage.
//!
//! Files are written directly by the frontend (`@tauri-apps/plugin-fs`) to avoid
//! base64 memory overhead on mobile. This module registers them in the unified
//! `file` table, generates downscaled image previews (Rust, native memory) and
//! cleans up files that are no longer referenced.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::ImageDecoder;
use sea_orm::{
    ActiveModelBehavior, ActiveModelTrait, ActiveValue::Set, ColumnTrait, DbConn, EntityTrait,
    QueryFilter,
};
use tauri::{AppHandle, Manager};

use crate::entities::{file, prelude::File};
use crate::error::MyError;

/// Max. edge length of the generated preview in pixels.
pub const PREVIEW_MAX_DIMENSION: u32 = 1600;
/// JPEG quality of the generated preview.
pub const PREVIEW_JPEG_QUALITY: u8 = 85;

/// Subdirectories under the app data dir that hold managed files.
const MANAGED_SUBDIRS: [&str; 4] = ["fabric", "project", "pattern", "pattern-thumbs"];

/// Absolute path of the app data dir (best effort).
fn base_dir(app: &AppHandle) -> Option<PathBuf> {
    match app.path().app_data_dir() {
        Ok(dir) => Some(dir),
        Err(e) => {
            log::warn!("fotos: cannot resolve app data dir: {}", e);
            None
        }
    }
}

/// Convert a stored path (relative to the app data dir) into an absolute path.
/// Absolute paths are returned unchanged.
pub fn resolve_path(app: &AppHandle, stored: &str) -> String {
    if Path::new(stored).is_absolute() {
        return stored.to_string();
    }
    match base_dir(app) {
        Some(base) => base.join(stored).to_string_lossy().into_owned(),
        None => stored.to_string(),
    }
}

/// Convert an absolute path into one relative to the app data dir (best effort).
/// Relative paths are returned unchanged. This keeps DB paths independent of the
/// volatile mobile app-container prefix.
pub fn relativize_path(app: &AppHandle, path: &str) -> String {
    if !Path::new(path).is_absolute() {
        return path.to_string();
    }
    if let Some(base) = base_dir(app) {
        let base_str = base.to_string_lossy();
        if let Some(rest) = path.strip_prefix(base_str.as_ref()) {
            return rest.trim_start_matches(['/', '\\']).to_string();
        }
    }
    // Fallback: keep everything from a known managed subdir onward.
    for sub in MANAGED_SUBDIRS {
        let needle = format!("/{sub}/");
        if let Some(idx) = path.rfind(&needle) {
            return path[idx + 1..].to_string();
        }
    }
    path.to_string()
}

/// Convert all `file` rows from absolute to relative paths (one-time migration).
///
/// Runs at startup (where the app data dir is known) before {@link cleanup_orphaned_files},
/// so the cleanup compares base-independent paths and never mass-deletes on a
/// changed container path.
pub async fn normalize_file_paths(app: &AppHandle, db: &DbConn) -> Result<usize, MyError> {
    let files: Vec<file::Model> = File::find().all(db).await?;
    let mut changed = 0usize;
    for f in files {
        let rel = relativize_path(app, &f.path);
        let mut rel_preview = f
            .preview_path
            .as_deref()
            .map(|p| relativize_path(app, p));
        // Backfill a missing pattern PDF thumbnail (kept by the cleanup).
        if f.pattern_id.is_some() {
            if let (None, Some(stem)) = (rel_preview.as_deref(), rel.strip_suffix(".pdf")) {
                let thumb_rel = format!("{stem}.thumb.png");
                if let Some(base) = base_dir(app) {
                    if base.join(&thumb_rel).exists() {
                        rel_preview = Some(thumb_rel);
                    }
                }
            }
        }
        if rel != f.path || rel_preview.as_deref() != f.preview_path.as_deref() {
            let mut active: file::ActiveModel = f.into();
            active.path = Set(rel);
            active.preview_path = Set(rel_preview);
            active.update(db).await?;
            changed += 1;
        }
    }
    if changed > 0 {
        log::info!("normalize_file_paths: converted {} path(s) to relative", changed);
    }
    Ok(changed)
}

/// Generates a downscaled JPEG preview next to the original image.
///
/// The **original** file is left untouched (kept for download/sharing); this only
/// creates a smaller derivative used for fast display. Returns `None` when the
/// image cannot be decoded (e.g. an unsupported format) — callers then fall back
/// to displaying the original.
pub fn create_image_preview(original_path: &str) -> Option<String> {
    let path = Path::new(original_path);
    let dir = path.parent()?;
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let preview_path = dir.join(format!("{stem}.preview.jpg"));

    // Read the EXIF orientation and bake it into the pixels, so the preview is
    // upright even for rotated source images (camera photos on iOS/Android).
    let reader = match image::ImageReader::open(path).and_then(|r| r.with_guessed_format()) {
        Ok(reader) => reader,
        Err(e) => {
            log::warn!("create_image_preview: cannot open {}: {}", original_path, e);
            return None;
        }
    };
    let mut decoder = match reader.into_decoder() {
        Ok(decoder) => decoder,
        Err(e) => {
            log::warn!("create_image_preview: cannot decode {}: {}", original_path, e);
            return None;
        }
    };
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = match image::DynamicImage::from_decoder(decoder) {
        Ok(img) => img,
        Err(e) => {
            log::warn!(
                "create_image_preview: cannot decode {}: {}",
                original_path,
                e
            );
            return None;
        }
    };
    img.apply_orientation(orientation);

    let resized = if img.width().max(img.height()) > PREVIEW_MAX_DIMENSION {
        img.resize(
            PREVIEW_MAX_DIMENSION,
            PREVIEW_MAX_DIMENSION,
            FilterType::Lanczos3,
        )
    } else {
        img
    };

    let rgb = resized.to_rgb8();
    let out = match fs::File::create(&preview_path) {
        Ok(f) => f,
        Err(e) => {
            log::error!(
                "create_image_preview: cannot create {}: {}",
                preview_path.display(),
                e
            );
            return None;
        }
    };
    let mut encoder = JpegEncoder::new_with_quality(out, PREVIEW_JPEG_QUALITY);
    if let Err(e) = encoder.encode_image(&rgb) {
        log::error!(
            "create_image_preview: cannot encode {}: {}",
            preview_path.display(),
            e
        );
        return None;
    }

    log::debug!(
        "create_image_preview: {} -> {}",
        original_path,
        preview_path.display()
    );
    Some(preview_path.to_string_lossy().into_owned())
}

/// Removes a file from disk, ignoring "not found"; other errors are logged.
pub fn remove_file_from_disk(path: &str) {
    match fs::remove_file(path) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::error!("remove_file_from_disk: {}: {}", path, e),
    }
}

/// Creates a `file` table record for an already-saved file (original + preview).
/// The paths are stored **relative** to the app data dir.
pub async fn create_file_record(
    path: &str,
    preview_path: Option<&str>,
    db: &DbConn,
    app: &AppHandle,
) -> Result<file::Model, MyError> {
    let mut model = file::ActiveModel::new();
    model.path = Set(relativize_path(app, path));
    model.preview_path = Set(preview_path.map(|p| relativize_path(app, p)));
    Ok(model.insert(db).await?)
}

/// Deletes all pattern files (originals + previews) from disk.
///
/// DB records are cascade-deleted with the pattern; the physical files must be
/// removed manually to avoid orphans.
pub async fn delete_files_for_pattern(
    pattern_id: i32,
    db: &DbConn,
    app: &AppHandle,
) -> Result<usize, MyError> {
    let files: Vec<file::Model> = File::find()
        .filter(file::Column::PatternId.eq(Some(pattern_id)))
        .all(db)
        .await?;

    let mut deleted_count = 0usize;
    for file_record in &files {
        remove_file_from_disk(&resolve_path(app, &file_record.path));
        if let Some(preview) = &file_record.preview_path {
            remove_file_from_disk(&resolve_path(app, preview));
        }
        deleted_count += 1;
    }

    log::debug!(
        "delete_files_for_pattern: removed {} file(s) for pattern {}",
        deleted_count,
        pattern_id
    );
    Ok(deleted_count)
}

/// Removes managed files under the app data dir that are not referenced by the
/// `file` table (originals or previews). Returns the number of files deleted.
///
/// Paths are compared **relative to the app data dir**, so a changed mobile
/// app-container path can never make every file look orphaned (no mass deletion).
pub async fn cleanup_orphaned_files(app_handle: &AppHandle, db: &DbConn) -> Result<usize, MyError> {
    let app_dir = match app_handle.path().app_data_dir() {
        Ok(dir) => dir,
        Err(e) => {
            // Without a base path we cannot safely tell orphans apart — do nothing.
            log::warn!("cleanup_orphaned_files: no app data dir, skipping ({})", e);
            return Ok(0);
        }
    };

    let files: Vec<file::Model> = File::find().all(db).await?;
    // Keep set of base-independent (relative) paths.
    let mut keep: HashSet<String> = HashSet::new();
    for f in &files {
        keep.insert(relativize_path(app_handle, &f.path));
        if let Some(preview) = &f.preview_path {
            keep.insert(relativize_path(app_handle, preview));
        }
    }

    let mut removed = 0usize;
    for sub in MANAGED_SUBDIRS {
        let dir = app_dir.join(sub);
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let relative = format!("{sub}/{name}");
            if !keep.contains(&relative) {
                remove_file_from_disk(&path.to_string_lossy());
                removed += 1;
            }
        }
    }

    log::info!("cleanup_orphaned_files: removed {} orphaned file(s)", removed);
    Ok(removed)
}
