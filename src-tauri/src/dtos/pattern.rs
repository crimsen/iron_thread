//! Data Transfer Object for Pattern entities.
//!
//! Handles database operations for sewing patterns including:
//! - CRUD operations
//! - PDF file management via the unified `file` table
//! - Project assignments via `pattern_x_project` junction

use migration::OnConflict;
use sea_orm::{
    ActiveValue::{NotSet, Set},
    DbConn, EntityTrait, FromQueryResult, LoaderTrait, QueryFilter, QueryOrder,
};
use sea_orm::{ActiveModelTrait, ColumnTrait, IntoActiveModel};
use serde::{Deserialize, Serialize};
use serde_with::{serde_as, DefaultOnError, NoneAsEmptyString, PickFirst};
use tauri::AppHandle;

use crate::entities::{
    file, pattern, pattern_x_project,
    prelude::{File, Pattern, PatternXProject},
};
use crate::{
    entities::pattern::{ActiveModel, Model},
    error::MyError,
    utils::fotos::{
        create_file_record, relativize_path, remove_file_from_disk, resolve_path,
    },
};

/// A reference to a project assigned to a pattern.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Copy)]
#[serde(rename_all = "camelCase")]
pub struct ProjectForPattern {
    pub project_id: i32,
}

#[serde_as]
#[derive(Debug, Deserialize, Serialize, Clone, Default, FromQueryResult)]
#[serde(rename_all = "camelCase")]
pub struct PatternDTO {
    pub id: i32,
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
}

impl From<PatternDTO> for ActiveModel {
    fn from(value: PatternDTO) -> Self {
        Self {
            id: if value.id < 0 { NotSet } else { Set(value.id) },
            name: Set(value.name),
            designer: Set(value.designer),
            price: Set(value.price),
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
            ..Default::default()
        }
    }
}

impl PatternDTO {
    /// Find a pattern by ID, including its file paths and project assignments.
    pub async fn find_by_id(db: &DbConn, id: i32) -> Result<Self, MyError> {
        log::debug!("PatternDTO::find_by_id: looking up pattern {}", id);
        let mut pattern_base = Pattern::find_by_id(id)
            .into_model::<PatternDTO>()
            .one(db)
            .await?
            .ok_or_else(|| MyError::Validation("pattern not found".into()))?;

        // Load associated PDF files, main PDF first
        let files: Vec<file::Model> = File::find()
            .filter(file::Column::PatternId.eq(pattern_base.id))
            .order_by_desc(file::Column::IsMain)
            .all(db)
            .await?;
        pattern_base.file_paths = files.into_iter().map(|f| f.path).collect();
        log::debug!(
            "PatternDTO::find_by_id: found {} file(s) for pattern {}",
            pattern_base.file_paths.len(),
            id
        );

        // Load associated projects
        let relations: Vec<pattern_x_project::Model> = PatternXProject::find()
            .filter(pattern_x_project::Column::PatternId.eq(pattern_base.id))
            .all(db)
            .await?;
        pattern_base.projects = relations
            .into_iter()
            .map(|rel| ProjectForPattern {
                project_id: rel.project_id,
            })
            .collect();
        Ok(pattern_base)
    }

    /// Resolve the stored (relative) file paths to absolute paths for the frontend.
    pub fn resolve_paths(&mut self, app: &AppHandle) {
        self.file_paths = self.file_paths.iter().map(|p| resolve_path(app, p)).collect();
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
            dto.projects = projects
                .iter()
                .map(|rel| ProjectForPattern {
                    project_id: rel.project_id,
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

        let active_model: pattern::ActiveModel = self.clone().into();

        // 1. Insert or update the pattern itself
        let saved_model = if active_model.id == NotSet {
            log::debug!("PatternDTO::save: inserting new pattern");
            active_model.insert(db).await?
        } else {
            log::debug!("PatternDTO::save: updating pattern id={:?}", active_model.id);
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
            file_active.pattern_id = Set(Some(final_id));
            let saved_file = file_active.update(db).await?;
            new_paths.push(saved_file.path);
        }

        // 2b. Delete-diff: remove DB files not in the keep-set (existing paths ∪
        //     newly added paths). Runs for existing patterns even when all files
        //     were removed, and for brand-new patterns that brought files.
        if self.id >= 0 || !new_paths.is_empty() {
            let db_files: Vec<file::Model> = File::find()
                .filter(file::Column::PatternId.eq(final_id))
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
            .filter(file::Column::PatternId.eq(final_id))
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
                .map(|f| f.id)
                .unwrap_or(pattern_files[0].id);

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

        // 3. Sync project assignments if updating existing pattern
        if self.id >= 0 {
            let current_relations = PatternXProject::find()
                .filter(pattern_x_project::Column::PatternId.eq(self.id))
                .all(db)
                .await?;
            let to_delete_relations: Vec<i32> = current_relations
                .iter()
                .filter_map(|p| {
                    if !self
                        .clone()
                        .projects
                        .iter()
                        .any(|proj| proj.project_id == p.project_id)
                    {
                        Some(p.project_id)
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
                    .filter(pattern_x_project::Column::PatternId.eq(self.id))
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
                pattern_id: Set(final_id),
                project_id: Set(p.project_id),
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
                .exec(db)
                .await?;
        }

        log::debug!("PatternDTO::save: reloading saved pattern {}", final_id);
        PatternDTO::find_by_id(db, final_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pattern_dto_roundtrip() {
        // Verify that serialization/deserialization works correctly
        let dto = PatternDTO {
            id: 1,
            name: Some(String::from("Test Pattern")),
            designer: Some(String::from("Test Designer")),
            price: Some(12.50),
            projects: vec![ProjectForPattern { project_id: 1 }],
            file_paths: vec![String::from("/path/to/test.pdf")],
            new_file_paths: vec![],
            main_file_path: None,
        };

        // Serialize to JSON
        let json = serde_json::to_string(&dto).expect("serialize");
        assert!(json.contains("\"name\":\"Test Pattern\""));
        assert!(json.contains("\"price\":12.5"));
        assert!(json.contains("\"projectId\":1"));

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
            id: -1,
            name: None,
            designer: None,
            price: None,
            projects: vec![],
            file_paths: vec![],
            new_file_paths: vec![],
            main_file_path: None,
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
            "id": 7,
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
        let json_min = r#"{ "id": 7, "filePaths": [] }"#;
        let dto_min: PatternDTO =
            serde_json::from_str(json_min).expect("deserialize min");
        assert!(dto_min.file_paths.is_empty());
        assert!(dto_min.new_file_paths.is_empty());
        assert!(dto_min.main_file_path.is_none());
    }
}
