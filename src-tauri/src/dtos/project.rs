//! Data Transfer Object for Project entities.
//!
//! Handles database operations for projects including:
//! - CRUD operations
//! - Multiple photos via the unified `file` table (file.project_id)
//! - Fabric assignments via `fabric_x_project` junction with length
//! - Pattern assignments via `pattern_x_project` junction
//! - Cost calculation per fabric and total

use crate::entities::prelude::{
    FabricXProject, File, PatternXProject, Project,
};
use crate::entities::project::{ActiveModel, Model};
use crate::entities::{
    fabric, fabric_x_project, file, pattern_x_project, project,
};
use migration::OnConflict;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter};
use sea_orm::{
    ActiveValue::{NotSet, Set},
    DbConn, FromQueryResult,
};
use serde::{Deserialize, Serialize};
use serde_with::{serde_as, DefaultOnError, NoneAsEmptyString, PickFirst};
use tauri::AppHandle;

use crate::{
    error::MyError,
    utils::fotos::{
        create_file_record, create_image_preview, relativize_path,
        remove_file_from_disk, resolve_path,
    },
};

/// A fabric linked to a project with optional used length.
#[serde_as]
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FabricsArrayWithLength {
    pub fabric_id: String,
    #[serde_as(as = "PickFirst<(_, NoneAsEmptyString)>")]
    #[serde(default)]
    pub length: Option<f32>,
}

/// Cost breakdown for a single fabric in a project.
#[serde_as]
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FabricCostDTO {
    pub fabric_id: String,
    pub fabric_name: Option<String>,
    /// Downscaled preview path of the fabric photo (for thumbnails).
    pub foto_preview_path: Option<String>,
    /// Price per unit (e.g., per meter)
    pub price_per_unit: Option<f32>,
    /// How much was used (from fabric_x_project)
    pub length_used: Option<f32>,
    /// Calculated: price_per_unit * length_used
    pub cost: Option<f32>,
}

/// A pattern linked to a project, with the size chosen for that pattern.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PatternForProject {
    pub pattern_id: String,
    pub size: Option<String>,
}

#[serde_as]
#[derive(Debug, Clone, Deserialize, Serialize, Default, FromQueryResult)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDTO {
    pub id: String,
    pub name: String,
    #[serde_as(as = "PickFirst<(_, NoneAsEmptyString)>")]
    #[serde(default)]
    pub size: Option<i32>,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub notes: Option<String>,
    #[sea_orm(skip)]
    #[serde_as(as = "DefaultOnError")]
    #[serde(default)]
    pub fabrics: Vec<FabricsArrayWithLength>,
    #[sea_orm(skip)]
    #[serde(default)]
    pub patterns: Vec<PatternForProject>,
    /// Multiple photo paths (main is first)
    #[sea_orm(skip)]
    #[serde(default)]
    pub foto_paths: Vec<String>,
    /// Downscaled preview paths for fast display (parallel to `foto_paths`).
    #[sea_orm(skip)]
    #[serde(default)]
    pub foto_preview_paths: Vec<String>,
    /// Paths of newly uploaded photos (already written to disk by the frontend).
    /// Existing photos are referenced by `foto_paths` and are NOT re-uploaded.
    #[sea_orm(skip)]
    #[serde(default)]
    pub new_foto_paths: Vec<String>,
    #[sea_orm(skip)]
    #[serde(default)]
    pub total_costs: Option<f32>,
    #[sea_orm(skip)]
    #[serde(default)]
    pub fabric_costs: Vec<FabricCostDTO>,
}

impl From<ProjectDTO> for ActiveModel {
    fn from(value: ProjectDTO) -> Self {
        Self {
            id: if value.id.is_empty() {
                NotSet
            } else {
                Set(value.id)
            },
            name: Set(value.name),
            size: Set(value.size),
            notes: Set(value.notes.filter(|s| !s.trim().is_empty())),
        }
    }
}

impl From<Model> for ProjectDTO {
    fn from(value: Model) -> Self {
        Self {
            id: value.id,
            name: value.name,
            size: value.size,
            notes: value.notes,
            ..Default::default()
        }
    }
}

impl ProjectDTO {
    /// Calculate cost for a single fabric based on price and used length.
    fn calculate_fabric_cost(
        fabric_model: &fabric::Model,
        used_length: Option<f32>,
    ) -> FabricCostDTO {
        let cost = match (fabric_model.costs, used_length) {
            (Some(price), Some(len)) => Some(price * len),
            _ => None,
        };
        FabricCostDTO {
            fabric_id: fabric_model.id.clone(),
            fabric_name: fabric_model.name.clone(),
            foto_preview_path: None,
            price_per_unit: fabric_model.costs,
            length_used: used_length,
            cost,
        }
    }

    /// Find a project by ID with photos, fabrics (incl. costs), and patterns.
    pub async fn find_by_id(db: &DbConn, id: String) -> Result<Self, MyError> {
        let mut project_base = Project::find_by_id(id)
            .into_model::<ProjectDTO>()
            .one(db)
            .await?
            .ok_or_else(|| MyError::Validation("project not found".into()))?;

        // Load photos (project_id set in file table)
        let project_files: Vec<file::Model> = File::find()
            .filter(file::Column::ProjectId.eq(project_base.id.clone()))
            .all(db)
            .await?;
        for f in &project_files {
            project_base.foto_paths.push(f.path.clone());
            project_base
                .foto_preview_paths
                .push(f.preview_path.clone().unwrap_or_else(|| f.path.clone()));
        }

        // Load fabrics + calculate costs
        let fxp_relations: Vec<fabric_x_project::Model> =
            FabricXProject::find()
                .filter(
                    fabric_x_project::Column::ProjectId
                        .eq(project_base.id.clone()),
                )
                .all(db)
                .await?;
        let mut total: f32 = 0.0;
        for rel in &fxp_relations {
            let fab_opt = crate::entities::prelude::Fabric::find_by_id(
                rel.fabric_id.clone(),
            )
            .one(db)
            .await?;
            project_base.fabrics.push(FabricsArrayWithLength {
                fabric_id: rel.fabric_id.clone(),
                length: rel.fabric_length,
            });
            if let Some(fab_model) = fab_opt {
                let mut cost_dto =
                    Self::calculate_fabric_cost(&fab_model, rel.fabric_length);
                // Attach the fabric's preview image for the cost list.
                let fab_file = File::find()
                    .filter(
                        file::Column::FabricId.eq(Some(fab_model.id.clone())),
                    )
                    .one(db)
                    .await?;
                cost_dto.foto_preview_path =
                    fab_file.map(|f| f.preview_path.unwrap_or(f.path));
                if let Some(c) = cost_dto.cost {
                    total += c;
                }
                project_base.fabric_costs.push(cost_dto);
            }
        }
        project_base.total_costs = if total > 0.0 { Some(total) } else { None };

        // Load patterns
        let pxp_relations = PatternXProject::find()
            .filter(
                pattern_x_project::Column::ProjectId
                    .eq(project_base.id.clone()),
            )
            .all(db)
            .await?;
        project_base.patterns = pxp_relations
            .into_iter()
            .map(|r| PatternForProject {
                pattern_id: r.pattern_id,
                size: r.size,
            })
            .collect();

        Ok(project_base)
    }

    /// Resolve the stored (relative) photo paths to absolute paths for the frontend.
    pub fn resolve_paths(&mut self, app: &AppHandle) {
        self.foto_paths = self
            .foto_paths
            .iter()
            .map(|p| resolve_path(app, p))
            .collect();
        self.foto_preview_paths = self
            .foto_preview_paths
            .iter()
            .map(|p| resolve_path(app, p))
            .collect();
        for fc in &mut self.fabric_costs {
            if let Some(p) = &fc.foto_preview_path {
                fc.foto_preview_path = Some(resolve_path(app, p));
            }
        }
    }

    /// Find all projects with their photos, fabrics, patterns, and costs.
    pub async fn find_all(db: &DbConn) -> Result<Vec<Self>, MyError> {
        let projects: Vec<Model> = Project::find().all(db).await?;
        let mut result: Vec<Self> = vec![];
        for project in &projects {
            result.push(Self::find_by_id(db, project.id.clone()).await?);
        }
        Ok(result)
    }

    /// Save a project: insert/update, manage photos, fabrics, and patterns.
    pub async fn save_project(
        self,
        db: &DbConn,
        app: &AppHandle,
    ) -> Result<Self, MyError> {
        let mut active_model: project::ActiveModel = self.clone().into();
        log::debug!("save project");

        let is_new = active_model.id == NotSet;
        if is_new {
            active_model.id = Set(crate::utils::new_uuid());
        }
        let saved_project = if is_new {
            active_model.insert(db).await?
        } else {
            active_model.update(db).await?
        };
        let final_id = saved_project.id;

        // Handle new photos: originals were already written to disk by the frontend.
        let mut new_photo_paths: Vec<String> = vec![];
        for path in self.new_foto_paths.clone() {
            let preview = create_image_preview(&path);
            let file_model =
                create_file_record(&path, preview.as_deref(), db, app).await?;
            // Link file to project: set project_id on the file record
            let mut file_active: file::ActiveModel = file_model.into();
            file_active.project_id = Set(Some(final_id.clone()));
            // First photo is main, rest are not
            file_active.is_main = Set(new_photo_paths.is_empty());
            let saved_file = file_active.update(db).await?;
            new_photo_paths.push(saved_file.path);
        }

        // Remove files that are in the DB but no longer referenced in foto_paths.
        // Run for existing projects (id >= 0) even when all photos were removed,
        // and for brand-new projects that brought photos.
        if !self.id.is_empty() || !new_photo_paths.is_empty() {
            let db_files: Vec<file::Model> = File::find()
                .filter(file::Column::ProjectId.eq(final_id.clone()))
                .all(db)
                .await?;
            // Collect all paths that should be kept (relative, comparable to the DB).
            let mut keep_paths: Vec<String> = self
                .foto_paths
                .iter()
                .map(|p| relativize_path(app, p))
                .collect();
            keep_paths.extend(new_photo_paths);

            for db_file in &db_files {
                if !keep_paths.contains(&db_file.path) {
                    // Remove original + preview from disk
                    remove_file_from_disk(&resolve_path(app, &db_file.path));
                    if let Some(preview) = &db_file.preview_path {
                        remove_file_from_disk(&resolve_path(app, preview));
                    }
                    // Delete DB record using Entity::delete (ActiveModelTrait Method in scope)
                    let file_active: file::ActiveModel = db_file.clone().into();
                    file::Entity::delete(file_active).exec(db).await?;
                    log::debug!(
                        "save_project: deleted orphaned file {}",
                        db_file.path
                    );
                }
            }
        }

        // Sync fabrics (fabric_x_project)
        if !self.id.is_empty() {
            let current_relations = FabricXProject::find()
                .filter(fabric_x_project::Column::ProjectId.eq(self.id.clone()))
                .all(db)
                .await?;
            let to_delete: Vec<String> = current_relations
                .iter()
                .filter_map(|f| {
                    if !self
                        .fabrics
                        .iter()
                        .any(|nf| nf.fabric_id == f.fabric_id)
                    {
                        Some(f.fabric_id.clone())
                    } else {
                        None
                    }
                })
                .collect();
            if !to_delete.is_empty() {
                FabricXProject::delete_many()
                    .filter(
                        fabric_x_project::Column::ProjectId.eq(self.id.clone()),
                    )
                    .filter(fabric_x_project::Column::FabricId.is_in(to_delete))
                    .exec(db)
                    .await?;
            }
        }
        for f in &self.fabrics {
            let model = fabric_x_project::ActiveModel {
                fabric_id: Set(f.fabric_id.clone()),
                project_id: Set(final_id.clone()),
                fabric_length: Set(f.length),
            };
            FabricXProject::insert(model)
                .on_conflict(
                    OnConflict::columns([
                        fabric_x_project::Column::ProjectId,
                        fabric_x_project::Column::FabricId,
                    ])
                    .update_column(fabric_x_project::Column::FabricLength)
                    .to_owned(),
                )
                .exec(db)
                .await?;
        }

        // Sync patterns (pattern_x_project)
        if !self.id.is_empty() {
            let current_patterns = PatternXProject::find()
                .filter(
                    pattern_x_project::Column::ProjectId.eq(self.id.clone()),
                )
                .all(db)
                .await?;
            let to_delete_patterns: Vec<String> = current_patterns
                .iter()
                .filter_map(|p| {
                    if !self
                        .patterns
                        .iter()
                        .any(|np| np.pattern_id == p.pattern_id)
                    {
                        Some(p.pattern_id.clone())
                    } else {
                        None
                    }
                })
                .collect();
            if !to_delete_patterns.is_empty() {
                PatternXProject::delete_many()
                    .filter(
                        pattern_x_project::Column::ProjectId
                            .eq(self.id.clone()),
                    )
                    .filter(
                        pattern_x_project::Column::PatternId
                            .is_in(to_delete_patterns),
                    )
                    .exec(db)
                    .await?;
            }
        }
        for p in &self.patterns {
            let model = pattern_x_project::ActiveModel {
                pattern_id: Set(p.pattern_id.clone()),
                project_id: Set(final_id.clone()),
                size: Set(p.size.clone()),
            };
            PatternXProject::insert(model)
                .on_conflict(
                    OnConflict::columns([
                        pattern_x_project::Column::ProjectId,
                        pattern_x_project::Column::PatternId,
                    ])
                    .update_column(pattern_x_project::Column::Size)
                    .to_owned(),
                )
                .exec(db)
                .await?;
        }

        ProjectDTO::find_by_id(db, final_id).await
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json;

    /// A ProjectDTO carrying a single new photo path (written to disk by the frontend)
    /// must deserialize into `new_foto_paths`.
    #[test]
    fn test_project_dto_deserialize_single_new_foto_path() {
        let json = r#"{
            "id": "1",
            "name": "Test Project",
            "size": 42,
            "fabrics": [],
            "patterns": [],
            "fotoPaths": [],
            "newFotoPaths": ["/data/app/project/abc.jpg"],
            "totalCosts": null,
            "fabricCosts": []
        }"#;

        let project: ProjectDTO = serde_json::from_str(json)
            .expect("ProjectDTO should deserialize from valid JSON");

        assert_eq!(project.id, "1");
        assert_eq!(project.name, "Test Project");
        assert_eq!(project.size, Some(42));
        assert_eq!(project.new_foto_paths, vec!["/data/app/project/abc.jpg"]);
    }

    /// Multiple new photo paths deserialize correctly.
    #[test]
    fn test_project_dto_deserialize_multiple_new_foto_paths() {
        let json = r#"{
            "id": "",
            "name": "Multi Photo Project",
            "size": null,
            "fabrics": [],
            "patterns": [],
            "fotoPaths": [],
            "newFotoPaths": ["/a.jpg", "/b.jpg"],
            "totalCosts": null,
            "fabricCosts": []
        }"#;

        let project: ProjectDTO = serde_json::from_str(json)
            .expect("ProjectDTO should deserialize with multiple paths");

        assert_eq!(project.id, "");
        assert_eq!(project.new_foto_paths, vec!["/a.jpg", "/b.jpg"]);
    }

    /// An empty `newFotoPaths` array works correctly.
    #[test]
    fn test_project_dto_empty_new_foto_paths() {
        let json = r#"{
            "id": "0",
            "name": "No Photos",
            "size": null,
            "fabrics": [],
            "patterns": [],
            "fotoPaths": [],
            "newFotoPaths": [],
            "totalCosts": null,
            "fabricCosts": []
        }"#;

        let project: ProjectDTO = serde_json::from_str(json)
            .expect("ProjectDTO should deserialize with empty array");

        assert!(project.new_foto_paths.is_empty());
    }

    /// A missing `newFotoPaths` field defaults to an empty vec.
    #[test]
    fn test_project_dto_missing_new_foto_paths_defaults_to_empty() {
        let json = r#"{
            "id": "5",
            "name": "Default Test",
            "size": null,
            "fabrics": [],
            "patterns": [],
            "fotoPaths": [],
            "totalCosts": null,
            "fabricCosts": []
        }"#;

        let project: ProjectDTO = serde_json::from_str(json)
            .expect("ProjectDTO should deserialize without newFotoPaths");

        assert!(
            project.new_foto_paths.is_empty(),
            "new_foto_paths should default to empty Vec"
        );
    }

    /// `PatternForProject` deserializes with a chosen size and defaults a missing
    /// size to `None`.
    #[test]
    fn test_project_dto_patterns_with_size() {
        let json = r#"{
            "id": "1",
            "name": "Sizes",
            "patterns": [{"patternId": "7", "size": "M"}, {"patternId": "9"}]
        }"#;
        let project: ProjectDTO =
            serde_json::from_str(json).expect("deserialize");

        assert_eq!(
            project.patterns,
            vec![
                PatternForProject {
                    pattern_id: "7".to_string(),
                    size: Some("M".into())
                },
                PatternForProject {
                    pattern_id: "9".to_string(),
                    size: None
                },
            ]
        );

        let serialized =
            serde_json::to_string(&project.patterns).expect("serialize");
        assert!(
            serialized.contains(r#""patternId":"7","size":"M""#),
            "got: {serialized}"
        );
    }

    /// `notes` must accept null, missing and "" uniformly as None, and a blank
    /// note must persist NULL.
    #[test]
    fn test_project_dto_notes_null_absent_empty_are_none() {
        for json in [
            r#"{ "id": "1", "name": "P", "notes": null }"#,
            r#"{ "id": "1", "name": "P" }"#,
            r#"{ "id": "1", "name": "P", "notes": "" }"#,
        ] {
            let dto: ProjectDTO =
                serde_json::from_str(json).expect("deserialize");
            assert!(dto.notes.is_none(), "expected None for {json}");
        }

        // A blank note persists NULL.
        for blank in [Some(""), Some("   "), None] {
            let dto = ProjectDTO {
                id: "1".to_string(),
                name: "P".to_string(),
                notes: blank.map(String::from),
                ..Default::default()
            };
            let active: ActiveModel = dto.into();
            assert_eq!(
                active.notes,
                Set(None),
                "blank notes {blank:?} should persist as NULL"
            );
        }
    }

    /// Roundtrip: original and preview photo paths survive serialization.
    #[test]
    fn test_project_dto_roundtrip_photo_paths() {
        let project = ProjectDTO {
            id: "10".to_string(),
            name: "Roundtrip".to_string(),
            size: Some(100),
            notes: None,
            fabrics: vec![],
            patterns: vec![],
            foto_paths: vec!["/orig.jpg".to_string()],
            foto_preview_paths: vec!["/orig.preview.jpg".to_string()],
            new_foto_paths: vec!["/new.jpg".to_string()],
            total_costs: None,
            fabric_costs: vec![],
        };

        let json = serde_json::to_string(&project)
            .expect("ProjectDTO should serialize");
        assert!(
            json.contains("\"fotoPreviewPaths\":[\"/orig.preview.jpg\"]"),
            "got: {json}"
        );
        assert!(
            json.contains("\"newFotoPaths\":[\"/new.jpg\"]"),
            "got: {json}"
        );

        let deserialized: ProjectDTO = serde_json::from_str(&json)
            .expect("ProjectDTO should deserialize roundtrip");
        assert_eq!(deserialized.foto_paths, vec!["/orig.jpg"]);
        assert_eq!(deserialized.foto_preview_paths, vec!["/orig.preview.jpg"]);
        assert_eq!(deserialized.new_foto_paths, vec!["/new.jpg"]);
    }

    /// The chosen project size (`pattern_x_project.size`) must survive a later
    /// pattern-form save. `ProjectDTO::save_project` sets it; `PatternDTO::save`
    /// re-links retained patterns with `size: NotSet` + `do_nothing`, which must
    /// leave the stored value untouched. Both need a `tauri::AppHandle`, so this
    /// test drives the identical entity-level upsert sequence against real
    /// in-memory SQLite.
    #[tokio::test]
    async fn chosen_project_size_survives_pattern_resave() {
        use crate::entities::pattern_x_project::{
            ActiveModel as PxpActive, Column as PxpColumn, Entity as Pxp,
        };
        use sea_orm::{
            ActiveValue::NotSet, ConnectOptions, ConnectionTrait, Database,
            DatabaseBackend, EntityTrait, Statement,
        };

        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.expect("connect");

        // Minimal schema: the junction alone is enough for this invariant.
        db.execute_unprepared(
            "CREATE TABLE pattern_x_project (
                pattern_id TEXT NOT NULL,
                project_id TEXT NOT NULL,
                size TEXT,
                PRIMARY KEY (pattern_id, project_id)
            )",
        )
        .await
        .expect("create table");

        // 1. Project save: upsert the link with the chosen size.
        Pxp::insert(PxpActive {
            pattern_id: Set("7".to_string()),
            project_id: Set("1".to_string()),
            size: Set(Some("women:50".to_string())),
        })
        .on_conflict(
            OnConflict::columns([PxpColumn::PatternId, PxpColumn::ProjectId])
                .update_column(PxpColumn::Size)
                .to_owned(),
        )
        .exec(&db)
        .await
        .expect("project-side upsert");

        // 2. Pattern save: re-link with `size: NotSet` + `do_nothing` — a no-op
        //    conflict must preserve the existing row and its chosen size.
        Pxp::insert(PxpActive {
            pattern_id: Set("7".to_string()),
            project_id: Set("1".to_string()),
            size: NotSet,
        })
        .on_conflict(
            OnConflict::columns([PxpColumn::PatternId, PxpColumn::ProjectId])
                .do_nothing()
                .to_owned(),
        )
        .exec_without_returning(&db)
        .await
        .expect("pattern-side re-link");

        let stored: Option<String> = db
            .query_all_raw(Statement::from_string(
                DatabaseBackend::Sqlite,
                "SELECT size FROM pattern_x_project WHERE pattern_id = '7' AND project_id = '1'",
            ))
            .await
            .expect("select")
            .first()
            .and_then(|r| r.try_get::<Option<String>>("", "size").ok().flatten());

        assert_eq!(
            stored.as_deref(),
            Some("women:50"),
            "pattern re-save must not overwrite the chosen project size"
        );
    }
}
