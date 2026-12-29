//! Data Transfer Object for Pattern entities.
//!
//! Handles database operations for sewing patterns including:
//! - CRUD operations
//! - PDF file management via the unified `file` table
//! - Project assignments via `pattern_x_project` junction

use migration::OnConflict;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, IntoActiveModel,
    TransactionTrait,
};
use sea_orm::{
    ActiveValue::{NotSet, Set},
    DbConn, EntityTrait, FromQueryResult, LoaderTrait, QueryFilter, QueryOrder,
};
use serde::{Deserialize, Serialize};
use serde_with::{serde_as, DefaultOnError, NoneAsEmptyString, PickFirst};
use std::collections::HashMap;
use tauri::AppHandle;

use crate::entities::{
    file, pattern, pattern_x_project,
    prelude::{File, Pattern, PatternXProject},
};
use crate::{
    entities::pattern::{ActiveModel, Model},
    error::MyError,
    utils::fotos::{
        create_file_record, relativize_path, remove_file_from_disk,
        resolve_path,
    },
};

/// A reference to a project assigned to a pattern.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectForPattern {
    pub project_id: String,
}

/// A size specification for a pattern: either a numeric range or a named label.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum SizeSpec {
    Range {
        from: String,
        to: String,
        step: Option<u32>,
        #[serde(default)]
        group: Option<String>,
    },
    Label {
        value: String,
        #[serde(default)]
        group: Option<String>,
    },
}

/// Parse the stored `pattern.sizes` JSON into size specs. Invalid/mismatching
/// JSON → empty. Any `group` outside `kids|women|men` is dropped to `None`.
fn parse_sizes(raw: Option<&str>) -> Vec<SizeSpec> {
    let Some(raw) = raw else { return vec![] };
    let Ok(mut specs) = serde_json::from_str::<Vec<SizeSpec>>(raw) else {
        return vec![];
    };
    for spec in &mut specs {
        let group = match spec {
            SizeSpec::Range { group, .. } | SizeSpec::Label { group, .. } => {
                group
            }
        };
        if !matches!(group.as_deref(), Some("kids" | "women" | "men")) {
            *group = None;
        }
    }
    specs
}

/// A pattern category tag (#28): an axis (stable preset id like `targetgroup`
/// or `custom`) and its value. Stored as JSON in `pattern.categories`, like
/// `sizes`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTag {
    pub axis: String,
    pub value: String,
}

/// A tag is kept only when both axis and value carry non-whitespace text.
fn is_valid_tag(tag: &CategoryTag) -> bool {
    !tag.axis.trim().is_empty() && !tag.value.trim().is_empty()
}

/// Parse the stored `pattern.categories` JSON into tags. Invalid JSON → empty;
/// empty axes/values are dropped (`NULL`/leer = „keine Unterkategorien").
fn parse_categories(raw: Option<&str>) -> Vec<CategoryTag> {
    let Some(raw) = raw else { return vec![] };
    let Ok(tags) = serde_json::from_str::<Vec<CategoryTag>>(raw) else {
        return vec![];
    };
    tags.into_iter().filter(is_valid_tag).collect()
}

/// Serialize tags to the stored column: empty tags are dropped and no tag means
/// `None` (NULL), mirroring `sizes`.
fn categories_to_db(tags: &[CategoryTag]) -> Option<String> {
    let clean: Vec<&CategoryTag> =
        tags.iter().filter(|t| is_valid_tag(t)).collect();
    (!clean.is_empty())
        .then(|| serde_json::to_string(&clean).unwrap_or_default())
}

/// Kanonisiert eingehende `categories`-JSON (Sync-Pfad): leere Achsen/Werte
/// werden entfernt, `NULL`/leer/leere Liste bedeutet „keine Tags".
///
/// `Ok(None)` = keine Tags, `Ok(Some(json))` = normalisierte Tags,
/// `Err(())` = **strukturell ungültiges** JSON (kein `[{axis, value}]`) —
/// Aufrufer muss das als Konflikt behandeln, statt vorhandene Tags still zu
/// `NULL` zu machen.
pub(crate) fn canonicalize_categories_checked(
    raw: Option<&str>,
) -> Result<Option<String>, ()> {
    let Some(raw) = raw.filter(|s| !s.trim().is_empty()) else {
        return Ok(None);
    };
    let tags: Vec<CategoryTag> = serde_json::from_str(raw).map_err(|_| ())?;
    Ok(categories_to_db(&tags))
}

/// Collect the stored display names of `files` into a map keyed by the stored
/// (relative) path. Returns `None` when no file has a name (keeps payloads clean).
fn collect_display_names(
    files: &[file::Model],
) -> Option<HashMap<String, String>> {
    let names: HashMap<String, String> = files
        .iter()
        .filter_map(|f| f.display_name.clone().map(|n| (f.path.clone(), n)))
        .collect();
    (!names.is_empty()).then_some(names)
}

/// Apply the client's display names to a pattern's file rows.
///
/// `names` maps the **stored** (relative) path to the requested name; a blank
/// request clears the column (`None`). Only listed paths are touched.
async fn apply_display_names<C>(
    names: &HashMap<String, String>,
    pattern_id: String,
    db: &C,
) -> Result<(), MyError>
where
    C: ConnectionTrait,
{
    let rows: Vec<file::Model> = File::find()
        .filter(file::Column::PatternId.eq(pattern_id.clone()))
        .all(db)
        .await?;
    for f in &rows {
        let Some(name) = names.get(&f.path) else {
            continue;
        };
        let trimmed = name.trim();
        let new_display = (!trimmed.is_empty()).then(|| trimmed.to_string());
        if new_display == f.display_name {
            continue;
        }
        let mut active: file::ActiveModel = f.clone().into();
        active.display_name = Set(new_display);
        let updated = active.update(db).await?;
        crate::sync::record_change(
            db,
            "file",
            &updated.id,
            &crate::sync::file_content_hash(&updated),
        )
        .await?;
    }
    Ok(())
}

#[serde_as]
#[derive(Debug, Deserialize, Serialize, Clone, Default, FromQueryResult)]
#[serde(rename_all = "camelCase")]
pub struct PatternDTO {
    pub id: String,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub name: Option<String>,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub designer: Option<String>,
    #[serde_as(as = "PickFirst<(_, NoneAsEmptyString)>")]
    #[serde(default)]
    pub price: Option<f32>,
    #[sea_orm(skip)]
    #[serde_as(as = "DefaultOnError")]
    #[serde(default)]
    pub projects: Vec<ProjectForPattern>,
    #[sea_orm(skip)]
    #[serde_as(as = "DefaultOnError")]
    #[serde(default)]
    pub file_paths: Vec<String>,
    #[sea_orm(skip)]
    #[serde_as(as = "DefaultOnError")]
    #[serde(default)]
    pub new_file_paths: Vec<String>,
    #[sea_orm(skip)]
    #[serde(default)]
    pub main_file_path: Option<String>,
    /// Optional display names for the pattern's PDFs, keyed by the same absolute
    /// paths as `file_paths`/`new_file_paths`. Absent/blank names fall back to the
    /// stored file name.
    #[sea_orm(skip)]
    #[serde(default)]
    pub display_names: Option<HashMap<String, String>>,
    #[sea_orm(skip)]
    #[serde(default)]
    pub sizes: Vec<SizeSpec>,
    #[sea_orm(skip)]
    #[serde(default)]
    pub categories: Vec<CategoryTag>,
    #[sea_orm(skip)]
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub notes: Option<String>,
    /// Folder assignment (set/cleared via the move path, not the form save).
    #[serde(default)]
    pub folder_id: Option<String>,
}

impl From<PatternDTO> for ActiveModel {
    fn from(value: PatternDTO) -> Self {
        Self {
            id: if value.id.is_empty() {
                NotSet
            } else {
                Set(value.id)
            },
            name: Set(value.name),
            designer: Set(value.designer),
            price: Set(value.price),
            sizes: Set(if value.sizes.is_empty() {
                None
            } else {
                Some(serde_json::to_string(&value.sizes).unwrap_or_default())
            }),
            notes: Set(value.notes.filter(|s| !s.trim().is_empty())),
            categories: Set(categories_to_db(&value.categories)),
            folder_id: NotSet,
        }
    }
}

impl From<Model> for PatternDTO {
    fn from(value: Model) -> Self {
        Self {
            id: value.id,
            name: value.name,
            designer: value.designer,
            price: value.price,
            sizes: parse_sizes(value.sizes.as_deref()),
            categories: parse_categories(value.categories.as_deref()),
            notes: value.notes,
            folder_id: value.folder_id,
            ..Default::default()
        }
    }
}

impl PatternDTO {
    /// Find a pattern by ID, including its file paths and project assignments.
    pub async fn find_by_id(db: &DbConn, id: String) -> Result<Self, MyError> {
        log::debug!("PatternDTO::find_by_id: looking up pattern {}", id);
        let model = Pattern::find_by_id(id.clone())
            .one(db)
            .await?
            .ok_or_else(|| MyError::Validation("pattern not found".into()))?;
        let mut pattern_base = PatternDTO::from(model);

        // Load associated PDF files, main PDF first
        let files: Vec<file::Model> = File::find()
            .filter(file::Column::PatternId.eq(pattern_base.id.clone()))
            .order_by_desc(file::Column::IsMain)
            .all(db)
            .await?;
        pattern_base.file_paths =
            files.iter().map(|f| f.path.clone()).collect();
        pattern_base.display_names = collect_display_names(&files);
        log::debug!(
            "PatternDTO::find_by_id: found {} file(s) for pattern {}",
            pattern_base.file_paths.len(),
            id
        );

        // Load associated projects
        let relations: Vec<pattern_x_project::Model> = PatternXProject::find()
            .filter(
                pattern_x_project::Column::PatternId
                    .eq(pattern_base.id.clone()),
            )
            .all(db)
            .await?;
        pattern_base.projects = relations
            .into_iter()
            .map(|rel| ProjectForPattern {
                project_id: rel.project_id.clone(),
            })
            .collect();
        Ok(pattern_base)
    }

    /// Resolve the stored (relative) file paths to absolute paths for the frontend.
    pub fn resolve_paths(&mut self, app: &AppHandle) {
        self.file_paths = self
            .file_paths
            .iter()
            .map(|p| resolve_path(app, p))
            .collect();
        // Display names are keyed by the stored (relative) path; resolve the keys the
        // same way so the frontend can look them up by absolute path.
        if let Some(names) = self.display_names.take() {
            self.display_names = Some(
                names
                    .into_iter()
                    .map(|(p, n)| (resolve_path(app, &p), n))
                    .collect(),
            );
        }
    }

    /// Find all patterns with their file paths and project assignments.
    pub async fn find_all(db: &DbConn) -> Result<Vec<Self>, MyError> {
        log::debug!("PatternDTO::find_all");
        let patterns: Vec<Model> = Pattern::find().all(db).await?;
        log::debug!("PatternDTO::find_all: found {} patterns", patterns.len());
        let pattern_files: Vec<Vec<file::Model>> =
            patterns.load_many(File, db).await?;
        let pattern_projects: Vec<Vec<pattern_x_project::Model>> =
            patterns.load_many(PatternXProject, db).await?;

        let mut result: Vec<Self> = vec![];
        for (pattern, files, projects) in
            itertools::izip!(&patterns, &pattern_files, &pattern_projects)
        {
            let mut dto = PatternDTO::from(pattern.clone());
            // load_many has no order — sort main PDF first
            let mut files = files.clone();
            files.sort_by_key(|f| std::cmp::Reverse(f.is_main));
            dto.file_paths = files.iter().map(|f| f.path.clone()).collect();
            dto.display_names = collect_display_names(&files);
            dto.projects = projects
                .iter()
                .map(|rel| ProjectForPattern {
                    project_id: rel.project_id.clone(),
                })
                .collect();
            result.push(dto);
        }
        Ok(result)
    }

    /// Save a pattern, handling PDF file linking and project assignments.
    ///
    /// Läuft in einer Transaktion (Datenänderung + Sync-Aufzeichnung atomar). Der
    /// Dateisystem-/Pfadteil bleibt hier; der DB-Kern {@link apply_pattern} ist
    /// AppHandle-frei und in-memory testbar.
    pub async fn save(
        self,
        db: &DbConn,
        app: &AppHandle,
    ) -> Result<Self, MyError> {
        log::debug!(
            "PatternDTO::save: saving pattern id={}, new_files={}",
            self.id,
            self.new_file_paths.len()
        );

        let is_new = self.id.is_empty();
        let final_id = if is_new {
            crate::utils::new_uuid()
        } else {
            self.id.clone()
        };

        // Thumbnails prüfen und alle Pfade relativieren (unveränderte Funktionen).
        let new_files: Vec<(String, Option<String>)> = self
            .new_file_paths
            .iter()
            .map(|p| {
                let thumb = p
                    .strip_suffix(".pdf")
                    .map(|stem| format!("{stem}.thumb.png"))
                    .filter(|t| std::path::Path::new(t).exists())
                    .map(|t| relativize_path(app, &t));
                (relativize_path(app, p), thumb)
            })
            .collect();
        let keep_paths: Vec<String> = self
            .file_paths
            .iter()
            .map(|p| relativize_path(app, p))
            .collect();
        let main_path = self
            .main_file_path
            .as_ref()
            .map(|p| relativize_path(app, p));
        let display_names: Option<HashMap<String, String>> =
            self.display_names.as_ref().map(|m| {
                m.iter()
                    .map(|(k, v)| (relativize_path(app, k), v.clone()))
                    .collect()
            });

        let input = PatternSave {
            id: final_id.clone(),
            is_new,
            existed: !is_new,
            name: self.name.clone(),
            designer: self.designer.clone(),
            price: self.price,
            sizes: self.sizes.clone(),
            categories: self.categories.clone(),
            notes: self.notes.clone(),
            new_files,
            keep_paths,
            main_path,
            display_names,
            projects: self
                .projects
                .iter()
                .map(|p| p.project_id.clone())
                .collect(),
        };

        let txn = db.begin().await?;
        let (_saved, to_remove) = apply_pattern(&txn, input).await?;
        txn.commit().await?;

        for relative in to_remove {
            remove_file_from_disk(&resolve_path(app, &relative));
        }

        PatternDTO::find_by_id(db, final_id).await
    }

    /// Attach already-saved PDF files to an existing pattern, **additively**.
    ///
    /// Never deletes or modifies the pattern's current files; an attached file becomes
    /// the main PDF only when the pattern has no main PDF yet. Deliberately does not
    /// reuse {@link PatternDTO::save}: its delete-diff would drop files the caller did
    /// not list.
    pub async fn attach_files(
        pattern_id: String,
        paths: Vec<String>,
        display_names: Option<HashMap<String, String>>,
        db: &DbConn,
        app: &AppHandle,
    ) -> Result<Self, MyError> {
        log::debug!(
            "PatternDTO::attach_files: attaching {} file(s) to pattern {}",
            paths.len(),
            pattern_id
        );

        let txn = db.begin().await?;
        Pattern::find_by_id(pattern_id.clone())
            .one(&txn)
            .await?
            .ok_or_else(|| MyError::Validation("pattern not found".into()))?;

        // When a main PDF already exists, new files must not take the flag.
        let has_main = File::find()
            .filter(file::Column::PatternId.eq(pattern_id.clone()))
            .filter(file::Column::IsMain.eq(true))
            .one(&txn)
            .await?
            .is_some();

        for (index, path) in paths.iter().enumerate() {
            // Track the generated PDF thumbnail (if present) as `preview_path`, so
            // the startup cleanup keeps it (it is not a separate `file` row).
            let thumb = path
                .strip_suffix(".pdf")
                .map(|stem| format!("{stem}.thumb.png"))
                .filter(|p| std::path::Path::new(p).exists());
            let file_model =
                create_file_record(path, thumb.as_deref(), &txn, app).await?;

            // Link the record to the pattern; keep the existing files untouched.
            let mut active = file_model.into_active_model();
            active.pattern_id = Set(Some(pattern_id.clone()));
            active.is_main = Set(!has_main && index == 0);
            let updated = active.update(&txn).await?;
            crate::sync::record_change(
                &txn,
                "file",
                &updated.id,
                &crate::sync::file_content_hash(&updated),
            )
            .await?;
        }

        // Keep the handed-over original names (client sends absolute paths).
        if let Some(names) = display_names {
            let names: HashMap<String, String> = names
                .iter()
                .map(|(p, n)| (relativize_path(app, p), n.clone()))
                .collect();
            apply_display_names(&names, pattern_id.clone(), &txn).await?;
        }
        txn.commit().await?;

        PatternDTO::find_by_id(db, pattern_id).await
    }
}

/// Eingaben für den AppHandle-freien DB-Teil des Muster-Speicherns.
///
/// Alle Pfade sind **relativ** zum App-Datenverzeichnis.
pub(crate) struct PatternSave {
    pub id: String,
    pub is_new: bool,
    /// Ob das Muster schon existierte (steuert den Lösch-Diff).
    pub existed: bool,
    pub name: Option<String>,
    pub designer: Option<String>,
    pub price: Option<f32>,
    pub sizes: Vec<SizeSpec>,
    pub categories: Vec<CategoryTag>,
    pub notes: Option<String>,
    /// Neue Dateien: relativer Pfad plus optionaler relativer Thumbnail-Pfad.
    pub new_files: Vec<(String, Option<String>)>,
    /// Behalten-Liste (relativ) der bestehenden Dateien.
    pub keep_paths: Vec<String>,
    pub main_path: Option<String>,
    /// Relativer Pfad → Anzeigename.
    pub display_names: Option<HashMap<String, String>>,
    pub projects: Vec<String>,
}

/// Kanonischer Hash der semantischen Felder eines Musters (ohne Version/Zeit).
///
/// `folderId`/`categories` kommen nur dazu, wenn gesetzt — so bleiben die Hashes
/// unsortierter/untagged Zeilen unverändert (kein Scheinkonflikt beim ersten Sync).
pub(crate) fn pattern_content_hash(model: &pattern::Model) -> String {
    let mut value = serde_json::json!({
        "name": model.name,
        "designer": model.designer,
        "price": model.price,
        "sizes": model.sizes,
        "notes": model.notes,
    });
    crate::sync::insert_optional_fields(
        &mut value,
        [
            ("categories", model.categories.as_deref()),
            ("folderId", model.folder_id.as_deref()),
        ],
    );
    crate::sync::content_hash(&value)
}

/// DB-Teil des Muster-Speicherns, AppHandle-frei (in-memory testbar).
///
/// Liefert die **relativen** Pfade der Dateien zurück, die der Aufrufer nach dem
/// Commit von der Platte entfernt.
pub(crate) async fn apply_pattern<C: ConnectionTrait>(
    db: &C,
    input: PatternSave,
) -> Result<(pattern::Model, Vec<String>), MyError> {
    let active = pattern::ActiveModel {
        id: Set(input.id.clone()),
        name: Set(input.name),
        designer: Set(input.designer),
        price: Set(input.price),
        sizes: Set(if input.sizes.is_empty() {
            None
        } else {
            Some(serde_json::to_string(&input.sizes).unwrap_or_default())
        }),
        notes: Set(input.notes.filter(|s| !s.trim().is_empty())),
        categories: Set(categories_to_db(&input.categories)),
        folder_id: NotSet,
    };
    let saved = if input.is_new {
        active.insert(db).await?
    } else {
        active.update(db).await?
    };
    let final_id = saved.id.clone();
    crate::sync::record_change(
        db,
        "pattern",
        &final_id,
        &pattern_content_hash(&saved),
    )
    .await?;

    // Neue Dateien anlegen.
    let mut new_paths: Vec<String> = vec![];
    for (rel, thumb) in input.new_files {
        let new_file = file::ActiveModel {
            id: Set(crate::utils::new_uuid()),
            path: Set(rel),
            preview_path: Set(thumb),
            display_name: Set(None),
            pattern_id: Set(Some(final_id.clone())),
            fabric_id: Set(None),
            project_id: Set(None),
            person_id: Set(None),
            knowledge_id: Set(None),
            is_main: Set(false),
        };
        let saved_file = new_file.insert(db).await?;
        crate::sync::record_change(
            db,
            "file",
            &saved_file.id,
            &crate::sync::file_content_hash(&saved_file),
        )
        .await?;
        new_paths.push(saved_file.path);
    }

    // Lösch-Diff: Dateien, die nicht mehr in der Behalten-Liste stehen.
    let mut to_remove: Vec<String> = vec![];
    if input.existed || !new_paths.is_empty() {
        let db_files: Vec<file::Model> = File::find()
            .filter(file::Column::PatternId.eq(final_id.clone()))
            .all(db)
            .await?;
        let mut keep = input.keep_paths.clone();
        keep.extend(new_paths.iter().cloned());
        for db_file in &db_files {
            if !keep.contains(&db_file.path) {
                to_remove.push(db_file.path.clone());
                if let Some(p) = &db_file.preview_path {
                    to_remove.push(p.clone());
                }
                let file_active: file::ActiveModel = db_file.clone().into();
                file::Entity::delete(file_active).exec(db).await?;
                crate::sync::mark_deleted(db, "file", &db_file.id).await?;
            }
        }
    }

    // Main-Flag: explizites `main_path`, sonst erste Datei nach id.
    let pattern_files: Vec<file::Model> = File::find()
        .filter(file::Column::PatternId.eq(final_id.clone()))
        .order_by_asc(file::Column::Id)
        .all(db)
        .await?;
    if !pattern_files.is_empty() {
        let main_id = input
            .main_path
            .as_ref()
            .and_then(|mp| pattern_files.iter().find(|f| &f.path == mp))
            .map(|f| f.id.clone())
            .unwrap_or(pattern_files[0].id.clone());
        for f in &pattern_files {
            let is_main = f.id == main_id;
            if f.is_main == is_main {
                continue;
            }
            let mut active: file::ActiveModel = f.clone().into();
            active.is_main = Set(is_main);
            let updated = active.update(db).await?;
            crate::sync::record_change(
                db,
                "file",
                &updated.id,
                &crate::sync::file_content_hash(&updated),
            )
            .await?;
        }
    }

    // Anzeigenamen der Dateien.
    if let Some(names) = &input.display_names {
        apply_display_names(names, final_id.clone(), db).await?;
    }

    // Verknüpfungen: entfernen, was nicht mehr gewünscht ist.
    if input.existed {
        let current = PatternXProject::find()
            .filter(pattern_x_project::Column::PatternId.eq(final_id.clone()))
            .all(db)
            .await?;
        let to_delete: Vec<String> = current
            .iter()
            .filter(|p| !input.projects.contains(&p.project_id))
            .map(|p| p.project_id.clone())
            .collect();
        if !to_delete.is_empty() {
            PatternXProject::delete_many()
                .filter(
                    pattern_x_project::Column::PatternId.eq(final_id.clone()),
                )
                .filter(
                    pattern_x_project::Column::ProjectId
                        .is_in(to_delete.clone()),
                )
                .exec(db)
                .await?;
            for project_id in &to_delete {
                crate::sync::mark_deleted(
                    db,
                    "pattern_x_project",
                    &format!("{final_id}|{project_id}"),
                )
                .await?;
            }
        }
    }
    for project_id in &input.projects {
        let model = pattern_x_project::ActiveModel {
            pattern_id: Set(final_id.clone()),
            project_id: Set(project_id.clone()),
            size: NotSet,
        };
        PatternXProject::insert(model)
            .on_conflict(
                OnConflict::columns([
                    pattern_x_project::Column::PatternId,
                    pattern_x_project::Column::ProjectId,
                ])
                .do_nothing()
                .to_owned(),
            )
            .exec_without_returning(db)
            .await?;
        if let Some(row) = PatternXProject::find()
            .filter(pattern_x_project::Column::PatternId.eq(final_id.clone()))
            .filter(pattern_x_project::Column::ProjectId.eq(project_id.clone()))
            .one(db)
            .await?
        {
            crate::sync::record_change(
                db,
                "pattern_x_project",
                &format!("{final_id}|{project_id}"),
                &crate::sync::content_hash(
                    &serde_json::json!({ "size": row.size }),
                ),
            )
            .await?;
        }
    }

    Ok((saved, to_remove))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pattern_dto_roundtrip() {
        // Verify that serialization/deserialization works correctly
        let dto = PatternDTO {
            id: "1".to_string(),
            name: Some(String::from("Test Pattern")),
            designer: Some(String::from("Test Designer")),
            price: Some(12.50),
            projects: vec![ProjectForPattern {
                project_id: "1".to_string(),
            }],
            file_paths: vec![String::from("/path/to/test.pdf")],
            new_file_paths: vec![],
            main_file_path: None,
            display_names: None,
            sizes: vec![],
            categories: vec![],
            notes: None,
            folder_id: None,
        };

        // Serialize to JSON
        let json = serde_json::to_string(&dto).expect("serialize");
        assert!(json.contains("\"name\":\"Test Pattern\""));
        assert!(json.contains("\"price\":12.5"));
        assert!(json.contains("\"projectId\":\"1\""));

        // Deserialize back
        let deserialized: PatternDTO =
            serde_json::from_str(&json).expect("deserialize");
        assert_eq!(deserialized.id, dto.id);
        assert_eq!(deserialized.name, dto.name);
        assert_eq!(deserialized.designer, dto.designer);
        assert_eq!(deserialized.price, dto.price);
        assert_eq!(deserialized.projects.len(), 1);
        assert_eq!(deserialized.file_paths.len(), 1);
    }

    #[test]
    fn test_pattern_dto_empty_fields() {
        // Verify that optional fields can be null/missing
        let dto = PatternDTO {
            id: String::new(),
            name: None,
            designer: None,
            price: None,
            projects: vec![],
            file_paths: vec![],
            new_file_paths: vec![],
            main_file_path: None,
            display_names: None,
            sizes: vec![],
            categories: vec![],
            notes: None,
            folder_id: None,
        };

        let json = serde_json::to_string(&dto).expect("serialize");
        // name is serialized as empty string due to NoneAsEmptyString
        // price should be serialized as null since it uses PickFirst with NoneAsEmptyString fallback
        assert!(json.contains("\"name\":\"\""));
        assert!(json.contains("\"price\":null"));

        let deserialized: PatternDTO =
            serde_json::from_str(&json).expect("deserialize");
        assert!(deserialized.name.is_none());
        assert!(deserialized.price.is_none());
        assert!(deserialized.projects.is_empty());
    }

    #[test]
    fn test_pattern_dto_multi_file_payload() {
        // Deserialize a client payload carrying the keep-list, new files and the
        // chosen main file.
        let json = r#"{
            "id": "7",
            "filePaths": ["/a/existing.pdf", "/b/other.pdf"],
            "newFilePaths": ["/c/new.pdf"],
            "mainFilePath": "/c/new.pdf"
        }"#;
        let dto: PatternDTO = serde_json::from_str(json).expect("deserialize");

        assert_eq!(
            dto.file_paths,
            vec!["/a/existing.pdf".to_string(), "/b/other.pdf".to_string()]
        );
        assert_eq!(dto.new_file_paths, vec!["/c/new.pdf".to_string()]);
        assert_eq!(dto.main_file_path.as_deref(), Some("/c/new.pdf"));

        // `mainFilePath: null` and missing transient fields are accepted.
        let json_min = r#"{ "id": "7", "filePaths": [] }"#;
        let dto_min: PatternDTO =
            serde_json::from_str(json_min).expect("deserialize min");
        assert!(dto_min.file_paths.is_empty());
        assert!(dto_min.new_file_paths.is_empty());
        assert!(dto_min.main_file_path.is_none());
    }

    #[test]
    fn test_pattern_dto_sizes_notes_payload() {
        // A client payload carrying size specs (ranges + labels) and HTML notes.
        let json = r#"{
            "id": "3",
            "sizes": [
                {"kind":"range","from":"56","to":"104","step":6},
                {"kind":"range","from":"32","to":"50","step":2,"group":"women"},
                {"kind":"label","value":"M"},
                {"kind":"label","value":"Herren","group":"men"}
            ],
            "notes": "<p>x</p>"
        }"#;
        let dto: PatternDTO = serde_json::from_str(json).expect("deserialize");

        assert_eq!(
            dto.sizes,
            vec![
                SizeSpec::Range {
                    from: "56".into(),
                    to: "104".into(),
                    step: Some(6),
                    group: None
                },
                SizeSpec::Range {
                    from: "32".into(),
                    to: "50".into(),
                    step: Some(2),
                    group: Some("women".into())
                },
                SizeSpec::Label {
                    value: "M".into(),
                    group: None
                },
                SizeSpec::Label {
                    value: "Herren".into(),
                    group: Some("men".into())
                },
            ]
        );
        assert_eq!(dto.notes.as_deref(), Some("<p>x</p>"));

        // `sizes` defaults to an empty vec when absent.
        let json_min = r#"{ "id": "3" }"#;
        let dto_min: PatternDTO =
            serde_json::from_str(json_min).expect("deserialize min");
        assert!(dto_min.sizes.is_empty());
        assert!(dto_min.notes.is_none());
    }

    #[test]
    fn test_pattern_dto_notes_null_and_absent_are_none() {
        // `notes` must accept null, missing and "" uniformly as None.
        let with_null: PatternDTO =
            serde_json::from_str(r#"{ "id": "1", "notes": null }"#)
                .expect("null notes");
        assert!(with_null.notes.is_none());

        let absent: PatternDTO =
            serde_json::from_str(r#"{ "id": "1" }"#).expect("absent notes");
        assert!(absent.notes.is_none());

        let empty: PatternDTO =
            serde_json::from_str(r#"{ "id": "1", "notes": "" }"#)
                .expect("empty notes");
        assert!(empty.notes.is_none());
    }

    #[test]
    fn test_pattern_blank_notes_persist_as_null() {
        // A pattern saved with a blank note must persist `notes = NULL`.
        for blank in [Some(""), Some("   "), None] {
            let dto = PatternDTO {
                id: "1".to_string(),
                notes: blank.map(String::from),
                ..Default::default()
            };
            let active: ActiveModel = dto.into();
            assert_eq!(
                active.notes,
                Set(None),
                "blank notes {:?} should persist as NULL",
                blank
            );
        }
    }

    #[test]
    fn test_pattern_from_model_invalid_sizes_is_empty() {
        let model = Model {
            id: "5".to_string(),
            name: None,
            designer: None,
            price: None,
            sizes: Some("not json".to_string()),
            notes: None,
            categories: None,
            folder_id: None,
        };
        assert!(PatternDTO::from(model).sizes.is_empty());
    }

    #[test]
    fn test_pattern_unknown_group_is_dropped() {
        // Only kids|women|men are valid; anything else becomes None.
        let model = Model {
            id: "7".to_string(),
            name: None,
            designer: None,
            price: None,
            sizes: Some(
                r#"[{"kind":"range","from":"32","to":"50","step":2,"group":"adults"},{"kind":"label","value":"M","group":"women"}]"#
                    .to_string(),
            ),
            notes: None,
            categories: None,
            folder_id: None,
        };
        let dto = PatternDTO::from(model);
        assert_eq!(
            dto.sizes,
            vec![
                SizeSpec::Range {
                    from: "32".into(),
                    to: "50".into(),
                    step: Some(2),
                    group: None
                },
                SizeSpec::Label {
                    value: "M".into(),
                    group: Some("women".into())
                },
            ]
        );
    }

    #[test]
    fn test_pattern_categories_normalize_and_roundtrip() {
        // Empty axes/values are dropped; the rest survives a JSON roundtrip.
        let dto = PatternDTO {
            id: String::new(),
            categories: vec![
                CategoryTag {
                    axis: "targetgroup".into(),
                    value: "kids".into(),
                },
                CategoryTag {
                    axis: "  ".into(),
                    value: "ignored".into(),
                },
                CategoryTag {
                    axis: "sleeve".into(),
                    value: "".into(),
                },
                CategoryTag {
                    axis: "custom".into(),
                    value: "Kapuze".into(),
                },
            ],
            ..Default::default()
        };
        let active: ActiveModel = dto.into();
        let Set(stored) = active.categories else {
            panic!("categories not set")
        };
        let stored = stored.expect("non-empty tags are stored");
        assert!(stored.contains("targetgroup"));
        assert!(!stored.contains("ignored"));

        let model = Model {
            id: "7".to_string(),
            name: None,
            designer: None,
            price: None,
            sizes: None,
            notes: None,
            categories: Some(stored),
            folder_id: None,
        };
        assert_eq!(
            PatternDTO::from(model).categories,
            vec![
                CategoryTag {
                    axis: "targetgroup".into(),
                    value: "kids".into()
                },
                CategoryTag {
                    axis: "custom".into(),
                    value: "Kapuze".into()
                },
            ]
        );

        // Only empty tags → NULL column.
        let empty: ActiveModel = PatternDTO {
            id: "x".to_string(),
            categories: vec![CategoryTag {
                axis: "".into(),
                value: "x".into(),
            }],
            ..Default::default()
        }
        .into();
        assert_eq!(empty.categories, Set(None));
    }

    #[test]
    fn test_pattern_categories_hash_compat_and_inclusion() {
        let base = Model {
            id: "p".to_string(),
            name: Some("M".into()),
            designer: None,
            price: None,
            sizes: None,
            notes: None,
            categories: None,
            folder_id: None,
        };
        // Without tags/folder the hash equals the pre-#28 projection (new keys
        // are omitted), so existing rows keep their content hashes.
        assert_eq!(
            pattern_content_hash(&base),
            crate::sync::content_hash(&serde_json::json!({
                "name": base.name,
                "designer": base.designer,
                "price": base.price,
                "sizes": base.sizes,
                "notes": base.notes,
            }))
        );
        let mut tagged = base.clone();
        tagged.categories =
            Some(r#"[{"axis":"custom","value":"Kapuze"}]"#.into());
        assert_ne!(pattern_content_hash(&base), pattern_content_hash(&tagged));
        let mut filed = base.clone();
        filed.folder_id = Some("f1".into());
        assert_ne!(pattern_content_hash(&base), pattern_content_hash(&filed));
    }

    #[test]
    fn test_pattern_invalid_categories_json_is_empty() {
        let model = Model {
            id: "8".to_string(),
            name: None,
            designer: None,
            price: None,
            sizes: None,
            notes: None,
            categories: Some("not json".to_string()),
            folder_id: None,
        };
        assert!(PatternDTO::from(model).categories.is_empty());
    }

    #[test]
    fn test_pattern_dto_sizes_roundtrip_json() {
        // ActiveModel stores size specs as JSON and the DTO reads them back.
        let dto = PatternDTO {
            id: String::new(),
            sizes: vec![
                SizeSpec::Range {
                    from: "56".into(),
                    to: "104".into(),
                    step: None,
                    group: Some("kids".into()),
                },
                SizeSpec::Label {
                    value: "S".into(),
                    group: None,
                },
            ],
            ..Default::default()
        };
        let active: ActiveModel = dto.clone().into();
        let Set(stored) = active.sizes else {
            panic!("sizes not set")
        };
        let model = Model {
            id: "6".to_string(),
            name: None,
            designer: None,
            price: None,
            sizes: stored,
            notes: None,
            categories: None,
            folder_id: None,
        };
        assert_eq!(PatternDTO::from(model).sizes, dto.sizes);
    }

    #[test]
    fn test_pattern_dto_display_names_payload() {
        // Client payload: names keyed by the same absolute paths as file_paths.
        let json = r#"{
            "id": "3",
            "filePaths": ["/a/existing.pdf", "/a/other.pdf"],
            "newFilePaths": ["/a/new.pdf"],
            "displayNames": {
                "/a/existing.pdf": "Hose",
                "/a/new.pdf": "Kleid"
            }
        }"#;
        let dto: PatternDTO = serde_json::from_str(json).expect("deserialize");
        let names = dto.display_names.expect("displayNames present");
        assert_eq!(
            names.get("/a/existing.pdf").map(String::as_str),
            Some("Hose")
        );
        assert_eq!(names.get("/a/new.pdf").map(String::as_str), Some("Kleid"));

        // Absent `displayNames` stays None (nothing to apply).
        let dto_min: PatternDTO =
            serde_json::from_str(r#"{ "id": "3" }"#).expect("min");
        assert!(dto_min.display_names.is_none());
    }

    #[test]
    fn test_collect_display_names_skips_files_without_a_name() {
        let files = vec![
            file::Model {
                id: "1".to_string(),
                path: "pattern/a.pdf".into(),
                preview_path: None,
                display_name: Some("Hose".into()),
                pattern_id: Some("1".to_string()),
                fabric_id: None,
                project_id: None,
                person_id: None,
                knowledge_id: None,
                is_main: true,
            },
            file::Model {
                id: "2".to_string(),
                path: "pattern/b.pdf".into(),
                preview_path: None,
                display_name: None,
                pattern_id: Some("1".to_string()),
                fabric_id: None,
                project_id: None,
                person_id: None,
                knowledge_id: None,
                is_main: false,
            },
        ];
        let names = collect_display_names(&files).expect("names");
        assert_eq!(names.len(), 1);
        assert_eq!(
            names.get("pattern/a.pdf").map(String::as_str),
            Some("Hose")
        );
        assert!(!names.contains_key("pattern/b.pdf"));
        // No names at all -> None.
        assert!(collect_display_names(&files[1..]).is_none());
    }

    #[tokio::test]
    async fn test_apply_display_names_stores_kept_and_new_and_clears_blank() {
        use migration::MigratorTrait;
        use sea_orm::{ConnectOptions, Database};

        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt)
            .await
            .expect("connect sqlite::memory:");
        // Echte Migrationen, damit die Sync-Tabellen vorhanden sind.
        migration::Migrator::up(&db, None).await.unwrap();
        crate::database::ensure_local_device(&db).await.unwrap();
        db.execute_unprepared(
            "INSERT INTO pattern (id, name) VALUES ('1', 'A'), ('2', 'B')",
        )
        .await
        .expect("seed patterns");
        db.execute_unprepared(
            "INSERT INTO file (id, path, display_name, pattern_id, is_main)
             VALUES
               ('1', 'pattern/kept.pdf', NULL, '1', 1),
               ('2', 'pattern/new.pdf', NULL, '1', 0),
               ('3', 'pattern/other.pdf', 'Alt', '2', 0)",
        )
        .await
        .expect("seed files");

        // Kept and new files both get a name; whitespace is trimmed.
        let names: HashMap<String, String> = [
            ("pattern/kept.pdf".to_string(), "Hose".to_string()),
            ("pattern/new.pdf".to_string(), "  Kleid  ".to_string()),
        ]
        .into_iter()
        .collect();
        apply_display_names(&names, "1".to_string(), &db)
            .await
            .expect("apply");

        let kept = File::find_by_id("1".to_string())
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(kept.display_name.as_deref(), Some("Hose"));
        let new = File::find_by_id("2".to_string())
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(new.display_name.as_deref(), Some("Kleid"));

        // A blank request clears the stored name; unlisted rows keep theirs.
        let clear: HashMap<String, String> =
            [("pattern/kept.pdf".to_string(), "   ".to_string())]
                .into_iter()
                .collect();
        apply_display_names(&clear, "1".to_string(), &db)
            .await
            .expect("clear");
        let kept = File::find_by_id("1".to_string())
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert!(kept.display_name.is_none());
        let other = File::find_by_id("3".to_string())
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(other.display_name.as_deref(), Some("Alt"));
    }
}

/// In-memory-Tests für den AppHandle-freien DB-Kern (Aufgabe 3, Option B).
#[cfg(test)]
mod sync_tests {
    use super::*;
    use migration::MigratorTrait;
    use sea_orm::{ConnectOptions, Database, DatabaseConnection};

    async fn setup() -> DatabaseConnection {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        migration::Migrator::up(&db, None).await.unwrap();
        crate::database::ensure_local_device(&db).await.unwrap();
        db
    }

    fn base(id: &str, is_new: bool, existed: bool) -> PatternSave {
        PatternSave {
            id: id.to_string(),
            is_new,
            existed,
            name: Some("Muster".to_string()),
            designer: None,
            price: None,
            sizes: vec![],
            categories: vec![],
            notes: None,
            new_files: vec![],
            keep_paths: vec![],
            main_path: None,
            display_names: None,
            projects: vec![],
        }
    }

    /// Anlegen: Datei-Zeilen mit relativen Pfaden, Main-Flag auf der ersten Datei
    /// und Sync-Aufzeichnung für Muster und Dateien.
    #[tokio::test]
    async fn creates_pattern_with_files_and_records_changes() {
        let db = setup().await;
        let mut input = base("pat1", true, false);
        input.new_files = vec![
            (
                "pattern/a.pdf".to_string(),
                Some("pattern/a.thumb.png".to_string()),
            ),
            ("pattern/b.pdf".to_string(), None),
        ];
        let (model, to_remove) = apply_pattern(&db, input).await.unwrap();
        assert_eq!(model.id, "pat1");
        assert!(to_remove.is_empty());

        let files = File::find()
            .filter(file::Column::PatternId.eq(Some("pat1".to_string())))
            .all(&db)
            .await
            .unwrap();
        assert_eq!(files.len(), 2);
        let a = files.iter().find(|f| f.path == "pattern/a.pdf").unwrap();
        assert_eq!(a.preview_path.as_deref(), Some("pattern/a.thumb.png"));
        assert!(a.is_main, "erste Datei ist das Haupt-PDF");
        assert!(!crate::sync::vector_of(&db, "pattern", "pat1")
            .await
            .unwrap()
            .is_empty());
        for f in &files {
            assert!(
                !crate::sync::vector_of(&db, "file", &f.id)
                    .await
                    .unwrap()
                    .is_empty(),
                "Datei {} hat eine Sync-Aufzeichnung",
                f.path
            );
        }
    }

    /// Lösch-Diff: eine nicht mehr aufgeführte Datei wird entfernt, zum Aufräumen
    /// gemeldet und mit einem Grabstein versehen.
    #[tokio::test]
    async fn delete_diff_reports_and_tombstones_removed_files() {
        let db = setup().await;
        let mut create = base("pat1", true, false);
        create.new_files = vec![
            ("pattern/a.pdf".to_string(), None),
            ("pattern/b.pdf".to_string(), None),
        ];
        apply_pattern(&db, create).await.unwrap();

        let mut save = base("pat1", false, true);
        save.keep_paths = vec!["pattern/a.pdf".to_string()];
        let (_, to_remove) = apply_pattern(&db, save).await.unwrap();

        assert!(to_remove.contains(&"pattern/b.pdf".to_string()));
        let remaining = File::find()
            .filter(file::Column::PatternId.eq(Some("pat1".to_string())))
            .all(&db)
            .await
            .unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].path, "pattern/a.pdf");
    }

    /// Kategorien werden als JSON gespeichert, beim Lesen zurückgegeben und in
    /// den Hash aufgenommen.
    #[tokio::test]
    async fn pattern_categories_are_stored_and_hashed() {
        let db = setup().await;
        let mut input = base("pat1", true, false);
        input.categories = vec![
            CategoryTag {
                axis: "targetgroup".into(),
                value: "kids".into(),
            },
            CategoryTag {
                axis: "custom".into(),
                value: "Kapuze".into(),
            },
        ];
        let (model, _) = apply_pattern(&db, input).await.unwrap();
        let stored = model.categories.clone().expect("categories stored");
        assert!(stored.contains("Kapuze"));

        let reread =
            PatternDTO::find_by_id(&db, model.id.clone()).await.unwrap();
        assert_eq!(reread.categories.len(), 2);
        assert!(!crate::sync::vector_of(&db, "pattern", "pat1")
            .await
            .unwrap()
            .is_empty());
    }
}
