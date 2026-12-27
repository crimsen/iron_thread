//! Data Transfer Object for Fabric entities.
//!
//! Handles database operations for fabrics including:
//! - CRUD operations
//! - File (photo) management via the unified `file` table
//! - Project assignment via `fabric_x_project` junction

use migration::OnConflict;
use sea_orm::{
    prelude::Date,
    ActiveValue::{NotSet, Set},
    DbConn, EntityTrait, FromQueryResult, LoaderTrait, QueryFilter,
};
use sea_orm::{ActiveModelTrait, ColumnTrait};
use serde::{Deserialize, Serialize};
use serde_with::{serde_as, DefaultOnError, NoneAsEmptyString, PickFirst};

use tauri::AppHandle;

use crate::entities::{
    fabric_x_project, file,
    prelude::{Fabric, FabricXProject, File},
};
use crate::{
    entities::fabric,
    utils::fotos::{
        create_file_record, create_image_preview, remove_file_from_disk,
        resolve_path,
    },
};
use crate::{
    entities::fabric::{ActiveModel, Model},
    error::MyError,
};
use itertools::izip;

#[serde_as]
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectArrayWithLength {
    pub project_id: String,
    #[serde_as(as = "PickFirst<(_, NoneAsEmptyString)>")]
    #[serde(default)]
    pub length: Option<f32>,
}

#[serde_as]
#[derive(Debug, Deserialize, Serialize, Clone, FromQueryResult, Default)]
#[serde(rename_all = "camelCase")]
pub struct FabricDTO {
    pub id: String,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub name: Option<String>,
    #[serde_as(as = "PickFirst<(_,NoneAsEmptyString)>")]
    #[serde(default)]
    pub length: Option<f32>,
    #[serde_as(as = "PickFirst<(_,NoneAsEmptyString)>")]
    #[serde(default)]
    pub width: Option<f32>,
    #[serde_as(as = "PickFirst<(_,NoneAsEmptyString)>")]
    #[serde(default)]
    pub costs: Option<f32>,
    /// Total amount paid for the fabric (currency).
    #[serde_as(as = "PickFirst<(_,NoneAsEmptyString)>")]
    #[serde(default)]
    pub total_costs: Option<f32>,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    #[sea_orm(skip)]
    pub foto_path: Option<String>,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub producer: Option<String>,
    #[serde_as(as = "PickFirst<(_,NoneAsEmptyString)>")]
    #[serde(default)]
    pub kind_of_fabric_id: Option<String>,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub date_of_purchase: Option<Date>,
    /// Soft-deleted (hidden) because the fabric is still used by a project.
    #[serde(default)]
    pub hidden: bool,
    #[sea_orm(skip)]
    #[serde_as(as = "DefaultOnError")]
    #[serde(default)]
    pub projects: Vec<ProjectArrayWithLength>,
    /// Path of the (downscaled) preview used for fast display.
    #[sea_orm(skip)]
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub foto_preview_path: Option<String>,
    /// Path of a newly uploaded photo (already written to disk by the frontend).
    #[sea_orm(skip)]
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub new_foto_path: Option<String>,
}

impl From<FabricDTO> for ActiveModel {
    fn from(value: FabricDTO) -> Self {
        Self {
            id: if value.id.is_empty() {
                NotSet
            } else {
                Set(value.id)
            },
            name: Set(value.name),
            length: Set(value.length),
            width: Set(value.width),
            costs: Set(value.costs),
            total_costs: Set(value.total_costs),
            producer: Set(value.producer),
            kind_of_fabric_id: Set(value
                .kind_of_fabric_id
                .filter(|s| !s.is_empty())),
            date_of_purchase: Set(value.date_of_purchase),
            hidden: Set(value.hidden),
        }
    }
}

impl From<Model> for FabricDTO {
    fn from(value: Model) -> Self {
        Self {
            id: value.id,
            name: value.name,
            length: value.length,
            width: value.width,
            costs: value.costs,
            total_costs: value.total_costs,
            producer: value.producer,
            kind_of_fabric_id: value.kind_of_fabric_id,
            date_of_purchase: value.date_of_purchase,
            hidden: value.hidden,
            ..Default::default()
        }
    }
}

impl FabricDTO {
    /// Find a fabric by ID, including its associated file path and project assignments.
    pub async fn find_by_id(db: &DbConn, id: String) -> Result<Self, MyError> {
        // Verwende manuelle Konvertierung (From<Model>) statt into_model::<FabricDTO>(),
        // da FabricDTO Nicht-DB-Felder wie foto_path, projects und file_data enthält
        // und die fabric-Tabelle keine Spalte "foto_path" besitzt.
        let model: Model = Fabric::find_by_id(id)
            .one(db)
            .await?
            .ok_or_else(|| MyError::Validation("fabric not found".into()))?;
        let mut fabric_base = FabricDTO::from(model);
        let fabric_file: Option<file::Model> = File::find()
            .filter(file::Column::FabricId.eq(fabric_base.id.clone()))
            .one(db)
            .await?;
        if let Some(fabric_file) = fabric_file {
            fabric_base.foto_preview_path = Some(
                fabric_file
                    .preview_path
                    .clone()
                    .unwrap_or_else(|| fabric_file.path.clone()),
            );
            fabric_base.foto_path = Some(fabric_file.path);
        }
        let projects = FabricXProject::find()
            .filter(
                fabric_x_project::Column::FabricId.eq(fabric_base.id.clone()),
            )
            .all(db)
            .await?;
        fabric_base.projects = projects
            .into_iter()
            .map(|rel| ProjectArrayWithLength {
                project_id: rel.project_id,
                length: rel.fabric_length,
            })
            .collect();
        Ok(fabric_base)
    }

    /// Resolve the stored (relative) photo paths to absolute paths for the frontend.
    pub fn resolve_paths(&mut self, app: &AppHandle) {
        if let Some(p) = &self.foto_path {
            self.foto_path = Some(resolve_path(app, p));
        }
        if let Some(p) = &self.foto_preview_path {
            self.foto_preview_path = Some(resolve_path(app, p));
        }
    }

    /// Find all visible fabrics (hidden = false).
    pub async fn find_all(db: &DbConn) -> Result<Vec<Self>, MyError> {
        Self::find_by_hidden(db, false).await
    }

    /// Find all hidden (soft-deleted) fabrics.
    pub async fn find_all_hidden(db: &DbConn) -> Result<Vec<Self>, MyError> {
        Self::find_by_hidden(db, true).await
    }

    /// Find all fabrics with the given hidden flag, including file paths and projects.
    async fn find_by_hidden(
        db: &DbConn,
        hidden: bool,
    ) -> Result<Vec<Self>, MyError> {
        let fabrics: Vec<Model> = Fabric::find()
            .filter(fabric::Column::Hidden.eq(hidden))
            .all(db)
            .await?;
        let fabric_files: Vec<Vec<file::Model>> =
            fabrics.load_many(File, db).await?;
        let fabric_x_projects: Vec<Vec<fabric_x_project::Model>> =
            fabrics.load_many(FabricXProject, db).await?;
        let mut result: Vec<Self> = vec![];
        for (fabric, files, _fabric_x_project) in
            izip!(&fabrics, &fabric_files, &fabric_x_projects)
        {
            let mut fabric: FabricDTO = FabricDTO::from(fabric.clone());
            fabric.foto_path = files.first().map(|f| f.path.clone());
            fabric.foto_preview_path = files.first().map(|f| {
                f.preview_path.clone().unwrap_or_else(|| f.path.clone())
            });
            fabric.projects = _fabric_x_project
                .iter()
                .map(|project| ProjectArrayWithLength {
                    project_id: project.project_id.clone(),
                    length: project.fabric_length,
                })
                .collect();
            result.push(fabric);
        }
        Ok(result)
    }

    /// Save a fabric, handling file upload and project assignments.
    pub async fn save(
        mut self,
        db: &DbConn,
        app: &AppHandle,
    ) -> Result<Self, MyError> {
        // Preis pro Meter aus dem insgesamt bezahlten Betrag ableiten.
        if let (Some(total), Some(length)) = (self.total_costs, self.length) {
            if length > 0.0 {
                self.costs = Some(total / length);
            }
        }
        let mut active_model: fabric::ActiveModel = self.clone().into();
        let is_new = active_model.id == NotSet;
        if is_new {
            active_model.id = Set(crate::utils::new_uuid());
        }
        let saved_model = if is_new {
            active_model.insert(db).await?
        } else {
            active_model.update(db).await?
        };
        let final_id = saved_model.id;
        // Photo handling: a new upload replaces any existing photo of this fabric.
        if let Some(new_path) = self.new_foto_path.clone() {
            let preview = create_image_preview(&new_path);

            // Remove previously linked photo file(s) from disk and DB.
            let existing: Vec<file::Model> = File::find()
                .filter(file::Column::FabricId.eq(Some(final_id.clone())))
                .all(db)
                .await?;
            for old in &existing {
                remove_file_from_disk(&resolve_path(app, &old.path));
                if let Some(old_preview) = &old.preview_path {
                    remove_file_from_disk(&resolve_path(app, old_preview));
                }
                let old_active: file::ActiveModel = old.clone().into();
                file::Entity::delete(old_active).exec(db).await?;
            }

            // Register the new original + preview and link it to the fabric.
            let file_model =
                create_file_record(&new_path, preview.as_deref(), db, app)
                    .await?;
            let mut file_active: file::ActiveModel = file_model.into();
            file_active.fabric_id = Set(Some(final_id.clone()));
            file_active.is_main = Set(true);
            file_active.update(db).await?;
        }
        if !self.id.is_empty() {
            let current_relations = FabricXProject::find()
                .filter(fabric_x_project::Column::FabricId.eq(self.id.clone()))
                .all(db)
                .await?;
            let to_delete_relations: Vec<String> = current_relations
                .iter()
                .filter_map(|f| {
                    if !self
                        .clone()
                        .projects
                        .into_iter()
                        .map(|_f| _f.project_id)
                        .collect::<Vec<String>>()
                        .contains(&f.project_id)
                    {
                        Some(f.project_id.clone())
                    } else {
                        None
                    }
                })
                .collect();
            if !to_delete_relations.is_empty() {
                FabricXProject::delete_many()
                    .filter(
                        fabric_x_project::Column::FabricId.eq(self.id.clone()),
                    )
                    .filter(
                        fabric_x_project::Column::ProjectId
                            .is_in(to_delete_relations),
                    )
                    .exec(db)
                    .await?;
            }
        }

        for p in self.projects {
            let model = fabric_x_project::ActiveModel {
                fabric_id: Set(final_id.clone()),
                project_id: Set(p.project_id),
                fabric_length: Set(p.length),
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

        FabricDTO::find_by_id(db, final_id).await
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Testet, dass ein FabricDTO mit allen Feldern korrekt serialisiert und deserialisiert wird.
    /// Stellt sicher, dass `serde`-Attribute wie `rename_all = "camelCase"` und
    /// `NoneAsEmptyString` korrekt funktionieren.
    #[test]
    fn test_fabric_dto_roundtrip() {
        let dto = FabricDTO {
            id: "1".to_string(),
            name: Some(String::from("Test Fabric")),
            length: Some(5.0),
            width: Some(1.5),
            costs: Some(12.99),
            total_costs: Some(25.0),
            foto_path: Some(String::from("/path/to/foto.png")),
            producer: Some(String::from("TestProducer")),
            kind_of_fabric_id: Some("1".to_string()),
            date_of_purchase: None,
            hidden: false,
            projects: vec![ProjectArrayWithLength {
                project_id: "10".to_string(),
                length: Some(2.5),
            }],
            new_foto_path: None,
            foto_preview_path: None,
        };

        // Serialize to JSON
        let json = serde_json::to_string(&dto).expect("serialize");
        // Prüfe camelCase-Konvention (Rust `foto_path` → JSON `fotoPath`)
        assert!(json.contains("\"fotoPath\""));
        assert!(json.contains("\"kindOfFabricId\""));
        assert!(json.contains("\"projectId\""));
        assert!(json.contains("\"Test Fabric\""));
        assert!(json.contains("\"TestProducer\""));

        // Deserialize back
        let deserialized: FabricDTO =
            serde_json::from_str(&json).expect("deserialize");
        assert_eq!(deserialized.id, dto.id);
        assert_eq!(deserialized.name, dto.name);
        assert_eq!(deserialized.length, dto.length);
        assert_eq!(deserialized.width, dto.width);
        assert_eq!(deserialized.costs, dto.costs);
        assert_eq!(deserialized.foto_path, dto.foto_path);
        assert_eq!(deserialized.producer, dto.producer);
        assert_eq!(deserialized.kind_of_fabric_id, dto.kind_of_fabric_id);
        assert_eq!(deserialized.projects.len(), 1);
        assert_eq!(deserialized.projects[0].project_id, "10");
        assert_eq!(deserialized.projects[0].length, Some(2.5));
    }

    /// Testet, dass ein FabricDTO mit leeren/Null-Feldern korrekt serialisiert wird.
    #[test]
    fn test_fabric_dto_empty_fields() {
        let dto = FabricDTO {
            id: String::new(),
            name: None,
            length: None,
            width: None,
            costs: None,
            total_costs: None,
            foto_path: None,
            producer: None,
            kind_of_fabric_id: None,
            date_of_purchase: None,
            hidden: false,
            projects: vec![],
            new_foto_path: None,
            foto_preview_path: None,
        };

        let json = serde_json::to_string(&dto).expect("serialize");
        assert!(json.contains("\"name\":\"\""));
        assert!(json.contains("\"length\":null"));
        assert!(json.contains("\"fotoPath\":\"\""));
        assert!(json.contains("\"producer\":\""));

        let deserialized: FabricDTO =
            serde_json::from_str(&json).expect("deserialize");
        assert!(deserialized.name.is_none());
        assert!(deserialized.length.is_none());
        assert!(deserialized.foto_path.is_none());
        assert!(deserialized.projects.is_empty());
    }

    /// Testet die Konvertierung von Fabric::Model zu FabricDTO (From<Model>).
    #[test]
    fn test_from_model_conversion() {
        let model = Model {
            id: "42".to_string(),
            name: Some(String::from("Model Fabric")),
            length: Some(3.5),
            width: Some(1.2),
            costs: Some(9.99),
            total_costs: Some(34.97),
            producer: Some(String::from("ModelProducer")),
            kind_of_fabric_id: Some("2".to_string()),
            date_of_purchase: None,
            hidden: false,
        };

        let dto = FabricDTO::from(model);

        assert_eq!(dto.id, "42");
        assert_eq!(dto.name.as_deref(), Some("Model Fabric"));
        // LENGTH muss korrekt übernommen werden (war vor dem Fix nicht der Fall!)
        assert_eq!(dto.length, Some(3.5));
        assert_eq!(dto.width, Some(1.2));
        assert_eq!(dto.costs, Some(9.99));
        assert_eq!(dto.producer.as_deref(), Some("ModelProducer"));
        assert_eq!(dto.kind_of_fabric_id, Some("2".to_string()));
        assert!(dto.foto_path.is_none());
        assert!(dto.projects.is_empty());
    }

    /// Testet die Konvertierung von FabricDTO zu ActiveModel.
    #[test]
    fn test_to_active_model_conversion() {
        let dto_new = FabricDTO {
            id: String::new(),
            name: Some(String::from("New Fabric")),
            length: Some(2.0),
            ..Default::default()
        };
        let active_new: fabric::ActiveModel = dto_new.into();
        let is_not_set = matches!(active_new.id, sea_orm::ActiveValue::NotSet);
        assert!(is_not_set, "leere id sollte NotSet sein");

        let existing_id = "01930000-0000-7000-8000-000000000005".to_string();
        let dto_existing = FabricDTO {
            id: existing_id.clone(),
            name: Some(String::from("Existing Fabric")),
            length: Some(3.0),
            ..Default::default()
        };
        let active_existing: fabric::ActiveModel = dto_existing.into();
        if let sea_orm::ActiveValue::Set(v) = active_existing.id {
            assert_eq!(v, existing_id, "gesetzte id sollte Set(...) sein");
        } else {
            panic!("ActiveValue sollte Set(...) sein");
        }
    }

    /// Testet die JSON-Serialisierung von `foto_path` mit `#[sea_orm(skip)]`.
    #[test]
    fn test_foto_path_serialization() {
        let dto = FabricDTO {
            id: "1".to_string(),
            foto_path: Some(String::from("/data/iron-thread/fabric/abc.png")),
            ..Default::default()
        };

        let json = serde_json::to_string(&dto).expect("serialize");
        assert!(
            json.contains("\"fotoPath\":\"/data/iron-thread/fabric/abc.png\"")
        );

        let dto_no_foto = FabricDTO {
            id: "2".to_string(),
            foto_path: None,
            ..Default::default()
        };
        let json_no_foto =
            serde_json::to_string(&dto_no_foto).expect("serialize");
        assert!(json_no_foto.contains("\"fotoPath\":\"\""));

        let dto_empty = FabricDTO {
            id: "3".to_string(),
            foto_path: Some(String::new()),
            ..Default::default()
        };
        let json_empty = serde_json::to_string(&dto_empty).expect("serialize");
        assert!(json_empty.contains("\"fotoPath\":\"\""));
    }
}
