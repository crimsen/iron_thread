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
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    TransactionTrait,
};
use sea_orm::{
    ActiveValue::{NotSet, Set},
    DbConn, FromQueryResult,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_with::{serde_as, DefaultOnError, NoneAsEmptyString, PickFirst};
use tauri::AppHandle;

use crate::{
    error::MyError,
    utils::fotos::{
        create_image_preview, relativize_path, remove_file_from_disk,
        resolve_path,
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
    pub length: Option<f64>,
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
    pub price_per_unit: Option<f64>,
    /// How much was used (from fabric_x_project)
    pub length_used: Option<f64>,
    /// Calculated: price_per_unit * length_used
    pub cost: Option<f64>,
}

/// A pattern linked to a project, with the size chosen for that pattern.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PatternForProject {
    pub pattern_id: String,
    pub size: Option<String>,
}

fn deserialize_optional_id<'de, D>(
    deserializer: D,
) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<String>::deserialize(deserializer)?;
    Ok(value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty()))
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
    #[serde(default, deserialize_with = "deserialize_optional_id")]
    pub person_id: Option<String>,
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
    pub total_costs: Option<f64>,
    #[sea_orm(skip)]
    #[serde(default)]
    pub fabric_costs: Vec<FabricCostDTO>,
    /// Folder assignment (set/cleared via the move path, not the form save).
    #[serde(default)]
    pub folder_id: Option<String>,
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
            person_id: Set(value.person_id.filter(|s| !s.trim().is_empty())),
            folder_id: NotSet,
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
            person_id: value.person_id,
            folder_id: value.folder_id,
            ..Default::default()
        }
    }
}

impl ProjectDTO {
    /// Calculate cost for a single fabric based on price and used length.
    fn calculate_fabric_cost(
        fabric_model: &fabric::Model,
        used_length: Option<f64>,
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
        let mut total: f64 = 0.0;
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
    ///
    /// Läuft in einer Transaktion (Datenänderung + Sync-Aufzeichnung atomar). Der
    /// Dateisystem-/Pfadteil bleibt hier; der DB-Kern {@link apply_project} ist
    /// AppHandle-frei und in-memory testbar.
    pub async fn save_project(
        self,
        db: &DbConn,
        app: &AppHandle,
    ) -> Result<Self, MyError> {
        log::debug!("save project");

        let is_new = self.id.is_empty();
        let final_id = if is_new {
            crate::utils::new_uuid()
        } else {
            self.id.clone()
        };

        // Neue Fotos: Vorschau erzeugen und Pfade relativieren (unverändert).
        let new_photos: Vec<(String, Option<String>)> = self
            .new_foto_paths
            .iter()
            .map(|abs| {
                let preview_abs = create_image_preview(abs);
                (
                    relativize_path(app, abs),
                    preview_abs.map(|p| relativize_path(app, &p)),
                )
            })
            .collect();
        let keep_photos: Vec<String> = self
            .foto_paths
            .iter()
            .map(|p| relativize_path(app, p))
            .collect();

        let input = ProjectSave {
            id: final_id.clone(),
            is_new,
            existed: !is_new,
            name: self.name.clone(),
            size: self.size,
            notes: self.notes.clone(),
            person_id: self.person_id.clone(),
            new_photos,
            keep_photos,
            fabrics: self
                .fabrics
                .iter()
                .map(|f| (f.fabric_id.clone(), f.length))
                .collect(),
            patterns: self
                .patterns
                .iter()
                .map(|p| (p.pattern_id.clone(), p.size.clone()))
                .collect(),
        };

        let txn = db.begin().await?;
        let (_saved, to_remove) = apply_project(&txn, input).await?;
        txn.commit().await?;

        // Entfernte Fotos erst nach dem Commit von der Platte löschen.
        for relative in to_remove {
            remove_file_from_disk(&resolve_path(app, &relative));
        }

        ProjectDTO::find_by_id(db, final_id).await
    }
}
/// Eingaben für den AppHandle-freien DB-Teil des Projekt-Speicherns.
///
/// Alle Pfade sind **relativ** zum App-Datenverzeichnis.
pub(crate) struct ProjectSave {
    pub id: String,
    pub is_new: bool,
    pub existed: bool,
    pub name: String,
    pub size: Option<i32>,
    pub notes: Option<String>,
    pub person_id: Option<String>,
    /// (relativer Originalpfad, relativer Vorschaupfad)
    pub new_photos: Vec<(String, Option<String>)>,
    pub keep_photos: Vec<String>,
    /// (fabric_id, Länge)
    pub fabrics: Vec<(String, Option<f64>)>,
    /// (pattern_id, Größe)
    pub patterns: Vec<(String, Option<String>)>,
}

/// Kanonischer Hash der semantischen Felder eines Projekts.
pub(crate) fn project_content_hash(model: &project::Model) -> String {
    let mut value = serde_json::json!({
        "name": model.name,
        "size": model.size,
        "notes": model.notes,
        "personId": model.person_id,
    });
    crate::sync::insert_optional_fields(
        &mut value,
        [("folderId", model.folder_id.as_deref())],
    );
    crate::sync::content_hash(&value)
}

/// DB-Teil des Projekt-Speicherns, AppHandle-frei (in-memory testbar).
///
/// Liefert die **relativen** Pfade der Dateien zurück, die der Aufrufer nach dem
/// Commit von der Platte entfernt.
pub(crate) async fn apply_project<C: ConnectionTrait>(
    db: &C,
    input: ProjectSave,
) -> Result<(project::Model, Vec<String>), MyError> {
    let active = project::ActiveModel {
        id: Set(input.id.clone()),
        name: Set(input.name),
        size: Set(input.size),
        notes: Set(input.notes.filter(|s| !s.trim().is_empty())),
        person_id: Set(input.person_id.filter(|s| !s.trim().is_empty())),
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
        "project",
        &final_id,
        &project_content_hash(&saved),
    )
    .await?;

    // Neue Fotos anlegen; das erste neue ist das Hauptfoto (wie bisher).
    let mut new_photo_paths: Vec<String> = vec![];
    let mut to_remove: Vec<String> = vec![];
    for (index, (rel, preview)) in input.new_photos.into_iter().enumerate() {
        let new_file = file::ActiveModel {
            id: Set(crate::utils::new_uuid()),
            path: Set(rel),
            preview_path: Set(preview),
            display_name: Set(None),
            pattern_id: Set(None),
            fabric_id: Set(None),
            project_id: Set(Some(final_id.clone())),
            person_id: Set(None),
            knowledge_id: Set(None),
            is_main: Set(index == 0),
        };
        let saved_file = new_file.insert(db).await?;
        crate::sync::record_change(
            db,
            "file",
            &saved_file.id,
            &crate::sync::file_content_hash(&saved_file),
        )
        .await?;
        new_photo_paths.push(saved_file.path);
    }

    // Fotos entfernen, die nicht mehr in der Behalten-Liste stehen.
    if input.existed || !new_photo_paths.is_empty() {
        let db_files: Vec<file::Model> = File::find()
            .filter(file::Column::ProjectId.eq(final_id.clone()))
            .all(db)
            .await?;
        let mut keep = input.keep_photos.clone();
        keep.extend(new_photo_paths.iter().cloned());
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

    // Stoff-Verknüpfungen.
    if input.existed {
        let current = FabricXProject::find()
            .filter(fabric_x_project::Column::ProjectId.eq(final_id.clone()))
            .all(db)
            .await?;
        let to_delete: Vec<String> = current
            .iter()
            .filter(|f| !input.fabrics.iter().any(|(id, _)| id == &f.fabric_id))
            .map(|f| f.fabric_id.clone())
            .collect();
        if !to_delete.is_empty() {
            FabricXProject::delete_many()
                .filter(
                    fabric_x_project::Column::ProjectId.eq(final_id.clone()),
                )
                .filter(
                    fabric_x_project::Column::FabricId.is_in(to_delete.clone()),
                )
                .exec(db)
                .await?;
            for fabric_id in &to_delete {
                crate::sync::mark_deleted(
                    db,
                    "fabric_x_project",
                    &format!("{fabric_id}|{final_id}"),
                )
                .await?;
            }
        }
    }
    for (fabric_id, length) in &input.fabrics {
        let model = fabric_x_project::ActiveModel {
            fabric_id: Set(fabric_id.clone()),
            project_id: Set(final_id.clone()),
            fabric_length: Set(*length),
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
        crate::sync::record_change(
            db,
            "fabric_x_project",
            &format!("{fabric_id}|{final_id}"),
            &crate::sync::content_hash(
                &serde_json::json!({ "fabricLength": length }),
            ),
        )
        .await?;
    }

    // Muster-Verknüpfungen.
    if input.existed {
        let current = PatternXProject::find()
            .filter(pattern_x_project::Column::ProjectId.eq(final_id.clone()))
            .all(db)
            .await?;
        let to_delete: Vec<String> = current
            .iter()
            .filter(|p| {
                !input.patterns.iter().any(|(id, _)| id == &p.pattern_id)
            })
            .map(|p| p.pattern_id.clone())
            .collect();
        if !to_delete.is_empty() {
            PatternXProject::delete_many()
                .filter(
                    pattern_x_project::Column::ProjectId.eq(final_id.clone()),
                )
                .filter(
                    pattern_x_project::Column::PatternId
                        .is_in(to_delete.clone()),
                )
                .exec(db)
                .await?;
            for pattern_id in &to_delete {
                crate::sync::mark_deleted(
                    db,
                    "pattern_x_project",
                    &format!("{pattern_id}|{final_id}"),
                )
                .await?;
            }
        }
    }
    for (pattern_id, size) in &input.patterns {
        let model = pattern_x_project::ActiveModel {
            pattern_id: Set(pattern_id.clone()),
            project_id: Set(final_id.clone()),
            size: Set(size.clone()),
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
        crate::sync::record_change(
            db,
            "pattern_x_project",
            &format!("{pattern_id}|{final_id}"),
            &crate::sync::content_hash(&serde_json::json!({ "size": size })),
        )
        .await?;
    }

    Ok((saved, to_remove))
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
            person_id: Some("pe1".to_string()),
            fabrics: vec![],
            patterns: vec![],
            foto_paths: vec!["/orig.jpg".to_string()],
            foto_preview_paths: vec!["/orig.preview.jpg".to_string()],
            new_foto_paths: vec!["/new.jpg".to_string()],
            total_costs: None,
            fabric_costs: vec![],
            folder_id: None,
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
        assert!(json.contains("\"personId\":\"pe1\""), "got: {json}");

        let deserialized: ProjectDTO = serde_json::from_str(&json)
            .expect("ProjectDTO should deserialize roundtrip");
        assert_eq!(deserialized.foto_paths, vec!["/orig.jpg"]);
        assert_eq!(deserialized.foto_preview_paths, vec!["/orig.preview.jpg"]);
        assert_eq!(deserialized.new_foto_paths, vec!["/new.jpg"]);
        assert_eq!(deserialized.person_id.as_deref(), Some("pe1"));
    }

    /// `personId` accepts null/absent/blank as None and plain id strings as Some;
    /// it serializes as a plain string|null (never an empty string).
    #[test]
    fn test_project_dto_person_id_null_absent_blank_and_plain() {
        for json in [
            r#"{ "id": "1", "name": "P", "personId": null }"#,
            r#"{ "id": "1", "name": "P" }"#,
            r#"{ "id": "1", "name": "P", "personId": "" }"#,
            r#"{ "id": "1", "name": "P", "personId": "   " }"#,
        ] {
            let dto: ProjectDTO =
                serde_json::from_str(json).expect("deserialize");
            assert!(dto.person_id.is_none(), "expected None for {json}");
        }
        let dto: ProjectDTO = serde_json::from_str(
            r#"{ "id": "1", "name": "P", "personId": "pe1" }"#,
        )
        .expect("deserialize");
        assert_eq!(dto.person_id.as_deref(), Some("pe1"));

        let none = ProjectDTO {
            id: "1".to_string(),
            name: "P".to_string(),
            ..Default::default()
        };
        let json = serde_json::to_string(&none).expect("serialize");
        assert!(json.contains("\"personId\":null"), "got: {json}");
        assert!(!json.contains("\"personId\":\"\""), "got: {json}");
    }

    /// The project content hash changes when `person_id` changes.
    #[test]
    fn project_content_hash_includes_person_id() {
        let mut model = project::Model {
            id: "p1".to_string(),
            name: "Kleid".to_string(),
            size: None,
            notes: None,
            person_id: None,
            folder_id: None,
        };
        let without = project_content_hash(&model);
        model.person_id = Some("pe1".to_string());
        let with = project_content_hash(&model);
        assert_ne!(without, with);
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

    fn base(id: &str, is_new: bool, existed: bool) -> ProjectSave {
        ProjectSave {
            id: id.to_string(),
            is_new,
            existed,
            name: "Kleid".to_string(),
            size: None,
            notes: None,
            person_id: None,
            new_photos: vec![],
            keep_photos: vec![],
            fabrics: vec![],
            patterns: vec![],
        }
    }

    /// Anlegen mit Foto: Datei-Zeile mit relativem Pfad, Projekt und Foto werden
    /// als Änderung aufgezeichnet.
    #[tokio::test]
    async fn creates_project_with_photo_and_records_changes() {
        let db = setup().await;
        let mut input = base("p1", true, false);
        input.new_photos = vec![(
            "project/x.jpg".to_string(),
            Some("project/x.preview.jpg".to_string()),
        )];
        let (model, to_remove) = apply_project(&db, input).await.unwrap();
        assert_eq!(model.id, "p1");
        assert!(to_remove.is_empty());

        let photo = File::find()
            .filter(file::Column::ProjectId.eq(Some("p1".to_string())))
            .one(&db)
            .await
            .unwrap()
            .expect("photo row");
        assert_eq!(photo.path, "project/x.jpg");
        assert_eq!(
            photo.preview_path.as_deref(),
            Some("project/x.preview.jpg")
        );
        assert!(photo.is_main, "erstes Foto ist das Hauptfoto");
        assert!(!crate::sync::vector_of(&db, "project", "p1")
            .await
            .unwrap()
            .is_empty());
        assert!(!crate::sync::vector_of(&db, "file", &photo.id)
            .await
            .unwrap()
            .is_empty());
    }

    /// Verknüpfungen: anlegen wird aufgezeichnet; entfernte Verknüpfungen bekommen
    /// einen Grabstein.
    #[tokio::test]
    async fn records_links_and_tombstones_removed_ones() {
        let db = setup().await;
        db.execute_unprepared(
            "INSERT INTO fabric (id, name) VALUES ('f1', 'F')",
        )
        .await
        .unwrap();
        db.execute_unprepared(
            "INSERT INTO pattern (id, name) VALUES ('m1', 'M')",
        )
        .await
        .unwrap();

        let mut create = base("p1", true, false);
        create.fabrics = vec![("f1".to_string(), Some(1.0))];
        create.patterns = vec![("m1".to_string(), Some("M".to_string()))];
        apply_project(&db, create).await.unwrap();

        assert!(!crate::sync::vector_of(&db, "fabric_x_project", "f1|p1")
            .await
            .unwrap()
            .is_empty());
        assert!(!crate::sync::vector_of(&db, "pattern_x_project", "m1|p1")
            .await
            .unwrap()
            .is_empty());

        // Beide Verknüpfungen entfernen.
        let mut empty = base("p1", false, true);
        empty.name = "Kleid".to_string();
        apply_project(&db, empty).await.unwrap();

        assert!(FabricXProject::find()
            .filter(fabric_x_project::Column::ProjectId.eq("p1".to_string()))
            .all(&db)
            .await
            .unwrap()
            .is_empty());
        assert!(PatternXProject::find()
            .filter(pattern_x_project::Column::ProjectId.eq("p1".to_string()))
            .all(&db)
            .await
            .unwrap()
            .is_empty());
    }
}
