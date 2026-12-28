//! Sync-Engine: Change-Sets berechnen und anwenden (Option B, transportneutral).
//!
//! - `to_send`: welche Zeilen hat der Peer noch nicht (ab dessen Vektor-Sicht).
//! - `apply_changes`: eine vollständige Änderungsmenge atomar anwenden/mergen,
//!   inkl. Versionsvektoren, Grabsteine und Konflikte.
//!
//! Spezifikation: `.opencode/DESIGN-sync-optionB.md`.
//!
//! Invarianten: Anwenden ist **idempotent** (über den Vektor) und läuft in **einer**
//! Transaktion zusammen mit der Fortschreibung von `device_seen`. Ein paralleler
//! Konflikt (unterschiedlicher Inhalt, keine kausale Ordnung) wird in `conflict`
//! festgehalten; die lokale Fassung bleibt Arbeitsstand.

use std::collections::BTreeMap;

use sea_orm::ActiveValue::Set;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, DbBackend, EntityTrait,
    QueryFilter, TransactionTrait,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::entities::{
    fabric, fabric_x_project, file, kind_of_fabric, pattern, pattern_x_project,
    prelude::{
        Fabric, FabricXProject, File, KindOfFabric, Pattern, PatternXProject,
        Project,
    },
    project,
};
use crate::error::MyError;
use crate::sync::media::is_managed_media_path;
use crate::sync::{dominates, now_ms, vector_of};

/// Eine Zeilenänderung, wie sie über den Transport geht.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub entity: String,
    pub row_uid: String,
    /// Semantische Felder; `None` bei einem Grabstein.
    pub fields: Option<Json>,
    /// Der Versionsvektor dieser Zeile (Gerät → höchste Sequenz).
    pub vector: BTreeMap<String, i64>,
    pub content_hash: Option<String>,
    pub deleted: bool,
}

/// Die eigene Vektor-Sicht (je Ursprungsgerät die höchste angewandte Sequenz).
pub async fn device_seen<C: ConnectionTrait>(
    db: &C,
) -> Result<BTreeMap<String, i64>, MyError> {
    let rows = db
        .query_all_raw(sea_orm::Statement::from_string(
            DbBackend::Sqlite,
            "SELECT device_id, max_seq FROM device_seen".to_owned(),
        ))
        .await?;
    let mut vector = BTreeMap::new();
    for row in rows {
        vector.insert(row.try_get_by_index(0)?, row.try_get_by_index(1)?);
    }
    Ok(vector)
}

/// Alle Zeilen, die der Peer (laut dessen Vektor-Sicht) noch nicht kennt.
pub async fn to_send<C: ConnectionTrait>(
    db: &C,
    peer: &BTreeMap<String, i64>,
) -> Result<Vec<Change>, MyError> {
    let rows = db
        .query_all_raw(sea_orm::Statement::from_string(
            DbBackend::Sqlite,
            "SELECT DISTINCT entity, row_uid FROM row_version".to_owned(),
        ))
        .await?;
    let mut out = Vec::new();
    for row in rows {
        let entity: String = row.try_get_by_index(0)?;
        let row_uid: String = row.try_get_by_index(1)?;
        let vector = vector_of(db, &entity, &row_uid).await?;
        if dominates(peer, &vector) {
            continue; // Peer hat diese Zeile vollständig.
        }
        let meta = row_meta(db, &entity, &row_uid).await?;
        let deleted = meta
            .as_ref()
            .map(|m| m.deleted_at.is_some())
            .unwrap_or(false);
        let content_hash = meta.and_then(|m| m.content_hash);
        let fields = if deleted {
            None
        } else {
            match build_fields(db, &entity, &row_uid).await? {
                Some(json) => Some(json),
                None => continue, // Zeile ohne Grabstein nicht gefunden → überspringen
            }
        };
        out.push(Change {
            entity,
            row_uid,
            fields,
            vector,
            content_hash,
            deleted,
        });
    }
    Ok(out)
}

/// Wendet eine **vollständige** Änderungsmenge an: eine Transaktion, idempotent.
///
/// Der Peer muss die ganze Menge in einem Stück liefern (keine Teilmenge), damit
/// `device_seen` korrekt fortschreitet. Liefert die Zahl der tatsächlich
/// angewandten Änderungen.
pub async fn apply_changes(
    db: &DatabaseConnection,
    changes: &[Change],
) -> Result<usize, MyError> {
    let txn = db.begin().await?;
    let mut applied = 0usize;
    for change in changes {
        if merge_row(&txn, change).await? {
            applied += 1;
        }
    }
    txn.commit().await?;
    Ok(applied)
}

struct RowMeta {
    content_hash: Option<String>,
    deleted_at: Option<i64>,
}

async fn row_meta<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    row_uid: &str,
) -> Result<Option<RowMeta>, MyError> {
    let rows = db
        .query_all_raw(sea_orm::Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "SELECT content_hash, deleted_at FROM row_meta \
             WHERE entity = ? AND row_uid = ?",
            [entity.into(), row_uid.into()],
        ))
        .await?;
    Ok(match rows.first() {
        Some(r) => Some(RowMeta {
            content_hash: r.try_get_by_index(0)?,
            deleted_at: r.try_get_by_index(1)?,
        }),
        None => None,
    })
}

/// Merged eine einzelne Zeile in der offenen Transaktion. `true`, wenn etwas
/// übernommen wurde.
async fn merge_row<C: ConnectionTrait>(
    db: &C,
    change: &Change,
) -> Result<bool, MyError> {
    let local = vector_of(db, &change.entity, &change.row_uid).await?;
    let incoming_newer = dominates(&change.vector, &local);
    let local_newer = dominates(&local, &change.vector);

    if local == change.vector {
        advance_seen(db, &change.vector).await?;
        return Ok(false); // idempotent
    }
    if local_newer && !incoming_newer {
        // Lokal kausal neuer → nichts übernehmen, aber Vektor angleichen.
        union_row_version(db, &change.entity, &change.row_uid, &change.vector)
            .await?;
        advance_seen(db, &change.vector).await?;
        return Ok(false);
    }
    if !incoming_newer && !local_newer {
        // Parallel (keiner dominiert) → Konflikt festhalten; die lokale Fassung
        // bleibt Arbeitsstand. Vektor angleichen, damit nichts erneut kommt.
        record_conflict(db, change, &local).await?;
        union_row_version(db, &change.entity, &change.row_uid, &change.vector)
            .await?;
        advance_seen(db, &change.vector).await?;
        return Ok(false);
    }

    // Eingehend dominiert lokal → übernehmen (außer identischer Inhalt).
    let local_meta = row_meta(db, &change.entity, &change.row_uid).await?;
    let local_deleted = local_meta
        .as_ref()
        .map(|m| m.deleted_at.is_some())
        .unwrap_or(false);
    let same_content = !change.deleted
        && !local_deleted
        && change.content_hash.as_deref().is_some()
        && change.content_hash.as_deref()
            == local_meta.as_ref().and_then(|m| m.content_hash.as_deref());

    let mut written = true;
    if change.deleted {
        delete_payload(db, &change.entity, &change.row_uid).await?;
    } else if !same_content {
        written = apply_payload(
            db,
            &change.entity,
            &change.row_uid,
            change.fields.as_ref(),
        )
        .await?;
    }
    set_row_meta(
        db,
        &change.entity,
        &change.row_uid,
        change.content_hash.as_deref(),
        change.deleted,
    )
    .await?;
    union_row_version(db, &change.entity, &change.row_uid, &change.vector)
        .await?;
    advance_seen(db, &change.vector).await?;
    Ok(written)
}

/// Hält eine parallele Änderung (unterschiedlicher Inhalt) fest.
async fn record_conflict<C: ConnectionTrait>(
    db: &C,
    change: &Change,
    local: &BTreeMap<String, i64>,
) -> Result<(), MyError> {
    let local_json = build_fields(db, &change.entity, &change.row_uid)
        .await?
        .map(|v| v.to_string())
        .unwrap_or_default();
    let incoming_json = change
        .fields
        .as_ref()
        .map(|v| v.to_string())
        .unwrap_or_default();
    let local_vector = serde_json::to_string(local).unwrap_or_default();
    let incoming_vector =
        serde_json::to_string(&change.vector).unwrap_or_default();
    db.execute_raw(sea_orm::Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "INSERT INTO conflict \
           (entity, row_uid, local_json, incoming_json, local_vector, incoming_vector, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(entity, row_uid) DO UPDATE SET \
           incoming_json = excluded.incoming_json, \
           incoming_vector = excluded.incoming_vector, \
           created_at = excluded.created_at",
        [
            change.entity.as_str().into(),
            change.row_uid.as_str().into(),
            local_json.into(),
            incoming_json.into(),
            local_vector.into(),
            incoming_vector.into(),
            now_ms().into(),
        ],
    ))
    .await?;
    Ok(())
}

/// Konvertiert einen JSON-Fehler in einen `MyError`.
fn json_err(e: serde_json::Error) -> MyError {
    MyError::Validation(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::fabric::{apply_fabric, FabricSave};
    use migration::MigratorTrait;
    use sea_orm::{ConnectOptions, Database};

    async fn setup() -> DatabaseConnection {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        migration::Migrator::up(&db, None).await.unwrap();
        crate::database::ensure_local_device(&db).await.unwrap();
        db
    }

    fn fabric(id: &str, is_new: bool, name: &str) -> FabricSave {
        FabricSave {
            id: id.to_string(),
            is_new,
            name: Some(name.to_string()),
            length: Some(1.0),
            width: None,
            costs: None,
            total_costs: None,
            producer: None,
            kind_of_fabric_id: None,
            date_of_purchase: None,
            hidden: false,
            new_photo: None,
            preview: None,
            projects: vec![],
        }
    }

    async fn fabric_name(db: &DatabaseConnection, id: &str) -> Option<String> {
        Fabric::find_by_id(id.to_string())
            .one(db)
            .await
            .unwrap()
            .map(|f| f.name.unwrap_or_default())
    }

    /// Ein neues Change-Set wird geliefert und idempotent angewandt.
    #[tokio::test]
    async fn delivers_a_new_row_and_is_idempotent() {
        let a = setup().await;
        let b = setup().await;
        apply_fabric(&a, fabric("fab", true, "Blau")).await.unwrap();

        let changes =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].entity, "fabric");

        assert_eq!(apply_changes(&b, &changes).await.unwrap(), 1);
        assert_eq!(fabric_name(&b, "fab").await.as_deref(), Some("Blau"));
        // erneutes Anwenden ändert nichts
        assert_eq!(apply_changes(&b, &changes).await.unwrap(), 0);
    }

    /// Eine spätere (kausal neuere) Änderung wird übernommen.
    #[tokio::test]
    async fn later_edit_propagates() {
        let a = setup().await;
        let b = setup().await;
        apply_fabric(&a, fabric("fab", true, "Blau")).await.unwrap();
        let first = to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        apply_changes(&b, &first).await.unwrap();

        apply_fabric(&a, fabric("fab", false, "Blau2"))
            .await
            .unwrap();
        let second =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert_eq!(second.len(), 1);
        assert_eq!(apply_changes(&b, &second).await.unwrap(), 1);
        assert_eq!(fabric_name(&b, "fab").await.as_deref(), Some("Blau2"));
    }

    /// Parallele Änderungen: kein stilles Überschreiben, Konflikt festgehalten.
    #[tokio::test]
    async fn concurrent_edits_record_a_conflict_and_keep_local() {
        let a = setup().await;
        let b = setup().await;
        apply_fabric(&a, fabric("fab", true, "Blau")).await.unwrap();
        let first = to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        apply_changes(&b, &first).await.unwrap();

        // beide ändern vom gleichen Stand aus
        apply_fabric(&a, fabric("fab", false, "A-Version"))
            .await
            .unwrap();
        apply_fabric(&b, fabric("fab", false, "B-Version"))
            .await
            .unwrap();

        let second =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert_eq!(
            apply_changes(&b, &second).await.unwrap(),
            0,
            "bei Konflikt wird nichts übernommen"
        );
        assert_eq!(
            fabric_name(&b, "fab").await.as_deref(),
            Some("B-Version"),
            "lokale Fassung bleibt Arbeitsstand"
        );
        let conflicts: i64 = b
            .query_all_raw(sea_orm::Statement::from_string(
                DbBackend::Sqlite,
                "SELECT count(*) FROM conflict".to_owned(),
            ))
            .await
            .unwrap()
            .first()
            .unwrap()
            .try_get_by_index(0)
            .unwrap();
        assert_eq!(conflicts, 1, "ein Konflikt festgehalten");
    }

    /// Ein Grabstein entfernt die Zeile beim Peer.
    #[tokio::test]
    async fn tombstone_deletes_on_the_peer() {
        let a = setup().await;
        let b = setup().await;
        apply_fabric(&a, fabric("fab", true, "Blau")).await.unwrap();
        let first = to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        apply_changes(&b, &first).await.unwrap();
        assert!(fabric_name(&b, "fab").await.is_some());

        // Grabstein + Zeile entfernen (wie der Löschpfad)
        crate::sync::mark_deleted(&a, "fabric", "fab")
            .await
            .unwrap();
        Fabric::delete_by_id("fab".to_string())
            .exec(&a)
            .await
            .unwrap();

        let second =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert_eq!(second.len(), 1);
        assert!(second[0].deleted);
        assert_eq!(apply_changes(&b, &second).await.unwrap(), 1);
        assert!(
            fabric_name(&b, "fab").await.is_none(),
            "Peer hat die Zeile entfernt"
        );
    }

    /// Beidseitiger Austausch konvergiert (Replikate gleich).
    #[tokio::test]
    async fn bidirectional_exchange_converges() {
        let a = setup().await;
        let b = setup().await;
        apply_fabric(&a, fabric("a1", true, "A1")).await.unwrap();
        apply_fabric(&b, fabric("b1", true, "B1")).await.unwrap();

        for _ in 0..2 {
            let ab =
                to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
            apply_changes(&b, &ab).await.unwrap();
            let ba =
                to_send(&b, &device_seen(&a).await.unwrap()).await.unwrap();
            apply_changes(&a, &ba).await.unwrap();
        }

        for db in [&a, &b] {
            let mut names: Vec<String> = Fabric::find()
                .all(db)
                .await
                .unwrap()
                .into_iter()
                .filter_map(|f| f.name)
                .collect();
            names.sort();
            assert_eq!(names, vec!["A1".to_string(), "B1".to_string()]);
        }
    }

    /// Verdrehte und doppelte Zustellung ändert das Ergebnis nicht.
    #[tokio::test]
    async fn reversed_and_duplicated_delivery_converges() {
        let a = setup().await;
        let b = setup().await;
        apply_fabric(&a, fabric("f1", true, "X")).await.unwrap();
        apply_fabric(&a, fabric("f2", true, "Y")).await.unwrap();

        let mut changes =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert_eq!(changes.len(), 2);
        changes.reverse();
        let doubled: Vec<Change> =
            changes.iter().chain(changes.iter()).cloned().collect();
        apply_changes(&b, &doubled).await.unwrap();

        let mut names: Vec<String> = Fabric::find()
            .all(&b)
            .await
            .unwrap()
            .into_iter()
            .filter_map(|f| f.name)
            .collect();
        names.sort();
        assert_eq!(names, vec!["X".to_string(), "Y".to_string()]);
    }

    /// Ein eingehender `file`-Pfad außerhalb der verwalteten Medien wird nicht
    /// persistiert (kein Fremdpfad in der DB), ein gültiger schon.
    #[tokio::test]
    async fn unmanaged_incoming_file_paths_are_rejected() {
        let db = setup().await;
        let mut change = Change {
            entity: "file".to_string(),
            row_uid: "fx".to_string(),
            fields: Some(serde_json::json!({
                "path": "../../x.jpg",
                "previewPath": null,
                "displayName": null,
                "patternId": null,
                "fabricId": null,
                "projectId": null,
                "isMain": true,
            })),
            vector: BTreeMap::from([("peer".to_string(), 1)]),
            content_hash: Some("h1".to_string()),
            deleted: false,
        };

        assert_eq!(apply_changes(&db, &[change.clone()]).await.unwrap(), 0);
        assert!(
            File::find_by_id("fx".to_string())
                .one(&db)
                .await
                .unwrap()
                .is_none(),
            "Ausbruch nicht abgelegt"
        );

        let mut fields = change.fields.clone().unwrap();
        fields["path"] = Json::String("other/x.jpg".to_string());
        change.fields = Some(fields);
        change.vector = BTreeMap::from([("peer".to_string(), 2)]);
        change.content_hash = Some("h2".to_string());
        assert_eq!(apply_changes(&db, &[change.clone()]).await.unwrap(), 0);
        assert!(
            File::find_by_id("fx".to_string())
                .one(&db)
                .await
                .unwrap()
                .is_none(),
            "fremdes Verzeichnis nicht abgelegt"
        );

        let mut fields = change.fields.clone().unwrap();
        fields["path"] = Json::String("fabric/x.jpg".to_string());
        change.fields = Some(fields);
        change.vector = BTreeMap::from([("peer".to_string(), 3)]);
        change.content_hash = Some("h3".to_string());
        assert_eq!(apply_changes(&db, &[change]).await.unwrap(), 1);
        assert!(
            File::find_by_id("fx".to_string())
                .one(&db)
                .await
                .unwrap()
                .is_some(),
            "verwalteter Pfad wird übernommen"
        );
    }
}

/// Schreibt die übernommene Version in `row_meta` (Hash, Grabstein).
async fn set_row_meta<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    row_uid: &str,
    content_hash: Option<&str>,
    deleted: bool,
) -> Result<(), MyError> {
    let deleted_at: Option<i64> = deleted.then(now_ms);
    db.execute_raw(sea_orm::Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "INSERT INTO row_meta (entity, row_uid, content_hash, deleted_at) \
         VALUES (?, ?, ?, ?) \
         ON CONFLICT(entity, row_uid) DO UPDATE SET \
           content_hash = excluded.content_hash, deleted_at = excluded.deleted_at",
        [
            entity.into(),
            row_uid.into(),
            content_hash.into(),
            deleted_at.into(),
        ],
    ))
    .await?;
    Ok(())
}

/// Vereinigt die eingehenden Vektor-Einträge in `row_version` (je Gerät das Max).
async fn union_row_version<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    row_uid: &str,
    vector: &BTreeMap<String, i64>,
) -> Result<(), MyError> {
    for (device_id, seq) in vector {
        db.execute_raw(sea_orm::Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO row_version (entity, row_uid, device_id, seq) \
             VALUES (?, ?, ?, ?) \
             ON CONFLICT(entity, row_uid, device_id) DO UPDATE SET \
               seq = MAX(seq, excluded.seq)",
            [
                entity.into(),
                row_uid.into(),
                device_id.as_str().into(),
                (*seq).into(),
            ],
        ))
        .await?;
    }
    Ok(())
}

/// Schreibt je Ursprungsgerät die höchste angewandte Sequenz in `device_seen`
/// (monoton).
async fn advance_seen<C: ConnectionTrait>(
    db: &C,
    vector: &BTreeMap<String, i64>,
) -> Result<(), MyError> {
    for (device_id, seq) in vector {
        db.execute_raw(sea_orm::Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO device_seen (device_id, max_seq) VALUES (?, ?) \
             ON CONFLICT(device_id) DO UPDATE SET max_seq = MAX(max_seq, excluded.max_seq)",
            [device_id.as_str().into(), (*seq).into()],
        ))
        .await?;
    }
    Ok(())
}

/// Feld-Strukturen (JSON-Form) je Entität — gemeinsam für Senden und Anwenden.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FabricFields {
    name: Option<String>,
    length: Option<f32>,
    width: Option<f32>,
    costs: Option<f32>,
    total_costs: Option<f32>,
    producer: Option<String>,
    kind_of_fabric_id: Option<String>,
    date_of_purchase: Option<sea_orm::prelude::Date>,
    hidden: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectFields {
    name: String,
    size: Option<i32>,
    notes: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PatternFields {
    name: Option<String>,
    designer: Option<String>,
    price: Option<f32>,
    sizes: Option<String>,
    notes: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KindFields {
    name: String,
    preset_key: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileFields {
    path: String,
    preview_path: Option<String>,
    display_name: Option<String>,
    pattern_id: Option<String>,
    fabric_id: Option<String>,
    project_id: Option<String>,
    is_main: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FabricXProjectFields {
    fabric_length: Option<f32>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PatternXProjectFields {
    size: Option<String>,
}

/// Trennt einen Junction-`row_uid` (`a|b`) in seine zwei Kennungen.
fn split_uid(row_uid: &str) -> Result<(&str, &str), MyError> {
    row_uid.split_once('|').ok_or_else(|| {
        MyError::Validation(format!("invalid row_uid {row_uid}"))
    })
}

/// Aktuelle semantische Felder einer Zeile als JSON (für den Versand).
async fn build_fields<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    row_uid: &str,
) -> Result<Option<Json>, MyError> {
    let value = match entity {
        "fabric" => Fabric::find_by_id(row_uid.to_string())
            .one(db)
            .await?
            .and_then(|m| {
                serde_json::to_value(FabricFields {
                    name: m.name,
                    length: m.length,
                    width: m.width,
                    costs: m.costs,
                    total_costs: m.total_costs,
                    producer: m.producer,
                    kind_of_fabric_id: m.kind_of_fabric_id,
                    date_of_purchase: m.date_of_purchase,
                    hidden: m.hidden,
                })
                .ok()
            }),
        "project" => Project::find_by_id(row_uid.to_string())
            .one(db)
            .await?
            .and_then(|m| {
                serde_json::to_value(ProjectFields {
                    name: m.name,
                    size: m.size,
                    notes: m.notes,
                })
                .ok()
            }),
        "pattern" => Pattern::find_by_id(row_uid.to_string())
            .one(db)
            .await?
            .and_then(|m| {
                serde_json::to_value(PatternFields {
                    name: m.name,
                    designer: m.designer,
                    price: m.price,
                    sizes: m.sizes,
                    notes: m.notes,
                })
                .ok()
            }),
        "kind_of_fabric" => KindOfFabric::find_by_id(row_uid.to_string())
            .one(db)
            .await?
            .and_then(|m| {
                serde_json::to_value(KindFields {
                    name: m.name,
                    preset_key: m.preset_key,
                })
                .ok()
            }),
        "file" => File::find_by_id(row_uid.to_string())
            .one(db)
            .await?
            .and_then(|m| {
                serde_json::to_value(FileFields {
                    path: m.path,
                    preview_path: m.preview_path,
                    display_name: m.display_name,
                    pattern_id: m.pattern_id,
                    fabric_id: m.fabric_id,
                    project_id: m.project_id,
                    is_main: m.is_main,
                })
                .ok()
            }),
        "fabric_x_project" => {
            let (fabric_id, project_id) = split_uid(row_uid)?;
            FabricXProject::find_by_id((
                fabric_id.to_string(),
                project_id.to_string(),
            ))
            .one(db)
            .await?
            .and_then(|m| {
                serde_json::to_value(FabricXProjectFields {
                    fabric_length: m.fabric_length,
                })
                .ok()
            })
        }
        "pattern_x_project" => {
            let (pattern_id, project_id) = split_uid(row_uid)?;
            PatternXProject::find_by_id((
                pattern_id.to_string(),
                project_id.to_string(),
            ))
            .one(db)
            .await?
            .and_then(|m| {
                serde_json::to_value(PatternXProjectFields { size: m.size })
                    .ok()
            })
        }
        other => {
            return Err(MyError::Validation(format!("unknown entity {other}")))
        }
    };
    Ok(value)
}

/// Löscht eine Zeile (Grabstein-Anwendung).
async fn delete_payload<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    row_uid: &str,
) -> Result<(), MyError> {
    match entity {
        "fabric" => {
            Fabric::delete_by_id(row_uid.to_string()).exec(db).await?;
        }
        "project" => {
            Project::delete_by_id(row_uid.to_string()).exec(db).await?;
        }
        "pattern" => {
            Pattern::delete_by_id(row_uid.to_string()).exec(db).await?;
        }
        "kind_of_fabric" => {
            KindOfFabric::delete_by_id(row_uid.to_string())
                .exec(db)
                .await?;
        }
        "file" => {
            File::delete_by_id(row_uid.to_string()).exec(db).await?;
        }
        "fabric_x_project" => {
            let (fabric_id, project_id) = split_uid(row_uid)?;
            FabricXProject::delete_many()
                .filter(
                    fabric_x_project::Column::FabricId
                        .eq(fabric_id.to_string()),
                )
                .filter(
                    fabric_x_project::Column::ProjectId
                        .eq(project_id.to_string()),
                )
                .exec(db)
                .await?;
        }
        "pattern_x_project" => {
            let (pattern_id, project_id) = split_uid(row_uid)?;
            PatternXProject::delete_many()
                .filter(
                    pattern_x_project::Column::PatternId
                        .eq(pattern_id.to_string()),
                )
                .filter(
                    pattern_x_project::Column::ProjectId
                        .eq(project_id.to_string()),
                )
                .exec(db)
                .await?;
        }
        other => {
            return Err(MyError::Validation(format!("unknown entity {other}")))
        }
    }
    Ok(())
}

/// Legt eine Zeile an bzw. überschreibt sie mit den eingehenden Feldern
/// (Upsert ohne Cascade-Effekt auf Kinder). `false`, wenn die Zeile wegen
/// unerlaubter Medienpfade verworfen wurde.
async fn apply_payload<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    row_uid: &str,
    fields: Option<&Json>,
) -> Result<bool, MyError> {
    let fields = fields
        .ok_or_else(|| MyError::Validation("change without fields".into()))?;
    match entity {
        "fabric" => {
            let f: FabricFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            let model = fabric::ActiveModel {
                id: Set(row_uid.to_string()),
                name: Set(f.name),
                length: Set(f.length),
                width: Set(f.width),
                costs: Set(f.costs),
                total_costs: Set(f.total_costs),
                producer: Set(f.producer),
                kind_of_fabric_id: Set(f.kind_of_fabric_id),
                date_of_purchase: Set(f.date_of_purchase),
                hidden: Set(f.hidden),
            };
            Fabric::insert(model)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::column(fabric::Column::Id)
                        .update_columns([
                            fabric::Column::Name,
                            fabric::Column::Length,
                            fabric::Column::Width,
                            fabric::Column::Costs,
                            fabric::Column::TotalCosts,
                            fabric::Column::Producer,
                            fabric::Column::KindOfFabricId,
                            fabric::Column::DateOfPurchase,
                            fabric::Column::Hidden,
                        ])
                        .to_owned(),
                )
                .exec(db)
                .await?;
        }
        "project" => {
            let f: ProjectFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            let model = project::ActiveModel {
                id: Set(row_uid.to_string()),
                name: Set(f.name),
                size: Set(f.size),
                notes: Set(f.notes),
            };
            Project::insert(model)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::column(project::Column::Id)
                        .update_columns([
                            project::Column::Name,
                            project::Column::Size,
                            project::Column::Notes,
                        ])
                        .to_owned(),
                )
                .exec(db)
                .await?;
        }
        "pattern" => {
            let f: PatternFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            let model = pattern::ActiveModel {
                id: Set(row_uid.to_string()),
                name: Set(f.name),
                designer: Set(f.designer),
                price: Set(f.price),
                sizes: Set(f.sizes),
                notes: Set(f.notes),
            };
            Pattern::insert(model)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::column(pattern::Column::Id)
                        .update_columns([
                            pattern::Column::Name,
                            pattern::Column::Designer,
                            pattern::Column::Price,
                            pattern::Column::Sizes,
                            pattern::Column::Notes,
                        ])
                        .to_owned(),
                )
                .exec(db)
                .await?;
        }
        "kind_of_fabric" => {
            let f: KindFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            let model = kind_of_fabric::ActiveModel {
                id: Set(row_uid.to_string()),
                name: Set(f.name),
                preset_key: Set(f.preset_key),
            };
            KindOfFabric::insert(model)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::column(
                        kind_of_fabric::Column::Id,
                    )
                    .update_columns([
                        kind_of_fabric::Column::Name,
                        kind_of_fabric::Column::PresetKey,
                    ])
                    .to_owned(),
                )
                .exec(db)
                .await?;
        }
        "file" => {
            let f: FileFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            // Der Peer kontrolliert die Pfade — nur verwaltete Medien ablegen.
            if !is_managed_media_path(&f.path)
                || f.preview_path
                    .as_deref()
                    .is_some_and(|p| !is_managed_media_path(p))
            {
                log::warn!("reject file change with unmanaged path: {row_uid}");
                return Ok(false);
            }
            let model = file::ActiveModel {
                id: Set(row_uid.to_string()),
                path: Set(f.path),
                preview_path: Set(f.preview_path),
                display_name: Set(f.display_name),
                pattern_id: Set(f.pattern_id),
                fabric_id: Set(f.fabric_id),
                project_id: Set(f.project_id),
                is_main: Set(f.is_main),
            };
            File::insert(model)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::column(file::Column::Id)
                        .update_columns([
                            file::Column::Path,
                            file::Column::PreviewPath,
                            file::Column::DisplayName,
                            file::Column::PatternId,
                            file::Column::FabricId,
                            file::Column::ProjectId,
                            file::Column::IsMain,
                        ])
                        .to_owned(),
                )
                .exec(db)
                .await?;
        }
        "fabric_x_project" => {
            let f: FabricXProjectFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            let (fabric_id, project_id) = split_uid(row_uid)?;
            let model = fabric_x_project::ActiveModel {
                fabric_id: Set(fabric_id.to_string()),
                project_id: Set(project_id.to_string()),
                fabric_length: Set(f.fabric_length),
            };
            FabricXProject::insert(model)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::columns([
                        fabric_x_project::Column::FabricId,
                        fabric_x_project::Column::ProjectId,
                    ])
                    .update_columns([fabric_x_project::Column::FabricLength])
                    .to_owned(),
                )
                .exec(db)
                .await?;
        }
        "pattern_x_project" => {
            let f: PatternXProjectFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            let (pattern_id, project_id) = split_uid(row_uid)?;
            let model = pattern_x_project::ActiveModel {
                pattern_id: Set(pattern_id.to_string()),
                project_id: Set(project_id.to_string()),
                size: Set(f.size),
            };
            PatternXProject::insert(model)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::columns([
                        pattern_x_project::Column::PatternId,
                        pattern_x_project::Column::ProjectId,
                    ])
                    .update_columns([pattern_x_project::Column::Size])
                    .to_owned(),
                )
                .exec(db)
                .await?;
        }
        other => {
            return Err(MyError::Validation(format!("unknown entity {other}")))
        }
    }
    Ok(true)
}
