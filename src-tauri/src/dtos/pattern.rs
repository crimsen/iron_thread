//! Data Transfer Object for Pattern entities.
//!
//! Handles database operations for sewing patterns including:
//! - CRUD operations
//! - PDF file management via the unified `file` table
//! - Project assignments via `pattern_x_project` junction

use std::fs;

use migration::OnConflict;
use itertools::izip;
use sea_orm::{
    ActiveValue::{NotSet, Set},
    DbConn, EntityTrait, FromQueryResult, LoaderTrait, QueryFilter,
};
use sea_orm::{ActiveModelTrait, ColumnTrait, ModelTrait};
use serde::{Deserialize, Serialize};
use serde_with::base64::Base64;
use serde_with::{serde_as, DefaultOnError, NoneAsEmptyString, PickFirst};
use tauri::AppHandle;

use crate::entities::{
    file, pattern, pattern_x_project,
    prelude::{File, Pattern, PatternXProject, Project},
};
use crate::{
    entities::pattern::{ActiveModel, Model},
    error::MyError,
    utils::fotos::{create_file, FileUseCase},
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
    #[serde_as(as = "Option<Base64>")]
    #[serde(default)]
    pub file_data: Option<Vec<u8>>,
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
        let mut pattern_base = Pattern::find_by_id(id)
            .into_model::<PatternDTO>()
            .one(db)
            .await?
            .ok_or_else(|| MyError::Validation("pattern not found".into()))?;

        // Load associated PDF files
        let files: Vec<file::Model> = File::find()
            .filter(file::Column::PatternId.eq(pattern_base.id))
            .all(db)
            .await?;
        pattern_base.file_paths = files.into_iter().map(|f| f.path).collect();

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

    /// Find all patterns with their file paths and project assignments.
    pub async fn find_all(db: &DbConn) -> Result<Vec<Self>, MyError> {
        let patterns: Vec<Model> = Pattern::find().all(db).await?;
        let pattern_files: Vec<Vec<file::Model>> =
            patterns.load_many(File, db).await?;
        let pattern_projects: Vec<Vec<pattern_x_project::Model>> =
            patterns.load_many(PatternXProject, db).await?;

        let mut result: Vec<Self> = vec![];
        for (pattern, files, projects) in
            itertools::izip!(&patterns, &pattern_files, &pattern_projects)
        {
            let mut dto = PatternDTO::from(pattern.clone());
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

    /// Save a pattern, handling PDF upload and project assignments.
    pub async fn save(
        self,
        db: &DbConn,
        app: &AppHandle,
    ) -> Result<Self, MyError> {
        let mut active_model: pattern::ActiveModel = self.clone().into();
        
        // Handle PDF file upload
        if let Some(file_data) = self.clone().file_data {
            let file_model =
                create_file(FileUseCase::Pattern, &file_data, db, app).await?;
            // Set pattern_id after insert to associate with pattern
            let mut file_active: file::ActiveModel = file_model.into();
            // Store the file - we'll link it to the pattern after we have the pattern ID
        }
        
        let saved_model = if active_model.id == NotSet {
            active_model.insert(db).await?
        } else {
            active_model.update(db).await?
        };
        let final_id = saved_model.id;

        // Handle PDF file - now we know the pattern ID
        if let Some(file_data) = self.clone().file_data {
            let file_model =
                create_file(FileUseCase::Pattern, &file_data, db, app).await?;
            let mut file_active: file::ActiveModel = file_model.into();
            file_active.pattern_id = Set(Some(final_id));
            file_active.update(db).await?;
        }

        // Sync project assignments if updating existing pattern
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

        // Insert/update project assignments
        for p in self.projects {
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

        PatternDTO::find_by_id(db, final_id).await
    }
}
