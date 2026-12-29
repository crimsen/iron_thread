//! Data Transfer Object for Person entities.
//!
//! Handles CRUD, measurements validation and the single person photo (stored in
//! the unified `file` table via `file.person_id`).

use std::collections::BTreeMap;

use sea_orm::{
    ActiveModelTrait,
    ActiveValue::{NotSet, Set},
    ColumnTrait, ConnectionTrait, DbConn, EntityTrait, LoaderTrait,
    QueryFilter, TransactionTrait,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_with::{serde_as, NoneAsEmptyString};
use tauri::AppHandle;

use crate::entities::{
    file, person,
    prelude::{File, Person, Project},
    project,
};
use crate::error::MyError;
use crate::utils::fotos::{
    create_image_preview, relativize_path, remove_file_from_disk, resolve_path,
};

/// Allowed measurement keys with their plausible range in meters (inclusive).
const MEASUREMENT_RANGES: [(&str, f64, f64); 20] = [
    ("height", 0.4, 2.4),
    // Circumferences.
    ("neck", 0.08, 2.2),
    ("shoulderWidth", 0.05, 2.3),
    ("bust", 0.08, 2.2),
    ("underbust", 0.08, 2.2),
    ("waist", 0.08, 2.2),
    ("hip", 0.08, 2.2),
    ("backLength", 0.05, 2.3),
    ("frontLength", 0.05, 2.3),
    ("bustSpan", 0.08, 2.2),
    ("armLength", 0.05, 2.3),
    ("upperArm", 0.08, 2.2),
    ("wrist", 0.08, 2.2),
    ("thigh", 0.08, 2.2),
    ("knee", 0.08, 2.2),
    ("calf", 0.08, 2.2),
    ("ankle", 0.08, 2.2),
    ("inseam", 0.05, 2.3),
    ("outseam", 0.05, 2.3),
    ("rise", 0.05, 2.3),
];

fn deserialize_measurements<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<String, f64>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<BTreeMap<String, f64>>::deserialize(deserializer)?
        .unwrap_or_default())
}

/// Parse stored measurement JSON; invalid/empty content becomes an empty map.
pub(crate) fn measurements_from_db(raw: Option<&str>) -> BTreeMap<String, f64> {
    match raw {
        Some(s) if !s.trim().is_empty() => {
            serde_json::from_str::<BTreeMap<String, f64>>(s).unwrap_or_default()
        }
        _ => BTreeMap::new(),
    }
}

/// Serialize measurements canonically (BTreeMap keys are sorted); empty is NULL.
pub(crate) fn measurements_to_db(
    measurements: &BTreeMap<String, f64>,
) -> Option<String> {
    if measurements.is_empty() {
        None
    } else {
        serde_json::to_string(measurements).ok()
    }
}

/// Reject unknown keys, non-finite/non-positive values and implausible ranges.
pub(crate) fn validate_measurements(
    measurements: &BTreeMap<String, f64>,
) -> Result<(), MyError> {
    for (key, value) in measurements {
        let Some((_, min, max)) = MEASUREMENT_RANGES
            .iter()
            .find(|(allowed, _, _)| *allowed == key)
        else {
            return Err(MyError::Validation(format!(
                "unknown measurement: {key}"
            )));
        };
        if !value.is_finite() || *value <= 0.0 {
            return Err(MyError::Validation(format!(
                "invalid measurement {key}: {value}"
            )));
        }
        if *value < *min || *value > *max {
            return Err(MyError::Validation(format!(
                "measurement {key} out of range: {value}"
            )));
        }
    }
    Ok(())
}

#[serde_as]
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersonDTO {
    pub id: String,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_measurements")]
    pub measurements: BTreeMap<String, f64>,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub notes: Option<String>,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub foto_path: Option<String>,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub foto_preview_path: Option<String>,
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub new_foto_path: Option<String>,
    /// Folder assignment (set/cleared via the move path, not the form save).
    #[serde(default)]
    pub folder_id: Option<String>,
}

impl From<person::Model> for PersonDTO {
    fn from(value: person::Model) -> Self {
        Self {
            id: value.id,
            name: value.name,
            measurements: measurements_from_db(value.measurements.as_deref()),
            notes: value.notes,
            folder_id: value.folder_id,
            ..Default::default()
        }
    }
}

impl From<PersonDTO> for person::ActiveModel {
    fn from(value: PersonDTO) -> Self {
        Self {
            id: if value.id.is_empty() {
                NotSet
            } else {
                Set(value.id)
            },
            name: Set(value.name),
            measurements: Set(measurements_to_db(&value.measurements)),
            notes: Set(value.notes.filter(|s| !s.trim().is_empty())),
            folder_id: NotSet,
        }
    }
}

impl PersonDTO {
    /// Find a person by ID, including its photo paths (relative to app data).
    pub async fn find_by_id(db: &DbConn, id: String) -> Result<Self, MyError> {
        let model = Person::find_by_id(id)
            .one(db)
            .await?
            .ok_or_else(|| MyError::Validation("person not found".into()))?;
        let mut dto = PersonDTO::from(model);
        let person_file = File::find()
            .filter(file::Column::PersonId.eq(Some(dto.id.clone())))
            .one(db)
            .await?;
        if let Some(person_file) = person_file {
            dto.foto_preview_path = Some(
                person_file
                    .preview_path
                    .clone()
                    .unwrap_or_else(|| person_file.path.clone()),
            );
            dto.foto_path = Some(person_file.path);
        }
        Ok(dto)
    }

    /// Resolve stored relative photo paths to absolute paths for the frontend.
    pub fn resolve_paths(&mut self, app: &AppHandle) {
        if let Some(p) = &self.foto_path {
            self.foto_path = Some(resolve_path(app, p));
        }
        if let Some(p) = &self.foto_preview_path {
            self.foto_preview_path = Some(resolve_path(app, p));
        }
    }

    /// Find all persons with their photos.
    pub async fn find_all(db: &DbConn) -> Result<Vec<Self>, MyError> {
        let persons: Vec<person::Model> = Person::find().all(db).await?;
        let person_files: Vec<Vec<file::Model>> =
            persons.load_many(File, db).await?;
        let result = persons
            .into_iter()
            .zip(person_files)
            .map(|(person, files)| {
                let mut dto = PersonDTO::from(person);
                if let Some(f) = files.first() {
                    dto.foto_path = Some(f.path.clone());
                    dto.foto_preview_path = Some(
                        f.preview_path
                            .clone()
                            .unwrap_or_else(|| f.path.clone()),
                    );
                }
                dto
            })
            .collect();
        Ok(result)
    }

    /// Save a person, handling measurements validation and photo upload/removal.
    ///
    /// The database mutation and its sync record happen in a single transaction;
    /// replaced/removed photos are deleted from disk only after commit.
    pub async fn save(
        self,
        db: &DbConn,
        app: &AppHandle,
    ) -> Result<Self, MyError> {
        validate_measurements(&self.measurements)?;

        let is_new = self.id.is_empty();
        let final_id = if is_new {
            crate::utils::new_uuid()
        } else {
            self.id.clone()
        };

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

        let input = PersonSave {
            id: final_id.clone(),
            is_new,
            name: self.name.clone(),
            notes: self.notes.clone(),
            measurements: self.measurements.clone(),
            new_photo,
            preview,
            keep_photo: self
                .foto_path
                .as_deref()
                .is_some_and(|p| !p.is_empty()),
        };

        let txn = db.begin().await?;
        let (_saved, to_remove) = apply_person(&txn, input).await?;
        txn.commit().await?;

        for relative in to_remove {
            remove_file_from_disk(&resolve_path(app, &relative));
        }

        PersonDTO::find_by_id(db, final_id).await
    }
}

/// Input for the app-handle-free DB core of person saving.
///
/// All paths are relative to the app data directory (as stored in the DB).
pub(crate) struct PersonSave {
    pub id: String,
    pub is_new: bool,
    pub name: Option<String>,
    pub notes: Option<String>,
    pub measurements: BTreeMap<String, f64>,
    pub new_photo: Option<String>,
    pub preview: Option<String>,
    /// Incoming `foto_path` was set, so an existing photo must be kept.
    pub keep_photo: bool,
}

/// Canonical hash of person semantic fields (photo paths are separate file rows).
pub(crate) fn person_content_hash(model: &person::Model) -> String {
    let measurements = measurements_to_db(&measurements_from_db(
        model.measurements.as_deref(),
    ));
    let mut value = serde_json::json!({
        "name": model.name,
        "measurements": measurements,
        "notes": model.notes,
    });
    crate::sync::insert_optional_fields(
        &mut value,
        [("folderId", model.folder_id.as_deref())],
    );
    crate::sync::content_hash(&value)
}

async fn delete_photos_for_person<C: ConnectionTrait>(
    db: &C,
    person_id: &str,
) -> Result<Vec<String>, MyError> {
    let existing: Vec<file::Model> = File::find()
        .filter(file::Column::PersonId.eq(Some(person_id.to_string())))
        .all(db)
        .await?;
    let mut to_remove = Vec::new();
    for old in &existing {
        to_remove.push(old.path.clone());
        if let Some(p) = &old.preview_path {
            to_remove.push(p.clone());
        }
        let old_active: file::ActiveModel = old.clone().into();
        file::Entity::delete(old_active).exec(db).await?;
        crate::sync::mark_deleted(db, "file", &old.id).await?;
    }
    Ok(to_remove)
}

/// App-handle-free DB core of person saving (in-memory testable).
///
/// Inserts/updates the row, manages the single photo file row and records sync
/// changes. Returns relative paths to remove from disk after commit.
pub(crate) async fn apply_person<C: ConnectionTrait>(
    db: &C,
    input: PersonSave,
) -> Result<(person::Model, Vec<String>), MyError> {
    validate_measurements(&input.measurements)?;

    let active = person::ActiveModel {
        id: Set(input.id.clone()),
        name: Set(input.name),
        measurements: Set(measurements_to_db(&input.measurements)),
        notes: Set(input.notes.filter(|s| !s.trim().is_empty())),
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
        "person",
        &final_id,
        &person_content_hash(&saved),
    )
    .await?;

    let mut to_remove = Vec::new();

    if let Some(photo) = input.new_photo {
        to_remove.extend(delete_photos_for_person(db, &final_id).await?);
        let new_file = file::ActiveModel {
            id: Set(crate::utils::new_uuid()),
            path: Set(photo),
            preview_path: Set(input.preview),
            display_name: Set(None),
            pattern_id: Set(None),
            fabric_id: Set(None),
            project_id: Set(None),
            person_id: Set(Some(final_id.clone())),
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
    } else if !input.keep_photo {
        // Explicit photo removal: incoming `foto_path` was empty/None.
        to_remove.extend(delete_photos_for_person(db, &final_id).await?);
    }

    Ok((saved, to_remove))
}

/// Delete a person's rows (photo files, project links, person + tombstone) on an
/// already open connection. Returns relative disk paths to remove after commit.
pub(crate) async fn delete_person_rows<C: ConnectionTrait>(
    db: &C,
    person_id: &str,
) -> Result<Vec<String>, MyError> {
    let to_remove = delete_photos_for_person(db, person_id).await?;

    let projects: Vec<project::Model> = Project::find()
        .filter(project::Column::PersonId.eq(Some(person_id.to_string())))
        .all(db)
        .await?;
    for project in projects {
        let mut active: project::ActiveModel = project.into();
        active.person_id = Set(None);
        let saved = active.update(db).await?;
        crate::sync::record_change(
            db,
            "project",
            &saved.id,
            &crate::dtos::project::project_content_hash(&saved),
        )
        .await?;
    }

    crate::sync::mark_deleted(db, "person", person_id).await?;
    Person::delete_by_id(person_id.to_string()).exec(db).await?;

    Ok(to_remove)
}

#[cfg(test)]
mod tests {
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

    fn measurements() -> BTreeMap<String, f64> {
        BTreeMap::from([
            ("waist".to_string(), 0.8),
            ("height".to_string(), 1.75),
        ])
    }

    fn base(
        id: &str,
        is_new: bool,
        new_photo: Option<&str>,
        preview: Option<&str>,
        keep_photo: bool,
    ) -> PersonSave {
        PersonSave {
            id: id.to_string(),
            is_new,
            name: Some("Anna".to_string()),
            notes: Some("Notizen".to_string()),
            measurements: measurements(),
            new_photo: new_photo.map(str::to_string),
            preview: preview.map(str::to_string),
            keep_photo,
        }
    }

    async fn tombstone(
        db: &DatabaseConnection,
        entity: &str,
        row_uid: &str,
    ) -> Option<i64> {
        let row = db
            .query_all_raw(sea_orm::Statement::from_sql_and_values(
                sea_orm::DbBackend::Sqlite,
                "SELECT deleted_at FROM row_meta WHERE entity = ? AND row_uid = ?",
                [entity.into(), row_uid.into()],
            ))
            .await
            .unwrap();
        row.first().and_then(|r| r.try_get_by_index(0).unwrap())
    }

    #[tokio::test]
    async fn create_and_update_store_sorted_measurements_and_record_change() {
        let db = setup().await;
        let (created, to_remove) =
            apply_person(&db, base("pe1", true, None, None, false))
                .await
                .unwrap();
        assert!(to_remove.is_empty());
        assert_eq!(created.name.as_deref(), Some("Anna"));
        assert_eq!(
            created.measurements.as_deref(),
            Some(r#"{"height":1.75,"waist":0.8}"#)
        );
        assert!(!crate::sync::vector_of(&db, "person", "pe1")
            .await
            .unwrap()
            .is_empty());

        let mut update = base("pe1", false, None, None, false);
        update.name = Some("Anna B".to_string());
        update.notes = Some("   ".to_string());
        update.measurements = BTreeMap::new();
        let (updated, _) = apply_person(&db, update).await.unwrap();
        assert_eq!(updated.name.as_deref(), Some("Anna B"));
        assert!(updated.notes.is_none(), "blank notes persist as NULL");
        assert!(
            updated.measurements.is_none(),
            "empty measurements are NULL"
        );
    }

    #[test]
    fn content_hash_normalizes_missing_empty_and_unsorted_measurements() {
        let base = person::Model {
            id: "pe1".to_string(),
            name: Some("Anna".to_string()),
            measurements: None,
            notes: None,
            folder_id: None,
        };
        let mut empty_json = base.clone();
        empty_json.measurements = Some("{}".to_string());
        assert_eq!(
            person_content_hash(&base),
            person_content_hash(&empty_json)
        );

        let mut sorted = base.clone();
        sorted.measurements =
            Some(r#"{"height":1.75,"waist":0.8}"#.to_string());
        let mut unsorted = base.clone();
        unsorted.measurements =
            Some(r#"{"waist":0.8,"height":1.75}"#.to_string());
        assert_eq!(
            person_content_hash(&sorted),
            person_content_hash(&unsorted)
        );
        assert_ne!(person_content_hash(&base), person_content_hash(&sorted));
    }

    #[test]
    fn validation_rejects_unknown_non_finite_positive_and_range() {
        let mut unknown = BTreeMap::new();
        unknown.insert("footSize".to_string(), 0.25);
        assert!(matches!(
            validate_measurements(&unknown),
            Err(MyError::Validation(_))
        ));

        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -0.5] {
            let mut map = BTreeMap::new();
            map.insert("height".to_string(), bad);
            assert!(matches!(
                validate_measurements(&map),
                Err(MyError::Validation(_))
            ));
        }

        let mut too_small = BTreeMap::new();
        too_small.insert("height".to_string(), 0.2);
        assert!(validate_measurements(&too_small).is_err());

        let mut too_large = BTreeMap::new();
        too_large.insert("waist".to_string(), 2.5);
        assert!(validate_measurements(&too_large).is_err());
    }

    #[tokio::test]
    async fn invalid_measurements_do_not_insert_a_person() {
        let db = setup().await;
        let mut save = base("pe1", true, None, None, false);
        save.measurements.insert("notAllowed".to_string(), 1.0);
        assert!(matches!(
            apply_person(&db, save).await,
            Err(MyError::Validation(_))
        ));
        assert!(Person::find_by_id("pe1".to_string())
            .one(&db)
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn photo_replace_and_explicit_delete_tombstone_old_file_rows() {
        let db = setup().await;
        let (_, _) = apply_person(
            &db,
            base(
                "pe1",
                true,
                Some("person/a.jpg"),
                Some("person/a.preview.jpg"),
                false,
            ),
        )
        .await
        .unwrap();
        let old = File::find()
            .filter(file::Column::PersonId.eq(Some("pe1".to_string())))
            .one(&db)
            .await
            .unwrap()
            .expect("person photo row");
        let old_id = old.id.clone();
        assert_eq!(old.path, "person/a.jpg");
        assert_eq!(old.preview_path.as_deref(), Some("person/a.preview.jpg"));

        // Replace with a new photo.
        let (_, to_remove) = apply_person(
            &db,
            base(
                "pe1",
                false,
                Some("person/b.jpg"),
                Some("person/b.preview.jpg"),
                false,
            ),
        )
        .await
        .unwrap();
        assert!(to_remove.contains(&"person/a.jpg".to_string()));
        assert!(to_remove.contains(&"person/a.preview.jpg".to_string()));
        assert!(tombstone(&db, "file", &old_id).await.is_some());
        let new_row = File::find()
            .filter(file::Column::PersonId.eq(Some("pe1".to_string())))
            .one(&db)
            .await
            .unwrap()
            .expect("new person photo row");
        assert_eq!(new_row.path, "person/b.jpg");
        let new_id = new_row.id.clone();

        // Keep existing photo when foto_path was sent.
        let (_, keep_remove) =
            apply_person(&db, base("pe1", false, None, None, true))
                .await
                .unwrap();
        assert!(keep_remove.is_empty());
        assert!(File::find_by_id(new_id.clone())
            .one(&db)
            .await
            .unwrap()
            .is_some());

        // Explicit photo delete (foto_path empty/None, no new photo).
        let (_, remove) =
            apply_person(&db, base("pe1", false, None, None, false))
                .await
                .unwrap();
        assert!(remove.contains(&"person/b.jpg".to_string()));
        assert!(remove.contains(&"person/b.preview.jpg".to_string()));
        assert!(File::find_by_id(new_id.clone())
            .one(&db)
            .await
            .unwrap()
            .is_none());
        assert!(tombstone(&db, "file", &new_id).await.is_some());
    }

    #[tokio::test]
    async fn delete_person_unlinks_projects_and_deletes_photo_with_tombstones()
    {
        use crate::dtos::project::{apply_project, ProjectSave};

        let db = setup().await;
        apply_person(
            &db,
            base(
                "pe1",
                true,
                Some("person/a.jpg"),
                Some("person/a.preview.jpg"),
                false,
            ),
        )
        .await
        .unwrap();
        let photo_id = File::find()
            .filter(file::Column::PersonId.eq(Some("pe1".to_string())))
            .one(&db)
            .await
            .unwrap()
            .unwrap()
            .id;
        apply_project(
            &db,
            ProjectSave {
                id: "p1".to_string(),
                is_new: true,
                existed: false,
                name: "Kleid".to_string(),
                size: None,
                notes: None,
                person_id: Some("pe1".to_string()),
                new_photos: vec![],
                keep_photos: vec![],
                fabrics: vec![],
                patterns: vec![],
            },
        )
        .await
        .unwrap();
        let before_seq = crate::sync::vector_of(&db, "project", "p1")
            .await
            .unwrap()
            .into_values()
            .max()
            .unwrap();

        let txn = db.begin().await.unwrap();
        let to_remove = delete_person_rows(&txn, "pe1").await.unwrap();
        txn.commit().await.unwrap();

        assert!(to_remove.contains(&"person/a.jpg".to_string()));
        assert!(to_remove.contains(&"person/a.preview.jpg".to_string()));
        assert!(Person::find_by_id("pe1".to_string())
            .one(&db)
            .await
            .unwrap()
            .is_none());
        assert!(tombstone(&db, "person", "pe1").await.is_some());
        assert!(File::find_by_id(photo_id.clone())
            .one(&db)
            .await
            .unwrap()
            .is_none());
        assert!(tombstone(&db, "file", &photo_id).await.is_some());

        let project = Project::find_by_id("p1".to_string())
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert!(project.person_id.is_none(), "project unlinked from person");
        let after_seq = crate::sync::vector_of(&db, "project", "p1")
            .await
            .unwrap()
            .into_values()
            .max()
            .unwrap();
        assert!(after_seq > before_seq, "project change recorded");
    }
}
