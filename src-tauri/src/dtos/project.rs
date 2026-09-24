//! Data Transfer Object for Project entities.
//!
//! Handles database operations for projects including:
//! - CRUD operations
//! - File (photo) management via the unified `file` table
//! - Fabric assignments via `fabric_x_project` junction

use crate::entities::prelude::{FabricXProject, File, Project};
use crate::entities::{fabric_x_project, file, project, project::{ActiveModel, Model}};
use itertools::izip;
use migration::OnConflict;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, LoaderTrait, QueryFilter,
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

#[serde_as]
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Copy)]
#[serde(rename_all = "camelCase")]
pub struct FabricsArrayWithLength {
    pub fabric_id: i32,
    #[serde_as(as = "PickFirst<(_, NoneAsEmptyString)>")]
    #[serde(default)]
    pub length: Option<f32>,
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
    #[serde_as(as = "PickFirst<(_, NoneAsEmptyString)>")]
    #[serde(default)]
    pub file_id: Option<i32>,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub foto_path: Option<String>,
    #[sea_orm(skip)]
    #[serde_as(as = "Option<Base64>")]
    #[serde(default)]
    pub file_data: Option<Vec<u8>>,
}

impl From<ProjectDTO> for ActiveModel {
    fn from(value: ProjectDTO) -> Self {
        Self {
            id: if value.id < 0 { NotSet } else { Set(value.id) },
            name: Set(value.name),
            size: Set(value.size),
            file_id: Set(value.file_id),
        }
    }
}

impl From<Model> for ProjectDTO {
    fn from(value: Model) -> Self {
        Self {
            id: value.id,
            name: value.name,
            size: value.size,
            file_id: value.file_id,
            ..Default::default()
        }
    }
}

impl ProjectDTO {
    /// Find a project by ID, including its associated file path and fabric assignments.
    pub async fn find_by_id(db: &DbConn, id: i32) -> Result<Self, MyError> {
        let mut project_base = Project::find_by_id(id)
            .into_model::<ProjectDTO>()
            .one(db)
            .await?
            .ok_or_else(|| MyError::Validation("project not found".into()))?;
        if let Some(file_id) = project_base.file_id {
            let project_file: Option<file::Model> = File::find()
                .filter(file::Column::Id.eq(file_id))
                .one(db)
                .await?;
            if let Some(foto) = project_file {
                project_base.foto_path = Some(foto.path);
            }
        }
        let relations: Vec<fabric_x_project::Model> = FabricXProject::find()
            .filter(fabric_x_project::Column::ProjectId.eq(project_base.id))
            .all(db)
            .await?;
        let fabrics: Vec<FabricsArrayWithLength> = relations
            .into_iter()
            .map(|rel| FabricsArrayWithLength {
                fabric_id: rel.fabric_id,
                length: rel.fabric_length,
            })
            .collect();
        project_base.fabrics = fabrics;
        Ok(project_base)
    }

    /// Find all projects with their associated file paths and fabric assignments.
    pub async fn find_all(db: &DbConn) -> Result<Vec<Self>, MyError> {
        let projects: Vec<Model> = Project::find().all(db).await?;
        let project_files: Vec<Option<file::Model>> = projects.load_one(File, db).await?;
        let fabrics_x_projects: Vec<Vec<fabric_x_project::Model>> = projects.load_many(FabricXProject, db).await?;
        let mut result: Vec<Self> = vec![];
        for (project, file_opt, fxp) in izip!(&projects, &project_files, &fabrics_x_projects) {
            let mut project_dto = ProjectDTO::from(project.clone());
            if let Some(file_opt) = file_opt {
                project_dto.foto_path = Some(file_opt.path.clone());
            }
            project_dto.fabrics = fxp
                .iter()
                .map(|rel| FabricsArrayWithLength {
                    fabric_id: rel.fabric_id,
                    length: rel.fabric_length,
                })
                .collect();
            result.push(project_dto);
        }
        Ok(result)
    }

    // TODO: handle multiple fotos:
    // Need to set main foto and other fotos
    pub async fn save_project(self, db: &DbConn, app: &AppHandle) -> Result<Self, MyError> {
        let mut active_model: project::ActiveModel = self.clone().into();
        if let Some(file_data) = self.clone().file_data {
            let file = create_file(FileUseCase::Project, &file_data, db, app).await?;
            active_model.file_id = Set(Some(file.id));
        }
        log::debug!("save project with active_model: {:?}", active_model);
        let saved_project = if active_model.id == NotSet {
            active_model.insert(db).await?
        } else {
            active_model.update(db).await?
        };
        log::debug!("saved_project: {:?}", saved_project);
        let final_id = saved_project.id;
        if self.id >= 0 {
            let current_relations = FabricXProject::find()
                .filter(fabric_x_project::Column::ProjectId.eq(self.id))
                .all(db)
                .await?;
            let to_delete_relations: Vec<i32> = current_relations
                .iter()
                .filter_map(|f| {
                    if !self
                        .clone()
                        .fabrics
                        .into_iter()
                        .map(|_f| _f.fabric_id)
                        .collect::<Vec<i32>>()
                        .contains(&f.fabric_id)
                    {
                        Some(f.fabric_id)
                    } else {
                        None
                    }
                })
                .collect();
            if !to_delete_relations.is_empty() {
                FabricXProject::delete_many()
                    .filter(fabric_x_project::Column::ProjectId.eq(self.id))
                    .filter(
                        fabric_x_project::Column::FabricId
                            .is_in(to_delete_relations),
                    )
                    .exec(db)
                    .await?;
            }
        }

        for f in self.fabrics {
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
        ProjectDTO::find_by_id(db, final_id).await
    }
}
