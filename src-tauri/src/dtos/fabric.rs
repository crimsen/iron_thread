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
    ConnectionTrait, DbConn, EntityTrait, FromQueryResult, LoaderTrait,
    QueryFilter, TransactionTrait,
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
        create_image_preview, relativize_path, remove_file_from_disk,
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
    /// Folder assignment (set/cleared via the move path, not the form save).
    #[serde(default)]
    pub folder_id: Option<String>,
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
            folder_id: NotSet,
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
            folder_id: value.folder_id,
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
    ///
    /// Die Datenänderung und die zugehörige Sync-Aufzeichnung entstehen in
    /// **einer** Transaktion. Der Dateisystem-Teil (Vorschau erzeugen, ersetzte
    /// Fotos entfernen) bleibt hier in der Orchestrierung; der DB-Kern
    /// {@link apply_fabric} berührt keine Pfade und ist in-memory testbar.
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

        let is_new = self.id.is_empty();
        let final_id = if is_new {
            crate::utils::new_uuid()
        } else {
            self.id.clone()
        };

        // Vorschau erzeugen und Pfade relativieren — dieselben Funktionen wie
        // bisher, also identische gespeicherte Werte.
        let (new_photo, preview) = match self.new_foto_path.as_deref() {
            Some(abs) => {
                let preview_abs = create_image_preview(abs);
                (
                    Some(relativize_path(app, abs)),
                    preview_abs.map(|p| relativize_path(app, &p)),
                )
            }
            None => (None, None),
        };

        let input = FabricSave {
            id: final_id.clone(),
            is_new,
            name: self.name.clone(),
            length: self.length,
            width: self.width,
            costs: self.costs,
            total_costs: self.total_costs,
            producer: self.producer.clone(),
            kind_of_fabric_id: self.kind_of_fabric_id.clone(),
            date_of_purchase: self.date_of_purchase,
            hidden: self.hidden,
            new_photo,
            preview,
            projects: self
                .projects
                .iter()
                .map(|p| (p.project_id.clone(), p.length))
                .collect(),
        };

        let txn = db.begin().await?;
        let (_saved, to_remove) = apply_fabric(&txn, input).await?;
        txn.commit().await?;

        // Ersetzte Fotos erst nach dem Commit von der Platte entfernen.
        for relative in to_remove {
            remove_file_from_disk(&resolve_path(app, &relative));
        }

        FabricDTO::find_by_id(db, final_id).await
    }
}
/// Eingaben für den AppHandle-freien DB-Teil des Stoff-Speicherns.
///
/// Alle Pfade sind **relativ** zum App-Datenverzeichnis (so, wie sie in der DB
/// liegen).
pub(crate) struct FabricSave {
    pub id: String,
    pub is_new: bool,
    pub name: Option<String>,
    pub length: Option<f32>,
    pub width: Option<f32>,
    pub costs: Option<f32>,
    pub total_costs: Option<f32>,
    pub producer: Option<String>,
    pub kind_of_fabric_id: Option<String>,
    pub date_of_purchase: Option<Date>,
    pub hidden: bool,
    pub new_photo: Option<String>,
    pub preview: Option<String>,
    pub projects: Vec<(String, Option<f32>)>,
}

/// Kanonischer Hash der semantischen Felder eines Stoffes (ohne Version/Zeit).
///
/// `folderId` kommt nur dazu, wenn gesetzt — so bleiben Hashes unbenannter
/// Zeilen unverändert.
pub(crate) fn fabric_content_hash(model: &fabric::Model) -> String {
    let mut value = serde_json::json!({
        "name": model.name,
        "length": model.length,
        "width": model.width,
        "costs": model.costs,
        "totalCosts": model.total_costs,
        "producer": model.producer,
        "kindOfFabricId": model.kind_of_fabric_id,
        "dateOfPurchase": model.date_of_purchase,
        "hidden": model.hidden,
    });
    crate::sync::insert_optional_fields(
        &mut value,
        [("folderId", model.folder_id.as_deref())],
    );
    crate::sync::content_hash(&value)
}

/// Der DB-Teil des Stoff-Speicherns, AppHandle-frei (in-memory testbar).
///
/// Legt die Zeile an bzw. aktualisiert sie, pflegt Foto- und Verknüpfungs-Diff
/// und zeichnet die Änderungen für den Sync auf. Liefert die **relativen** Pfade
/// der Dateien zurück, die der Aufrufer nach dem Commit von der Platte entfernt.
pub(crate) async fn apply_fabric<C: ConnectionTrait>(
    db: &C,
    input: FabricSave,
) -> Result<(fabric::Model, Vec<String>), MyError> {
    let active = fabric::ActiveModel {
        id: Set(input.id.clone()),
        name: Set(input.name),
        length: Set(input.length),
        width: Set(input.width),
        costs: Set(input.costs),
        total_costs: Set(input.total_costs),
        producer: Set(input.producer),
        kind_of_fabric_id: Set(input
            .kind_of_fabric_id
            .filter(|s| !s.is_empty())),
        date_of_purchase: Set(input.date_of_purchase),
        hidden: Set(input.hidden),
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
        "fabric",
        &final_id,
        &fabric_content_hash(&saved),
    )
    .await?;

    let mut to_remove: Vec<String> = vec![];

    // Foto: ein neues ersetzt ein evtl. vorhandenes.
    if let Some(photo) = input.new_photo {
        let existing: Vec<file::Model> = File::find()
            .filter(file::Column::FabricId.eq(Some(final_id.clone())))
            .all(db)
            .await?;
        for old in &existing {
            to_remove.push(old.path.clone());
            if let Some(p) = &old.preview_path {
                to_remove.push(p.clone());
            }
            let old_active: file::ActiveModel = old.clone().into();
            file::Entity::delete(old_active).exec(db).await?;
            crate::sync::mark_deleted(db, "file", &old.id).await?;
        }

        let new_file = file::ActiveModel {
            id: Set(crate::utils::new_uuid()),
            path: Set(photo),
            preview_path: Set(input.preview),
            display_name: Set(None),
            pattern_id: Set(None),
            fabric_id: Set(Some(final_id.clone())),
            project_id: Set(None),
            person_id: Set(None),
            knowledge_id: Set(None),
            is_main: Set(true),
        };
        let saved_file = new_file.insert(db).await?;
        crate::sync::record_change(
            db,
            "file",
            &saved_file.id,
            &crate::sync::file_content_hash(&saved_file),
        )
        .await?;
    }

    // Verknüpfungen: entfernen, was nicht mehr gewünscht ist.
    if !input.is_new {
        let current = FabricXProject::find()
            .filter(fabric_x_project::Column::FabricId.eq(final_id.clone()))
            .all(db)
            .await?;
        let desired: Vec<&String> =
            input.projects.iter().map(|(p, _)| p).collect();
        let to_delete: Vec<String> = current
            .iter()
            .filter(|f| !desired.contains(&&f.project_id))
            .map(|f| f.project_id.clone())
            .collect();
        if !to_delete.is_empty() {
            FabricXProject::delete_many()
                .filter(fabric_x_project::Column::FabricId.eq(final_id.clone()))
                .filter(
                    fabric_x_project::Column::ProjectId
                        .is_in(to_delete.clone()),
                )
                .exec(db)
                .await?;
            for project_id in &to_delete {
                crate::sync::mark_deleted(
                    db,
                    "fabric_x_project",
                    &format!("{final_id}|{project_id}"),
                )
                .await?;
            }
        }
    }
    for (project_id, length) in &input.projects {
        let active = fabric_x_project::ActiveModel {
            fabric_id: Set(final_id.clone()),
            project_id: Set(project_id.clone()),
            fabric_length: Set(*length),
        };
        FabricXProject::insert(active)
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
            &format!("{final_id}|{project_id}"),
            &crate::sync::content_hash(
                &serde_json::json!({ "fabricLength": length }),
            ),
        )
        .await?;
    }

    Ok((saved, to_remove))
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
            folder_id: None,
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
            folder_id: None,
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
            folder_id: None,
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

    /// `folder_id` is carried from the model into the DTO (so the frontend can
    /// filter by folder) and stays `None` when unassigned.
    #[test]
    fn test_from_model_carries_folder_id() {
        let base = Model {
            id: "42".to_string(),
            name: None,
            length: None,
            width: None,
            costs: None,
            total_costs: None,
            producer: None,
            kind_of_fabric_id: None,
            date_of_purchase: None,
            hidden: false,
            folder_id: None,
        };
        assert_eq!(FabricDTO::from(base.clone()).folder_id, None);

        let mut filed = base;
        filed.folder_id = Some("f1".to_string());
        assert_eq!(FabricDTO::from(filed).folder_id.as_deref(), Some("f1"));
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

    fn new_fabric(
        id: &str,
        photo: Option<&str>,
        preview: Option<&str>,
    ) -> FabricSave {
        FabricSave {
            id: id.to_string(),
            is_new: true,
            name: Some("Blau".to_string()),
            length: Some(2.0),
            width: None,
            costs: None,
            total_costs: None,
            producer: None,
            kind_of_fabric_id: None,
            date_of_purchase: None,
            hidden: false,
            new_photo: photo.map(str::to_string),
            preview: preview.map(str::to_string),
            projects: vec![],
        }
    }

    /// Speichern legt Zeile, Datei und Verknüpfung an, hält den Pfad relativ und
    /// zeichnet für alle drei eine Sync-Änderung auf.
    #[tokio::test]
    async fn saves_row_file_and_link_with_relative_path_and_records_changes() {
        let db = setup().await;
        db.execute_unprepared(
            "INSERT INTO project (id, name) VALUES ('p1', 'P')",
        )
        .await
        .unwrap();
        let mut input = new_fabric(
            "f1",
            Some("fabric/x.jpg"),
            Some("fabric/x.preview.jpg"),
        );
        input.projects = vec![("p1".to_string(), Some(1.5))];

        let (model, to_remove) = apply_fabric(&db, input).await.unwrap();
        assert_eq!(model.id, "f1");
        assert!(to_remove.is_empty());

        // Datei-Zeile: Pfad bleibt relativ (unverändertes Format).
        let file_row = File::find()
            .filter(file::Column::FabricId.eq(Some("f1".to_string())))
            .one(&db)
            .await
            .unwrap()
            .expect("file row");
        assert_eq!(file_row.path, "fabric/x.jpg");
        assert_eq!(
            file_row.preview_path.as_deref(),
            Some("fabric/x.preview.jpg")
        );

        // Sync-Aufzeichnung für Stoff, Datei und Verknüpfung vorhanden.
        assert!(!crate::sync::vector_of(&db, "fabric", "f1")
            .await
            .unwrap()
            .is_empty());
        assert!(!crate::sync::vector_of(&db, "file", &file_row.id)
            .await
            .unwrap()
            .is_empty());
        assert!(!crate::sync::vector_of(&db, "fabric_x_project", "f1|p1")
            .await
            .unwrap()
            .is_empty());
    }

    /// Ein neues Foto ersetzt das alte: der alte Pfad wird zum Aufräumen gemeldet,
    /// die alte Datei-Zeile bekommt einen Grabstein.
    #[tokio::test]
    async fn replacing_a_photo_reports_old_paths_and_tombstones_the_row() {
        let db = setup().await;
        apply_fabric(
            &db,
            new_fabric(
                "f1",
                Some("fabric/a.jpg"),
                Some("fabric/a.preview.jpg"),
            ),
        )
        .await
        .unwrap();
        let old = File::find()
            .filter(file::Column::FabricId.eq(Some("f1".to_string())))
            .one(&db)
            .await
            .unwrap()
            .expect("old file");
        let old_id = old.id.clone();

        let mut replace = new_fabric(
            "f1",
            Some("fabric/b.jpg"),
            Some("fabric/b.preview.jpg"),
        );
        replace.is_new = false;
        let (_, to_remove) = apply_fabric(&db, replace).await.unwrap();

        assert!(to_remove.contains(&"fabric/a.jpg".to_string()));
        assert!(to_remove.contains(&"fabric/a.preview.jpg".to_string()));
        assert!(
            File::find_by_id(old_id.clone())
                .one(&db)
                .await
                .unwrap()
                .is_none(),
            "alte Datei-Zeile ist weg"
        );
        let tombstone: Option<i64> = db
            .query_all_raw(sea_orm::Statement::from_string(
                sea_orm::DbBackend::Sqlite,
                format!(
                    "SELECT deleted_at FROM row_meta \
                     WHERE entity = 'file' AND row_uid = '{old_id}'"
                ),
            ))
            .await
            .unwrap()
            .first()
            .unwrap()
            .try_get_by_index(0)
            .unwrap();
        assert!(tombstone.is_some(), "alte Datei-Zeile hat einen Grabstein");
    }

    /// Ein leerer `kind_of_fabric_id`-String wird als `NULL` gespeichert
    /// (kein FK-Fehler) — Verhalten wie zuvor über den `From`-Pfad.
    #[tokio::test]
    async fn empty_kind_of_fabric_id_is_stored_as_null() {
        let db = setup().await;
        let mut input = new_fabric("f1", None, None);
        input.kind_of_fabric_id = Some(String::new());
        let (model, _) = apply_fabric(&db, input).await.unwrap();
        assert!(model.kind_of_fabric_id.is_none());
    }

    /// Ein Formular-Save leert die Ordner-Zuordnung nicht — sie wird nur über
    /// den eigenen Verschiebe-Pfad (`move_entry`) gesetzt/geändert.
    #[tokio::test]
    async fn form_save_keeps_the_folder_assignment() {
        let db = setup().await;
        apply_fabric(&db, new_fabric("f1", None, None))
            .await
            .unwrap();
        let row = Fabric::find_by_id("f1".to_string())
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        let mut active: fabric::ActiveModel = row.into();
        active.folder_id = Set(Some("fold".to_string()));
        active.update(&db).await.unwrap();

        let mut save = new_fabric("f1", None, None);
        save.is_new = false;
        save.name = Some("Blau2".to_string());
        let (model, _) = apply_fabric(&db, save).await.unwrap();
        assert_eq!(model.folder_id.as_deref(), Some("fold"));
    }
}
