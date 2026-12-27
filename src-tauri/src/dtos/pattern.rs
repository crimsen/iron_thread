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
        let mut active: file::ActiveModel = f.clone().into();
        active.display_name =
            Set((!trimmed.is_empty()).then(|| trimmed.to_string()));
        active.update(db).await?;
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
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub notes: Option<String>,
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
            notes: value.notes,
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
    /// The `app` parameter is retained for Tauri command compatibility but is no
    /// longer used for file I/O — files are pre-written by the frontend via
    /// `@tauri-apps/plugin-fs` to avoid OOM on large PDFs.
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

        let mut active_model: pattern::ActiveModel = self.clone().into();

        // 1. Insert or update the pattern itself
        let is_new = active_model.id == NotSet;
        if is_new {
            active_model.id = Set(crate::utils::new_uuid());
        }
        let saved_model = if is_new {
            log::debug!("PatternDTO::save: inserting new pattern");
            active_model.insert(db).await?
        } else {
            log::debug!(
                "PatternDTO::save: updating pattern id={:?}",
                active_model.id
            );
            active_model.update(db).await?
        };
        let final_id = saved_model.id;
        log::debug!("PatternDTO::save: pattern saved with id={}", final_id);

        // 2. Handle PDF files – link already-saved files to this pattern.
        //    The files were written directly by the frontend (via
        //    @tauri-apps/plugin-fs) to avoid OOM crashes on large PDFs. We only
        //    create the DB records here.
        let mut new_paths: Vec<String> = vec![];
        for path in self.new_file_paths.clone() {
            log::debug!(
                "PatternDTO::save: creating file record for path={}",
                path
            );
            // Track the generated PDF thumbnail (if present) as `preview_path`, so
            // the startup cleanup keeps it (it is not a separate `file` row).
            let thumb = path
                .strip_suffix(".pdf")
                .map(|stem| format!("{stem}.thumb.png"))
                .filter(|p| std::path::Path::new(p).exists());
            let file_model =
                create_file_record(&path, thumb.as_deref(), db, app).await?;
            log::debug!(
                "PatternDTO::save: file created with id={}, path={:?}",
                file_model.id,
                file_model.path
            );

            // Link the file to the pattern via pattern_id
            let mut file_active = file_model.into_active_model();
            file_active.pattern_id = Set(Some(final_id.clone()));
            let saved_file = file_active.update(db).await?;
            new_paths.push(saved_file.path);
        }

        // 2b. Delete-diff: remove DB files not in the keep-set (existing paths ∪
        //     newly added paths). Runs for existing patterns even when all files
        //     were removed, and for brand-new patterns that brought files.
        if !self.id.is_empty() || !new_paths.is_empty() {
            let db_files: Vec<file::Model> = File::find()
                .filter(file::Column::PatternId.eq(final_id.clone()))
                .all(db)
                .await?;
            let mut keep_paths: Vec<String> = self
                .file_paths
                .iter()
                .map(|p| relativize_path(app, p))
                .collect();
            keep_paths.extend(new_paths.iter().cloned());

            for db_file in &db_files {
                if !keep_paths.contains(&db_file.path) {
                    remove_file_from_disk(&resolve_path(app, &db_file.path));
                    if let Some(preview) = &db_file.preview_path {
                        remove_file_from_disk(&resolve_path(app, preview));
                    }
                    let file_active: file::ActiveModel = db_file.clone().into();
                    file::Entity::delete(file_active).exec(db).await?;
                    log::debug!(
                        "PatternDTO::save: deleted orphaned file {}",
                        db_file.path
                    );
                }
            }
        }

        // 2c. Main flag: main = explicit main_file_path, else the first kept file
        //     by id. Set is_main on the match, false on the rest.
        let pattern_files: Vec<file::Model> = File::find()
            .filter(file::Column::PatternId.eq(final_id.clone()))
            .order_by_asc(file::Column::Id)
            .all(db)
            .await?;
        if !pattern_files.is_empty() {
            let main_rel = self
                .main_file_path
                .as_ref()
                .map(|p| relativize_path(app, p));
            let main_id = main_rel
                .as_ref()
                .and_then(|mp| pattern_files.iter().find(|f| &f.path == mp))
                .map(|f| f.id.clone())
                .unwrap_or(pattern_files[0].id.clone());

            for f in &pattern_files {
                let mut active: file::ActiveModel = f.clone().into();
                active.is_main = Set(f.id == main_id);
                active.update(db).await?;
            }
            log::debug!(
                "PatternDTO::save: main file set to id={} for pattern {}",
                main_id,
                final_id
            );
        }

        // 2d. Display names: the client sends absolute paths (like `file_paths`), so
        //     relativize the keys before matching the stored rows.
        if let Some(names) = &self.display_names {
            let names: HashMap<String, String> = names
                .iter()
                .map(|(p, n)| (relativize_path(app, p), n.clone()))
                .collect();
            apply_display_names(&names, final_id.clone(), db).await?;
        }

        // 3. Sync project assignments if updating existing pattern
        if !self.id.is_empty() {
            let current_relations = PatternXProject::find()
                .filter(
                    pattern_x_project::Column::PatternId.eq(self.id.clone()),
                )
                .all(db)
                .await?;
            let to_delete_relations: Vec<String> = current_relations
                .iter()
                .filter_map(|p| {
                    if !self
                        .clone()
                        .projects
                        .iter()
                        .any(|proj| proj.project_id == p.project_id)
                    {
                        Some(p.project_id.clone())
                    } else {
                        None
                    }
                })
                .collect();
            if !to_delete_relations.is_empty() {
                log::debug!(
                    "PatternDTO::save: removing {} stale project assignments",
                    to_delete_relations.len()
                );
                PatternXProject::delete_many()
                    .filter(
                        pattern_x_project::Column::PatternId
                            .eq(self.id.clone()),
                    )
                    .filter(
                        pattern_x_project::Column::ProjectId
                            .is_in(to_delete_relations),
                    )
                    .exec(db)
                    .await?;
            }
        }

        // 4. Insert/update project assignments
        for p in &self.projects {
            log::debug!(
                "PatternDTO::save: assigning pattern {} to project {}",
                final_id,
                p.project_id
            );
            let model = pattern_x_project::ActiveModel {
                pattern_id: Set(final_id.clone()),
                project_id: Set(p.project_id.clone()),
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
        }

        log::debug!("PatternDTO::save: reloading saved pattern {}", final_id);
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
            active.update(&txn).await?;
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
            notes: None,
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
            notes: None,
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
        use sea_orm::{ConnectOptions, Database};

        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt)
            .await
            .expect("connect sqlite::memory:");
        db.execute_unprepared(
            "CREATE TABLE file (
                id TEXT NOT NULL PRIMARY KEY,
                path TEXT NOT NULL,
                preview_path TEXT,
                display_name TEXT,
                pattern_id TEXT,
                fabric_id TEXT,
                project_id TEXT,
                is_main BOOLEAN NOT NULL DEFAULT 0
            )",
        )
        .await
        .expect("create file table");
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
