//! Data Transfer Object for Folder entities (#28).
//!
//! Ordner bilden einen Einzelfach-Baum je Liste (`scope ∈ fabric|pattern|project|
//! person|knowledge`). Der Schreibpfad prüft Scope-Unveränderlichkeit und Zyklen;
//! `move_entry` ist der **dedizierte** Weg, einen Eintrag in einen Ordner zu
//! legen — die normalen Formular-Saves leeren die Zuordnung nie (dort `NotSet`).

use sea_orm::ActiveValue::Set;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DbConn, EntityTrait,
    QueryFilter, QueryOrder, TransactionTrait,
};
use std::collections::HashSet;

use crate::entities::{
    fabric, folder, knowledge, pattern, person,
    prelude::{Fabric, Folder, Knowledge, Pattern, Person, Project},
    project,
};
use crate::error::MyError;

const SCOPES: [&str; 5] =
    ["fabric", "pattern", "project", "person", "knowledge"];

fn is_known_scope(scope: &str) -> bool {
    SCOPES.contains(&scope)
}

/// Prüfungen, die für jeden Ordner-Schreibweg gelten (lokaler Save **und**
/// Sync-Upsert): leerer Name und unbekannter Scope werden abgelehnt.
pub(crate) fn validate_folder(scope: &str, name: &str) -> Result<(), MyError> {
    if name.trim().is_empty() {
        return Err(MyError::Validation("folder name is empty".into()));
    }
    if !is_known_scope(scope) {
        return Err(MyError::Validation(format!(
            "unknown folder scope {scope}"
        )));
    }
    Ok(())
}

/// `true`, wenn der Ordner existiert und den erwarteten Scope hat. Der
/// Sync-Pfad prüft damit `folder_id` eines Eintrags gegen dessen Liste.
pub(crate) async fn folder_scope_matches<C: ConnectionTrait>(
    db: &C,
    folder_id: &str,
    scope: &str,
) -> Result<bool, MyError> {
    Ok(Folder::find_by_id(folder_id.to_string())
        .one(db)
        .await?
        .is_some_and(|f| f.scope == scope))
}

/// Kanonischer Hash der semantischen Felder eines Ordners (muss zu
/// `changes::build_fields` für `folder` passen).
pub(crate) fn folder_content_hash(model: &folder::Model) -> String {
    crate::sync::content_hash(&serde_json::json!({
        "scope": model.scope,
        "name": model.name,
        "parentId": model.parent_id,
    }))
}

/// Alle Ordner einer Liste.
pub async fn get_folders(
    db: &DbConn,
    scope: String,
) -> Result<Vec<folder::Model>, MyError> {
    Ok(Folder::find()
        .filter(folder::Column::Scope.eq(scope))
        .order_by_asc(folder::Column::Name)
        .all(db)
        .await?)
}

/// Prüft die Elternkette eines lokalen Ordner-Saves: Der Elternteil muss
/// existieren, denselben Scope haben und darf kein Nachfahre des Ordners sein.
async fn check_parent<C: ConnectionTrait>(
    db: &C,
    parent_id: &str,
    scope: &str,
    child_id: Option<&str>,
) -> Result<(), MyError> {
    let mut current = Some(parent_id.to_string());
    let mut seen = HashSet::new();
    while let Some(id) = current {
        if Some(id.as_str()) == child_id || !seen.insert(id.clone()) {
            return Err(MyError::Validation("folder cycle".into()));
        }
        let parent =
            Folder::find_by_id(id.clone())
                .one(db)
                .await?
                .ok_or_else(|| {
                    MyError::Validation(format!("parent folder {id} not found"))
                })?;
        if parent.scope != scope {
            return Err(MyError::Validation(
                "parent folder scope mismatch".into(),
            ));
        }
        current = parent.parent_id;
    }
    Ok(())
}

/// Legt einen Ordner an (`id = None`) oder benennt/verschiebt ihn.
///
/// `scope` ist unveränderlich; `parent_id = None` setzt ihn auf die Wurzel.
///
/// Eine übergebene, lokal unbekannte `id` wird **neu angelegt** (Upsert/Restore,
/// wie der Sync-Anwendepfad) statt abgelehnt — so lässt sich ein Ordner aus einem
/// Konflikt/Grabstein wiederherstellen. Bekannte `id` mit fremdem Scope wird
/// abgewiesen.
pub async fn save_folder(
    db: &DbConn,
    id: Option<String>,
    scope: String,
    name: String,
    parent_id: Option<String>,
) -> Result<folder::Model, MyError> {
    let name = name.trim().to_string();
    validate_folder(&scope, &name)?;
    let parent_id = parent_id.filter(|p| !p.trim().is_empty());

    let txn = db.begin().await?;
    let existing = match &id {
        Some(fid) => Folder::find_by_id(fid.clone()).one(&txn).await?,
        None => None,
    };
    if let Some(existing) = &existing {
        if existing.scope != scope {
            return Err(MyError::Validation(
                "folder scope is immutable".into(),
            ));
        }
    }
    if let Some(parent) = &parent_id {
        check_parent(&txn, parent, &scope, id.as_deref()).await?;
    }

    let model = folder::ActiveModel {
        id: match &id {
            Some(fid) => Set(fid.clone()),
            None => Set(crate::utils::new_uuid()),
        },
        scope: Set(scope),
        name: Set(name),
        parent_id: Set(parent_id),
    };
    let saved = if existing.is_some() {
        model.update(&txn).await?
    } else {
        model.insert(&txn).await?
    };
    crate::sync::record_change(
        &txn,
        "folder",
        &saved.id,
        &folder_content_hash(&saved),
    )
    .await?;
    txn.commit().await?;
    Ok(saved)
}

/// `true`, wenn noch ein Unterordner oder ein Eintrag auf den Ordner zeigt.
async fn folder_has_children<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<bool, MyError> {
    let key = Some(id.to_string());
    if Folder::find()
        .filter(folder::Column::ParentId.eq(key.clone()))
        .one(db)
        .await?
        .is_some()
    {
        return Ok(true);
    }
    // Auch versteckte Stoffe zählen (Fabric::find filtert `hidden` nicht).
    let used = Fabric::find()
        .filter(fabric::Column::FolderId.eq(key.clone()))
        .one(db)
        .await?
        .is_some()
        || Pattern::find()
            .filter(pattern::Column::FolderId.eq(key.clone()))
            .one(db)
            .await?
            .is_some()
        || Project::find()
            .filter(project::Column::FolderId.eq(key.clone()))
            .one(db)
            .await?
            .is_some()
        || Person::find()
            .filter(person::Column::FolderId.eq(key.clone()))
            .one(db)
            .await?
            .is_some()
        || Knowledge::find()
            .filter(knowledge::Column::FolderId.eq(key))
            .one(db)
            .await?
            .is_some();
    Ok(used)
}

/// Löscht einen **leeren** Ordner (sonst Fehler). Setzt Grabstein + löscht die Zeile.
pub async fn delete_folder(db: &DbConn, id: String) -> Result<String, MyError> {
    let txn = db.begin().await?;
    Folder::find_by_id(id.clone())
        .one(&txn)
        .await?
        .ok_or_else(|| MyError::Validation("folder not found".into()))?;
    if folder_has_children(&txn, &id).await? {
        return Err(MyError::Validation("folder is not empty".into()));
    }
    crate::sync::mark_deleted(&txn, "folder", &id).await?;
    Folder::delete_by_id(id.clone()).exec(&txn).await?;
    txn.commit().await?;
    Ok(id)
}

/// Ordnet einen Eintrag einem Ordner zu (`folder_id = None` = ohne Ordner).
///
/// Der Ziel-Ordner muss existieren und denselben Scope haben. Schreibt Zeile und
/// Sync-Aufzeichnung gemeinsam — so bleibt der Formular-Save-Pfad unberührt.
pub async fn move_entry(
    db: &DbConn,
    scope: String,
    id: String,
    folder_id: Option<String>,
) -> Result<(), MyError> {
    let folder_id = folder_id.filter(|p| !p.trim().is_empty());
    let txn = db.begin().await?;
    if let Some(fid) = &folder_id {
        let target = Folder::find_by_id(fid.clone())
            .one(&txn)
            .await?
            .ok_or_else(|| MyError::Validation("folder not found".into()))?;
        if target.scope != scope {
            return Err(MyError::Validation("folder scope mismatch".into()));
        }
    }
    match scope.as_str() {
        "fabric" => {
            let row =
                Fabric::find_by_id(id.clone()).one(&txn).await?.ok_or_else(
                    || MyError::Validation("fabric not found".into()),
                )?;
            let mut active: fabric::ActiveModel = row.into();
            active.folder_id = Set(folder_id);
            let saved = active.update(&txn).await?;
            crate::sync::record_change(
                &txn,
                "fabric",
                &saved.id,
                &crate::dtos::fabric::fabric_content_hash(&saved),
            )
            .await?;
        }
        "pattern" => {
            let row = Pattern::find_by_id(id.clone())
                .one(&txn)
                .await?
                .ok_or_else(|| {
                    MyError::Validation("pattern not found".into())
                })?;
            let mut active: pattern::ActiveModel = row.into();
            active.folder_id = Set(folder_id);
            let saved = active.update(&txn).await?;
            crate::sync::record_change(
                &txn,
                "pattern",
                &saved.id,
                &crate::dtos::pattern::pattern_content_hash(&saved),
            )
            .await?;
        }
        "project" => {
            let row = Project::find_by_id(id.clone())
                .one(&txn)
                .await?
                .ok_or_else(|| {
                    MyError::Validation("project not found".into())
                })?;
            let mut active: project::ActiveModel = row.into();
            active.folder_id = Set(folder_id);
            let saved = active.update(&txn).await?;
            crate::sync::record_change(
                &txn,
                "project",
                &saved.id,
                &crate::dtos::project::project_content_hash(&saved),
            )
            .await?;
        }
        "person" => {
            let row =
                Person::find_by_id(id.clone()).one(&txn).await?.ok_or_else(
                    || MyError::Validation("person not found".into()),
                )?;
            let mut active: person::ActiveModel = row.into();
            active.folder_id = Set(folder_id);
            let saved = active.update(&txn).await?;
            crate::sync::record_change(
                &txn,
                "person",
                &saved.id,
                &crate::dtos::person::person_content_hash(&saved),
            )
            .await?;
        }
        "knowledge" => {
            let row = crate::dtos::knowledge::find_entry(&txn, &id).await?;
            let mut active: knowledge::ActiveModel = row.into();
            active.folder_id = Set(folder_id);
            let saved = active.update(&txn).await?;
            crate::dtos::knowledge::record_entry_change(&txn, &saved).await?;
        }
        other => {
            return Err(MyError::Validation(format!(
                "unknown folder scope {other}"
            )))
        }
    }
    txn.commit().await?;
    Ok(())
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

    /// Scope bleibt unveränderlich, Zyklen/fehlende Eltern/leere Namen werden
    /// abgelehnt, und nur leere Ordner lassen sich löschen.
    #[tokio::test]
    async fn save_scope_cycle_and_delete_rules() {
        let db = setup().await;
        let parent =
            save_folder(&db, None, "pattern".into(), "Eltern".into(), None)
                .await
                .unwrap();
        let child = save_folder(
            &db,
            None,
            "pattern".into(),
            "Kind".into(),
            Some(parent.id.clone()),
        )
        .await
        .unwrap();

        // Scope-Wechsel und unbekannter Scope.
        assert!(save_folder(
            &db,
            Some(parent.id.clone()),
            "fabric".into(),
            "X".into(),
            None
        )
        .await
        .is_err());
        assert!(save_folder(&db, None, "kind".into(), "N".into(), None)
            .await
            .is_err());
        // Zyklus: Eltern unter das eigene Kind hängen.
        assert!(save_folder(
            &db,
            Some(parent.id.clone()),
            "pattern".into(),
            "Eltern".into(),
            Some(child.id.clone())
        )
        .await
        .is_err());
        // Fehlender Elternteil und leerer Name.
        assert!(save_folder(
            &db,
            None,
            "pattern".into(),
            "W".into(),
            Some("missing".into())
        )
        .await
        .is_err());
        assert!(save_folder(&db, None, "pattern".into(), "  ".into(), None)
            .await
            .is_err());

        // Belegter Ordner nicht löschbar; leerer schon.
        assert!(delete_folder(&db, parent.id.clone()).await.is_err());
        assert!(delete_folder(&db, child.id.clone()).await.is_ok());
        assert!(delete_folder(&db, parent.id.clone()).await.is_ok());
    }

    /// `move_entry` prüft den Scope, setzt und löst die Zuordnung und zeichnet
    /// die Änderung auf.
    #[tokio::test]
    async fn move_entry_checks_scope_and_toggles_folder() {
        let db = setup().await;
        let fabric_folder =
            save_folder(&db, None, "fabric".into(), "Blau".into(), None)
                .await
                .unwrap();
        let other =
            save_folder(&db, None, "pattern".into(), "Muster".into(), None)
                .await
                .unwrap();
        db.execute_unprepared(
            "INSERT INTO fabric (id, name) VALUES ('fa1', 'S')",
        )
        .await
        .unwrap();

        // Ordner eines anderen Scopes wird abgelehnt.
        assert!(move_entry(
            &db,
            "fabric".into(),
            "fa1".into(),
            Some(other.id.clone())
        )
        .await
        .is_err());

        move_entry(
            &db,
            "fabric".into(),
            "fa1".into(),
            Some(fabric_folder.id.clone()),
        )
        .await
        .unwrap();
        let row = Fabric::find_by_id("fa1".to_string())
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.folder_id.as_deref(), Some(fabric_folder.id.as_str()));
        assert!(!crate::sync::vector_of(&db, "fabric", "fa1")
            .await
            .unwrap()
            .is_empty());

        move_entry(&db, "fabric".into(), "fa1".into(), None)
            .await
            .unwrap();
        let row = Fabric::find_by_id("fa1".to_string())
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert!(row.folder_id.is_none());
    }

    /// Eine übergebene, lokal unbekannte `id` wird angelegt (Restore/Upsert) —
    /// bewusst kein Ablehnen, damit ein Ordner wiederherstellbar bleibt.
    #[tokio::test]
    async fn save_with_unknown_id_restores_the_folder() {
        let db = setup().await;
        let saved = save_folder(
            &db,
            Some("client-id".to_string()),
            "pattern".into(),
            "Wiederhergestellt".into(),
            None,
        )
        .await
        .unwrap();
        assert_eq!(saved.id, "client-id");
        assert!(Folder::find_by_id("client-id".to_string())
            .one(&db)
            .await
            .unwrap()
            .is_some());
    }
}
