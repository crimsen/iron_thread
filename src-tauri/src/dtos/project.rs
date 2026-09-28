//! Data Transfer Object for Project entities.
//!
//! Handles database operations for projects including:
//! - CRUD operations
//! - Multiple photos via the unified `file` table (file.project_id)
//! - Fabric assignments via `fabric_x_project` junction with length
//! - Pattern assignments via `pattern_x_project` junction
//! - Cost calculation per fabric and total

use crate::entities::prelude::{FabricXProject, File, PatternXProject, Project};
use crate::entities::{fabric, fabric_x_project, file, pattern_x_project, project};
use crate::entities::project::{ActiveModel, Model};
use migration::OnConflict;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter,
};
use sea_orm::{
    ActiveValue::{NotSet, Set},
    DbConn, FromQueryResult,
};
use serde::{Deserialize, Serialize};
use serde_with::base64::Base64;
use serde_with::{serde_as, DefaultOnError, NoneAsEmptyString, PickFirst};
use tauri::AppHandle;

use crate::{error::MyError, utils::fotos::{create_file, FileUseCase}};

/// A fabric linked to a project with optional used length.
#[serde_as]
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Copy)]
#[serde(rename_all = "camelCase")]
pub struct FabricsArrayWithLength {
    pub fabric_id: i32,
    #[serde_as(as = "PickFirst<(_, NoneAsEmptyString)>")]
    #[serde(default)]
    pub length: Option<f32>,
}

/// Cost breakdown for a single fabric in a project.
#[serde_as]
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FabricCostDTO {
    pub fabric_id: i32,
    pub fabric_name: Option<String>,
    /// Price per unit (e.g., per meter)
    pub price_per_unit: Option<f32>,
    /// How much was used (from fabric_x_project)
    pub length_used: Option<f32>,
    /// Calculated: price_per_unit * length_used
    pub cost: Option<f32>,
}

#[serde_as]
#[derive(Debug, Clone, Deserialize, Serialize, Default, FromQueryResult)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDTO {
    pub id: i32,
    pub name: String,
    #[serde_as(as = "PickFirst<(_, NoneAsEmptyString)>")]
    #[serde(default)]
    pub size: Option<i32>,
    #[sea_orm(skip)]
    #[serde_as(as = "DefaultOnError")]
    #[serde(default)]
    pub fabrics: Vec<FabricsArrayWithLength>,
    #[sea_orm(skip)]
    #[serde(default)]
    pub patterns: Vec<i32>,
    /// Multiple photo paths (main is first)
    #[sea_orm(skip)]
    #[serde(default)]
    pub foto_paths: Vec<String>,
    /// Multiple new photo file data (base64-decoded bytes) to be uploaded.
    /// Existing photos are referenced by `foto_paths` and are NOT re-uploaded.
    /// Each element in the JSON array is a base64-encoded string that gets decoded
    /// into raw bytes via `serde_with::base64::Base64`.
    #[sea_orm(skip)]
    #[serde_as(as = "Vec<Base64>")]
    #[serde(default)]
    pub file_data: Vec<Vec<u8>>,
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
            id: if value.id < 0 { NotSet } else { Set(value.id) },
            name: Set(value.name),
            size: Set(value.size),
        }
    }
}

impl From<Model> for ProjectDTO {
    fn from(value: Model) -> Self {
        Self {
            id: value.id,
            name: value.name,
            size: value.size,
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
            fabric_id: fabric_model.id,
            fabric_name: fabric_model.name.clone(),
            price_per_unit: fabric_model.costs,
            length_used: used_length,
            cost,
        }
    }

    /// Find a project by ID with photos, fabrics (incl. costs), and patterns.
    pub async fn find_by_id(db: &DbConn, id: i32) -> Result<Self, MyError> {
        let mut project_base = Project::find_by_id(id)
            .into_model::<ProjectDTO>()
            .one(db)
            .await?
            .ok_or_else(|| MyError::Validation("project not found".into()))?;

        // Load photos (project_id set in file table)
        let project_files: Vec<file::Model> = File::find()
            .filter(file::Column::ProjectId.eq(project_base.id))
            .all(db)
            .await?;
        for f in &project_files {
            project_base.foto_paths.push(f.path.clone());
        }

        // Load fabrics + calculate costs
        let fxp_relations: Vec<fabric_x_project::Model> = FabricXProject::find()
            .filter(fabric_x_project::Column::ProjectId.eq(project_base.id))
            .all(db)
            .await?;
        let mut total: f32 = 0.0;
        for rel in &fxp_relations {
            let fab_opt = crate::entities::prelude::Fabric::find_by_id(rel.fabric_id)
                .one(db)
                .await?;
            project_base.fabrics.push(FabricsArrayWithLength {
                fabric_id: rel.fabric_id,
                length: rel.fabric_length,
            });
            if let Some(fab_model) = fab_opt {
                let cost_dto = Self::calculate_fabric_cost(&fab_model, rel.fabric_length);
                if let Some(c) = cost_dto.cost {
                    total += c;
                }
                project_base.fabric_costs.push(cost_dto);
            }
        }
        project_base.total_costs = if total > 0.0 { Some(total) } else { None };

        // Load patterns
        let pxp_relations = PatternXProject::find()
            .filter(pattern_x_project::Column::ProjectId.eq(project_base.id))
            .all(db)
            .await?;
        project_base.patterns = pxp_relations
            .into_iter()
            .map(|r| r.pattern_id)
            .collect();

        Ok(project_base)
    }

    /// Find all projects with their photos, fabrics, patterns, and costs.
    pub async fn find_all(db: &DbConn) -> Result<Vec<Self>, MyError> {
        let projects: Vec<Model> = Project::find().all(db).await?;
        let mut result: Vec<Self> = vec![];
        for project in &projects {
            result.push(Self::find_by_id(db, project.id).await?);
        }
        Ok(result)
    }

    /// Save a project: insert/update, manage photos, fabrics, and patterns.
    pub async fn save_project(self, db: &DbConn, app: &AppHandle) -> Result<Self, MyError> {
        let active_model: project::ActiveModel = self.clone().into();
        log::debug!("save project with active_model: {:?}", active_model);

        let saved_project = if active_model.id == NotSet {
            active_model.insert(db).await?
        } else {
            active_model.update(db).await?
        };
        let final_id = saved_project.id;

        // Handle multiple photos: save all new file_data
        let mut new_photo_paths: Vec<String> = vec![];
        for file_data in self.clone().file_data {
            let file = create_file(FileUseCase::Project, &file_data, db, app).await?;
            // Link file to project: set project_id on the file record
            let mut file_active: file::ActiveModel = file.into();
            file_active.project_id = Set(Some(final_id));
            // First photo is main, rest are not
            file_active.is_main = Set(new_photo_paths.is_empty());
            let saved_file = file_active.update(db).await?;
            new_photo_paths.push(saved_file.path);
        }

        // Remove files that are in the DB but no longer referenced in foto_paths
        // Only do this when foto_paths was explicitly provided (not default empty)
        if self.id >= 0 && !self.foto_paths.is_empty() || !new_photo_paths.is_empty() {
            let db_files: Vec<file::Model> = File::find()
                .filter(file::Column::ProjectId.eq(final_id))
                .all(db)
                .await?;
            // Collect all paths that should be kept
            let mut keep_paths: Vec<String> = self.foto_paths.clone();
            keep_paths.extend(new_photo_paths);
            
            for db_file in &db_files {
                if !keep_paths.contains(&db_file.path) {
                    // Remove from disk
                    let path = std::path::Path::new(&db_file.path);
                    if path.exists() {
                        std::fs::remove_file(path)?;
                    }
                    // Delete DB record using Entity::delete (ActiveModelTrait Method in scope)
                    let file_active: file::ActiveModel = db_file.clone().into();
                    file::Entity::delete(file_active).exec(db).await?;
                    log::debug!("save_project: deleted orphaned file {}", db_file.path);
                }
            }
        }

        // Sync fabrics (fabric_x_project)
        if self.id >= 0 {
            let current_relations = FabricXProject::find()
                .filter(fabric_x_project::Column::ProjectId.eq(self.id))
                .all(db)
                .await?;
            let to_delete: Vec<i32> = current_relations
                .iter()
                .filter_map(|f| {
                    if !self.fabrics.iter().any(|nf| nf.fabric_id == f.fabric_id) {
                        Some(f.fabric_id)
                    } else {
                        None
                    }
                })
                .collect();
            if !to_delete.is_empty() {
                FabricXProject::delete_many()
                    .filter(fabric_x_project::Column::ProjectId.eq(self.id))
                    .filter(fabric_x_project::Column::FabricId.is_in(to_delete))
                    .exec(db)
                    .await?;
            }
        }
        for f in &self.fabrics {
            let model = fabric_x_project::ActiveModel {
                fabric_id: Set(f.fabric_id),
                project_id: Set(final_id),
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
        if self.id >= 0 {
            let current_patterns = PatternXProject::find()
                .filter(pattern_x_project::Column::ProjectId.eq(self.id))
                .all(db)
                .await?;
            let to_delete_patterns: Vec<i32> = current_patterns
                .iter()
                .filter_map(|p| {
                    if !self.patterns.contains(&p.pattern_id) {
                        Some(p.pattern_id)
                    } else {
                        None
                    }
                })
                .collect();
            if !to_delete_patterns.is_empty() {
                PatternXProject::delete_many()
                    .filter(pattern_x_project::Column::ProjectId.eq(self.id))
                    .filter(pattern_x_project::Column::PatternId.is_in(to_delete_patterns))
                    .exec(db)
                    .await?;
            }
        }
        for &pattern_id in &self.patterns {
            let model = pattern_x_project::ActiveModel {
                pattern_id: Set(pattern_id),
                project_id: Set(final_id),
            };
            PatternXProject::insert(model)
                .on_conflict(
                    OnConflict::columns([
                        pattern_x_project::Column::ProjectId,
                        pattern_x_project::Column::PatternId,
                    ])
                    .do_nothing()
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

    /// Test that a ProjectDTO with a single base64-encoded file in `file_data`
    /// deserializes correctly into a `Vec<Vec<u8>>`.
    ///
    /// The frontend sends `fileData: ["base64string"]`, and the backend must
    /// decode each base64 string into raw bytes via `serde_with::base64::Base64`.
    #[test]
    fn test_project_dto_deserialize_single_file_data() {
        // Arrange: a valid base64-encoded string ("hello" in base64)
        let base64_hello = "aGVsbG8=";
        let json = format!(
            r#"{{
                "id": 1,
                "name": "Test Project",
                "size": 42,
                "fabrics": [],
                "patterns": [],
                "fotoPaths": [],
                "fileData": ["{}"],
                "totalCosts": null,
                "fabricCosts": []
            }}"#,
            base64_hello
        );

        // Act
        let project: ProjectDTO = serde_json::from_str(&json)
            .expect("ProjectDTO should deserialize from valid JSON");

        // Assert
        assert_eq!(project.id, 1);
        assert_eq!(project.name, "Test Project");
        assert_eq!(project.size, Some(42));
        assert_eq!(project.file_data.len(), 1);
        // "hello" in bytes
        assert_eq!(project.file_data[0], vec![104, 101, 108, 108, 111]);
    }

    /// Test that a ProjectDTO with multiple base64-encoded files in `file_data`
    /// deserializes correctly.
    #[test]
    fn test_project_dto_deserialize_multiple_file_data() {
        // Arrange: two base64 strings ("foo" and "bar")
        let base64_foo = "Zm9v";   // "foo" in base64
        let base64_bar = "YmFy";   // "bar" in base64
        let json = format!(
            r#"{{
                "id": -1,
                "name": "Multi Photo Project",
                "size": null,
                "fabrics": [],
                "patterns": [],
                "fotoPaths": [],
                "fileData": ["{}", "{}"],
                "totalCosts": null,
                "fabricCosts": []
            }}"#,
            base64_foo, base64_bar
        );

        // Act
        let project: ProjectDTO = serde_json::from_str(&json)
            .expect("ProjectDTO should deserialize with multiple fileData entries");

        // Assert
        assert_eq!(project.id, -1);
        assert_eq!(project.file_data.len(), 2);
        // "foo" in bytes
        assert_eq!(project.file_data[0], vec![102, 111, 111]);
        // "bar" in bytes
        assert_eq!(project.file_data[1], vec![98, 97, 114]);
    }

    /// Test that a ProjectDTO with empty `fileData` works correctly.
    #[test]
    fn test_project_dto_empty_file_data() {
        // Arrange
        let json = r#"{
            "id": 0,
            "name": "No Photos",
            "size": null,
            "fabrics": [],
            "patterns": [],
            "fotoPaths": [],
            "fileData": [],
            "totalCosts": null,
            "fabricCosts": []
        }"#;

        // Act
        let project: ProjectDTO = serde_json::from_str(&json)
            .expect("ProjectDTO should deserialize with empty fileData array");

        // Assert
        assert!(project.file_data.is_empty());
    }

    /// Test that a ProjectDTO with missing `fileData` defaults to empty vec.
    #[test]
    fn test_project_dto_missing_file_data_defaults_to_empty() {
        // Arrange: JSON without fileData field
        let json = r#"{
            "id": 5,
            "name": "Default Test",
            "size": null,
            "fabrics": [],
            "patterns": [],
            "fotoPaths": [],
            "totalCosts": null,
            "fabricCosts": []
        }"#;

        // Act
        let project: ProjectDTO = serde_json::from_str(&json)
            .expect("ProjectDTO should deserialize without fileData");

        // Assert
        assert!(project.file_data.is_empty(), "file_data should default to empty Vec");
    }

    /// Test roundtrip: serialize a ProjectDTO with file_data and verify it
    /// comes back as base64 strings in JSON.
    #[test]
    fn test_project_dto_roundtrip_file_data() {
        // Arrange
        let project = ProjectDTO {
            id: 10,
            name: "Roundtrip".to_string(),
            size: Some(100),
            fabrics: vec![],
            patterns: vec![],
            foto_paths: vec![],
            file_data: vec![
                // "test" in bytes
                vec![116, 101, 115, 116],
            ],
            total_costs: None,
            fabric_costs: vec![],
        };

        // Act: serialize to JSON
        let json = serde_json::to_string(&project)
            .expect("ProjectDTO should serialize");
        // The file_data should appear as a base64-encoded string in JSON
        assert!(
            json.contains("\"fileData\":[\"dGVzdA==\"]"),
            "Expected base64-encoded 'dGVzdA==' in serialized JSON, got: {}",
            json
        );

        // Act: deserialize back
        let deserialized: ProjectDTO = serde_json::from_str(&json)
            .expect("ProjectDTO should deserialize roundtrip");

        // Assert
        assert_eq!(deserialized.id, 10);
        assert_eq!(deserialized.file_data.len(), 1);
        assert_eq!(deserialized.file_data[0], vec![116, 101, 115, 116]);
    }
}
