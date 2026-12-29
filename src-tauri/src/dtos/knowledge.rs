use std::collections::{HashMap, HashSet};
use std::fs::{self, File as DiskFile, OpenOptions};
use std::io::{self, BufRead, BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use image::{ImageDecoder, ImageFormat, ImageReader};
use sea_orm::ActiveValue::Set;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait,
    DatabaseTransaction, DbConn, EntityTrait, QueryFilter, QueryOrder,
    TransactionTrait,
};
use serde::{Deserialize, Serialize};

use crate::dtos::pdf_import::{
    validate_pdf, MAX_PDF_BYTES, PDF_HEADER_SEARCH_BYTES,
    PDF_TRAILER_SEARCH_BYTES,
};
use crate::entities::{
    file, knowledge,
    prelude::{File, Knowledge},
};
use crate::error::MyError;
use crate::sync::{
    content_hash, file_content_hash, insert_optional_fields, mark_deleted,
    record_change,
};
use crate::utils::{fotos::encode_preview, new_uuid};

const DIR: &str = "knowledge";
const MAX_IMAGE_DECODED_BYTES: u64 = 96 * 1024 * 1024;
const MAX_DISPLAY_NAME_CHARS: usize = 200;

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeDTO {
    pub id: String,
    pub name: String,
    pub notes: Option<String>,
    pub folder_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_metadata: Option<KnowledgeMetadata>,
    #[serde(default)]
    pub files: Vec<KnowledgeFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub new_files: Vec<NewKnowledgeFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted_file_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub renamed_files: Vec<RenamedKnowledgeFile>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeMetadata {
    pub name: String,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeFile {
    pub id: String,
    pub path: String,
    pub preview_path: Option<String>,
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewKnowledgeFile {
    pub path: String,
    pub preview_path: Option<String>,
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenamedKnowledgeFile {
    pub id: String,
    pub display_name: String,
}

fn invalid(message: impl Into<String>) -> MyError {
    MyError::Validation(message.into())
}

pub(crate) fn normalized_name(name: &str) -> Option<&str> {
    let name = name.trim();
    (!name.is_empty()).then_some(name)
}

pub(crate) fn normalized_notes(notes: Option<&str>) -> Option<&str> {
    notes.filter(|notes| !notes.trim().is_empty())
}

/// Validate the same migrated snapshot and copied media on export and restore.
pub(crate) async fn validate_snapshot(
    db: &DbConn,
    files: &[file::Model],
    media_root: &Path,
) -> Result<(), MyError> {
    use crate::entities::{folder, prelude::Folder};

    let folders = Folder::find()
        .filter(folder::Column::Scope.eq(DIR))
        .all(db)
        .await?;
    let by_id: HashMap<_, _> = folders
        .iter()
        .map(|folder| (folder.id.as_str(), folder))
        .collect();
    let mut verified = HashSet::new();
    for folder in &folders {
        super::folder::validate_folder(DIR, &folder.name)?;
        let mut branch = HashSet::new();
        let mut next = Some(folder.id.as_str());
        while let Some(id) = next {
            if verified.contains(id) {
                break;
            }
            if !branch.insert(id) {
                return Err(invalid("knowledge folder cycle in backup"));
            }
            let current = by_id.get(id).ok_or_else(|| {
                invalid("invalid knowledge folder parent in backup")
            })?;
            next = current.parent_id.as_deref();
        }
        verified.extend(branch);
    }

    let entries = Knowledge::find().all(db).await?;
    let mut entry_ids = HashSet::new();
    for entry in &entries {
        if normalized_name(&entry.name).is_none() {
            return Err(invalid("knowledge name is empty"));
        }
        if entry
            .folder_id
            .as_deref()
            .is_some_and(|id| !by_id.contains_key(id))
        {
            return Err(invalid("invalid knowledge folder in backup"));
        }
        entry_ids.insert(entry.id.as_str());
    }

    tokio::task::block_in_place(|| {
        let mut media = HashSet::new();
        for file in files {
            let preview = file.preview_path.as_deref();
            if let Some(owner) = file.knowledge_id.as_deref() {
                if !entry_ids.contains(owner)
                    || file.is_main
                    || file.fabric_id.is_some()
                    || file.project_id.is_some()
                    || file.pattern_id.is_some()
                    || file.person_id.is_some()
                    || !valid_attachment_paths(&file.path, preview)
                {
                    return Err(invalid(
                        "invalid knowledge attachment in backup",
                    ));
                }
                let root = media_root.canonicalize()?;
                for path in std::iter::once(file.path.as_str()).chain(preview) {
                    if !media.insert(path) {
                        return Err(invalid(
                            "knowledge media has multiple owners in backup",
                        ));
                    }
                    validate_restored_media(&root, path)?;
                }
            } else if is_knowledge_media(&file.path)
                || preview.is_some_and(is_knowledge_media)
            {
                return Err(invalid(
                    "knowledge media has no knowledge owner in backup",
                ));
            }
        }
        Ok(())
    })
}

fn merge_metadata_field<T: Copy + PartialEq>(
    baseline: T,
    current: T,
    requested: T,
) -> Result<T, MyError> {
    if requested == baseline {
        Ok(current)
    } else if current == baseline || requested == current {
        Ok(requested)
    } else {
        Err(invalid("knowledge_metadata_conflict"))
    }
}

pub(crate) fn knowledge_fields(model: &knowledge::Model) -> serde_json::Value {
    let mut fields =
        serde_json::json!({"name": model.name, "notes": model.notes});
    insert_optional_fields(
        &mut fields,
        [("folderId", model.folder_id.as_deref())],
    );
    fields
}

pub(crate) async fn record_entry_change<C: ConnectionTrait>(
    db: &C,
    model: &knowledge::Model,
) -> Result<(), MyError> {
    record_change(db, DIR, &model.id, &content_hash(&knowledge_fields(model)))
        .await?;
    Ok(())
}

pub(crate) async fn find_entry<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<knowledge::Model, MyError> {
    Knowledge::find_by_id(id.to_owned())
        .one(db)
        .await?
        .ok_or_else(|| invalid("knowledge entry not found"))
}

fn entry_dto(
    base: &Path,
    entry: knowledge::Model,
    mut files: Vec<file::Model>,
) -> KnowledgeDTO {
    files.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    KnowledgeDTO {
        id: entry.id,
        name: entry.name,
        notes: entry.notes,
        folder_id: entry.folder_id,
        files: files
            .into_iter()
            .map(|f| KnowledgeFile {
                id: f.id,
                path: base.join(f.path).to_string_lossy().into_owned(),
                preview_path: f
                    .preview_path
                    .map(|p| base.join(p).to_string_lossy().into_owned()),
                display_name: f.display_name,
            })
            .collect(),
        ..Default::default()
    }
}

pub async fn get_knowledge(
    db: &DbConn,
    base: &Path,
) -> Result<Vec<KnowledgeDTO>, MyError> {
    Ok(Knowledge::find()
        .order_by_asc(knowledge::Column::Name)
        .find_with_related(File)
        .all(db)
        .await?
        .into_iter()
        .map(|(entry, files)| entry_dto(base, entry, files))
        .collect())
}

async fn files_for<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Vec<file::Model>, MyError> {
    Ok(File::find()
        .filter(file::Column::KnowledgeId.eq(id))
        .all(db)
        .await?)
}

async fn delete_file<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<(), MyError> {
    mark_deleted(db, "file", id).await?;
    File::delete_by_id(id.to_owned()).exec(db).await?;
    // Let startup orphan cleanup remove the bytes. A backup may still be reading
    // a snapshot that references this path, and a rollback must retain originals.
    Ok(())
}

pub async fn delete_knowledge(
    db: &DbConn,
    id: String,
) -> Result<String, MyError> {
    let txn = db.begin().await?;
    find_entry(&txn, &id).await?;
    for file in files_for(&txn, &id).await? {
        delete_file(&txn, &file.id).await?;
    }
    mark_deleted(&txn, DIR, &id).await?;
    Knowledge::delete_by_id(id.clone()).exec(&txn).await?;
    txn.commit().await?;
    Ok(id)
}

pub async fn save_knowledge(
    db: &DbConn,
    base: &Path,
    input: KnowledgeDTO,
) -> Result<KnowledgeDTO, MyError> {
    let name = normalized_name(&input.name)
        .ok_or_else(|| invalid("knowledge name is empty"))?;
    let notes = normalized_notes(input.notes.as_deref());
    let txn = db.begin().await?;
    let entry = if input.id.is_empty() {
        let folder_id = input
            .folder_id
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        if let Some(id) = &folder_id {
            if !super::folder::folder_scope_matches(&txn, id, DIR).await? {
                return Err(invalid("knowledge folder scope mismatch"));
            }
        }
        let entry = knowledge::ActiveModel {
            id: Set(new_uuid()),
            name: Set(name.to_owned()),
            notes: Set(notes.map(str::to_owned)),
            folder_id: Set(folder_id),
        }
        .insert(&txn)
        .await?;
        record_entry_change(&txn, &entry).await?;
        entry
    } else {
        // Metadata intent is compared before any attachment or version change.
        // Existing forms preserve folder moves; move_entry alone edits that field.
        let baseline = input
            .base_metadata
            .as_ref()
            .ok_or_else(|| invalid("knowledge_metadata_base_required"))?;
        let base_name = normalized_name(&baseline.name)
            .ok_or_else(|| invalid("knowledge_metadata_base_required"))?;
        let original = find_entry(&txn, &input.id).await?;
        let current_name = normalized_name(&original.name)
            .ok_or_else(|| invalid("knowledge name is empty"))?;
        let current_notes = normalized_notes(original.notes.as_deref());
        let name = merge_metadata_field(base_name, current_name, name)?;
        let notes = merge_metadata_field(
            normalized_notes(baseline.notes.as_deref()),
            current_notes,
            notes,
        )?;
        let changed_name = (current_name != name).then(|| name.to_owned());
        let changed_notes =
            (current_notes != notes).then(|| notes.map(str::to_owned));
        if changed_name.is_none() && changed_notes.is_none() {
            original
        } else {
            let mut active: knowledge::ActiveModel = original.into();
            if let Some(name) = changed_name {
                active.name = Set(name);
            }
            if let Some(notes) = changed_notes {
                active.notes = Set(notes);
            }
            let entry = active.update(&txn).await?;
            record_entry_change(&txn, &entry).await?;
            entry
        }
    };

    // `files` is a read projection, not a keep list. A stale form must not remove
    // unseen files synced while the form was open.
    let mut existing: HashMap<_, _> = files_for(&txn, &entry.id)
        .await?
        .into_iter()
        .map(|f| (f.id.clone(), f))
        .collect();
    for id in input.deleted_file_ids {
        if existing.remove(&id).is_none() {
            return Err(invalid(
                "file is not attached to this knowledge entry",
            ));
        }
        delete_file(&txn, &id).await?;
    }
    for rename in input.renamed_files {
        let old = existing.get_mut(&rename.id).ok_or_else(|| {
            invalid("file is not attached to this knowledge entry")
        })?;
        let display_name = clean_display_name(Some(rename.display_name));
        if old.display_name != display_name {
            let mut active: file::ActiveModel = old.clone().into();
            active.display_name = Set(display_name);
            *old = active.update(&txn).await?;
            record_change(&txn, "file", &old.id, &file_content_hash(old))
                .await?;
        }
    }
    commit_attachments(
        txn,
        base,
        entry,
        existing.into_values().collect(),
        input.new_files,
    )
    .await
}

/// OS handoff only adds attachments; a cached client must not write stale metadata.
pub async fn attach_knowledge_files(
    db: &DbConn,
    base: &Path,
    id: &str,
    new_files: Vec<NewKnowledgeFile>,
) -> Result<KnowledgeDTO, MyError> {
    let txn = db.begin().await?;
    let entry = find_entry(&txn, id).await?;
    let files = files_for(&txn, id).await?;
    commit_attachments(txn, base, entry, files, new_files).await
}

async fn commit_attachments(
    txn: DatabaseTransaction,
    base: &Path,
    entry: knowledge::Model,
    mut files: Vec<file::Model>,
    new_files: Vec<NewKnowledgeFile>,
) -> Result<KnowledgeDTO, MyError> {
    let mut generated = Vec::new();
    for attachment in new_files {
        let (file, artifacts) =
            add_file(&txn, base, &entry.id, attachment).await?;
        files.push(file);
        generated.push(artifacts);
    }
    // A canceled/failed commit may already have reached SQLite. Leave any
    // ambiguous artifacts for startup cleanup rather than risk a broken row.
    for artifacts in &mut generated {
        artifacts.0.clear();
    }
    txn.commit().await?;
    Ok(entry_dto(base, entry, files))
}

fn clean_display_name(raw: Option<String>) -> Option<String> {
    raw.map(|s| {
        s.trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_DISPLAY_NAME_CHARS)
            .collect::<String>()
    })
    .filter(|s| !s.is_empty())
}

/// Flat, UUID-named paths with known extensions match the frontend staging flow.
/// The same shape is checked on incoming file changes before their media is fetched.
fn attachment_parts<'a>(
    relative: &'a str,
    dir: &str,
) -> Option<(&'a str, &'a str)> {
    let name = relative.strip_prefix(dir)?.strip_prefix('/')?;
    let (stem, ext) = name.split_once('.')?;
    let uuid = uuid::Uuid::parse_str(stem).ok()?;
    (stem == uuid.hyphenated().to_string()
        && matches!(ext, "pdf" | "png" | "jpg" | "jpeg"))
    .then_some((stem, ext))
}

pub(crate) fn valid_attachment_paths(
    path: &str,
    preview: Option<&str>,
) -> bool {
    let Some((stem, ext)) = attachment_parts(path, DIR) else {
        return false;
    };
    preview.is_none_or(|p| {
        let suffix = if ext == "pdf" {
            "thumb.png"
        } else {
            "preview.jpg"
        };
        p == format!("{DIR}/{stem}.{suffix}")
    })
}

pub(crate) fn is_knowledge_media(path: &str) -> bool {
    Path::new(path).starts_with(DIR)
}

fn media_extension(path: &str) -> Result<&str, MyError> {
    if let Some((_, ext)) = attachment_parts(path, DIR) {
        return Ok(ext);
    }
    for (suffix, ext) in [(".thumb.png", "png"), (".preview.jpg", "jpg")] {
        if let Some(stem) = path.strip_suffix(suffix) {
            if attachment_parts(&format!("{stem}.{ext}"), DIR).is_some() {
                return Ok(ext);
            }
        }
    }
    Err(invalid("invalid knowledge media path"))
}

fn validate_media(
    reader: impl BufRead + Seek,
    len: u64,
    ext: &str,
) -> Result<(), MyError> {
    if len == 0 || len > MAX_PDF_BYTES {
        return Err(invalid("invalid knowledge attachment size"));
    }
    if ext == "pdf" {
        validate_pdf_stream(reader, len)
    } else {
        decode_image(reader, ext, false).map(|_| ())
    }
}

pub(crate) fn validate_media_bytes(
    path: &str,
    bytes: &[u8],
) -> Result<(), MyError> {
    validate_media(
        Cursor::new(bytes),
        bytes.len() as u64,
        media_extension(path)?,
    )
}

pub(crate) fn validate_restored_media(
    base: &Path,
    path: &str,
) -> Result<(), MyError> {
    let file = open_staged(base, path)?;
    let len = file.metadata()?.len();
    validate_media(BufReader::new(file), len, media_extension(path)?)
}

fn staged_relative(base: &Path, path: &str) -> Result<String, MyError> {
    let path = Path::new(path);
    let relative = path
        .strip_prefix(base)
        .or_else(|_| {
            path.strip_prefix(
                base.canonicalize().unwrap_or_else(|_| base.to_owned()),
            )
        })
        .map_err(|_| invalid("knowledge attachment is outside app data"))?;
    let relative = relative
        .to_str()
        .ok_or_else(|| invalid("invalid attachment path"))?;
    #[cfg(windows)]
    return Ok(relative.replace('\\', "/"));
    #[cfg(not(windows))]
    Ok(relative.to_owned())
}

async fn is_registered<C: ConnectionTrait>(
    db: &C,
    path: &str,
) -> Result<bool, MyError> {
    Ok(File::find()
        .filter(
            Condition::any()
                .add(file::Column::Path.eq(path))
                .add(file::Column::PreviewPath.eq(path)),
        )
        .one(db)
        .await?
        .is_some())
}

async fn add_file<C: ConnectionTrait>(
    db: &C,
    base: &Path,
    knowledge_id: &str,
    input: NewKnowledgeFile,
) -> Result<(file::Model, CreatedMedia), MyError> {
    let relative = staged_relative(base, &input.path)?;
    let preview = input
        .preview_path
        .as_deref()
        .map(|p| staged_relative(base, p))
        .transpose()?;
    let staged_pattern = attachment_parts(&relative, "pattern")
        .is_some_and(|(_, ext)| ext == "pdf");
    let source_dir = if staged_pattern { "pattern" } else { DIR };
    let (stem, ext) =
        attachment_parts(&relative, source_dir).ok_or_else(|| {
            invalid("invalid knowledge attachment path or extension")
        })?;
    if preview.as_ref().is_some_and(|p| {
        ext != "pdf" || *p != format!("{source_dir}/{stem}.thumb.png")
    }) {
        return Err(invalid("invalid knowledge thumbnail path"));
    }
    if is_registered(db, &relative).await? {
        return Err(invalid("knowledge attachment path is already registered"));
    }
    // The local image preview is generated here rather than accepted from IPC.
    let derivative = if ext == "pdf" {
        preview.clone()
    } else {
        Some(format!("{DIR}/{stem}.preview.jpg"))
    };
    if let Some(path) = derivative {
        if is_registered(db, &path).await? {
            return Err(invalid(
                "knowledge thumbnail path is already registered",
            ));
        }
    }
    let base = base.to_owned();
    let ext = ext.to_owned();
    let (path, preview_path, artifacts) =
        tokio::task::spawn_blocking(move || {
            prepare_media(&base, relative, preview, &ext, staged_pattern)
        })
        .await
        .map_err(|e| invalid(format!("knowledge media task failed: {e}")))??;
    let model = file::ActiveModel {
        id: Set(new_uuid()),
        path: Set(path),
        preview_path: Set(preview_path),
        display_name: Set(clean_display_name(input.display_name)),
        knowledge_id: Set(Some(knowledge_id.to_owned())),
        is_main: Set(false),
        ..Default::default()
    }
    .insert(db)
    .await?;
    record_change(db, "file", &model.id, &file_content_hash(&model)).await?;
    Ok((model, artifacts))
}

/// Roll back derivative files or imported copies, never the frontend's originals.
#[derive(Default)]
struct CreatedMedia(Vec<PathBuf>);

impl CreatedMedia {
    fn create(&mut self, path: PathBuf) -> io::Result<DiskFile> {
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        self.0.push(path);
        Ok(file)
    }
}

impl Drop for CreatedMedia {
    fn drop(&mut self) {
        for path in &self.0 {
            fs::remove_file(path).ok();
        }
    }
}

fn open_staged(base: &Path, relative: &str) -> Result<DiskFile, MyError> {
    let path = base.join(relative);
    if !fs::symlink_metadata(&path)?.is_file() || path.canonicalize()? != path {
        return Err(invalid(
            "knowledge attachment must be a managed regular file",
        ));
    }
    let file = DiskFile::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_PDF_BYTES {
        return Err(invalid("invalid knowledge attachment size"));
    }
    Ok(file)
}

fn validate_pdf_file(file: &mut DiskFile) -> Result<(), MyError> {
    let len = file.metadata()?.len();
    validate_pdf_stream(&mut *file, len)?;
    file.rewind()?;
    Ok(())
}

fn validate_pdf_stream(
    mut file: impl Read + Seek,
    len: u64,
) -> Result<(), MyError> {
    let mut head = Vec::new();
    (&mut file)
        .take(PDF_HEADER_SEARCH_BYTES as u64)
        .read_to_end(&mut head)?;
    file.seek(SeekFrom::Start(
        len.saturating_sub(PDF_TRAILER_SEARCH_BYTES as u64),
    ))?;
    let mut tail = Vec::new();
    file.take(PDF_TRAILER_SEARCH_BYTES as u64)
        .read_to_end(&mut tail)?;
    validate_pdf(len, &head, &tail).map_err(invalid)
}

fn decode_image(
    reader: impl BufRead + Seek,
    ext: &str,
    upright: bool,
) -> Result<image::DynamicImage, MyError> {
    let format = if ext == "png" {
        ImageFormat::Png
    } else {
        ImageFormat::Jpeg
    };
    let reader = ImageReader::new(reader).with_guessed_format()?;
    if reader.format() != Some(format) {
        return Err(invalid(
            "knowledge attachment type does not match extension",
        ));
    }
    let bad_image = |e| invalid(format!("invalid knowledge image: {e}"));
    let mut decoder = reader.into_decoder().map_err(bad_image)?;
    let (width, height) = decoder.dimensions();
    if width > 12_000
        || height > 12_000
        || decoder.total_bytes() > MAX_IMAGE_DECODED_BYTES
    {
        return Err(invalid("knowledge image dimensions are too large"));
    }
    let orientation = if upright {
        decoder
            .orientation()
            .unwrap_or(image::metadata::Orientation::NoTransforms)
    } else {
        image::metadata::Orientation::NoTransforms
    };
    let mut img =
        image::DynamicImage::from_decoder(decoder).map_err(bad_image)?;
    img.apply_orientation(orientation);
    Ok(img)
}

fn prepare_media(
    base: &Path,
    mut path: String,
    mut preview: Option<String>,
    ext: &str,
    staged_pattern: bool,
) -> Result<(String, Option<String>, CreatedMedia), MyError> {
    let base = base.canonicalize()?;
    let mut original = open_staged(&base, &path)?;
    let mut generated = CreatedMedia::default();
    if ext == "pdf" {
        validate_pdf_file(&mut original)?;
        let mut thumbnail = preview
            .as_deref()
            .map(|p| open_staged(&base, p))
            .transpose()?;
        if let Some(source) = &mut thumbnail {
            decode_image(BufReader::new(source.try_clone()?), "png", false)?;
            source.rewind()?;
        }
        if staged_pattern {
            let target = base.join(DIR);
            fs::create_dir_all(&target)?;
            if target.canonicalize()? != target {
                return Err(invalid(
                    "knowledge directory must not be a symlink",
                ));
            }
            let stem = new_uuid();
            path = format!("{DIR}/{stem}.pdf");
            copy_staged(original, generated.create(base.join(&path))?)?;
            if let Some(thumbnail) = thumbnail {
                let target = format!("{DIR}/{stem}.thumb.png");
                copy_staged(thumbnail, generated.create(base.join(&target))?)?;
                preview = Some(target);
            }
        }
    } else {
        let img = decode_image(BufReader::new(original), ext, true)?;
        let (stem, _) =
            attachment_parts(&path, DIR).expect("validated attachment path");
        let target = format!("{DIR}/{stem}.preview.jpg");
        encode_preview(&img, generated.create(base.join(&target))?).map_err(
            |e| {
                invalid(format!("could not write knowledge image preview: {e}"))
            },
        )?;
        preview = Some(target);
    }
    Ok((path, preview, generated))
}

fn copy_staged(source: DiskFile, mut target: DiskFile) -> Result<(), MyError> {
    let len = source.metadata()?.len();
    if len == 0
        || len > MAX_PDF_BYTES
        || io::copy(&mut source.take(MAX_PDF_BYTES + 1), &mut target)? != len
    {
        return Err(invalid(
            "staged knowledge attachment changed during the copy",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "knowledge_tests.rs"]
mod tests;
