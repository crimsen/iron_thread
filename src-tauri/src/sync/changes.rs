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
    QueryFilter, TransactionSession, TransactionTrait,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::entities::{
    fabric, fabric_x_project, file, kind_of_fabric, pattern, pattern_x_project,
    person,
    prelude::{
        Fabric, FabricXProject, File, KindOfFabric, Pattern, PatternXProject,
        Person, Project,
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
///
/// Alle Reads laufen in **einer** Lese-Transaktion: Zeilenliste, Version, Hash
/// und Felder stammen so aus demselben Snapshot. Sonst könnte ein paralleler
/// Commit eine Zeile zwischen den Reads anlegen, während ihre Sequenz schon als
/// beim Peer gesehen gilt — die Änderung wäre dauerhaft verloren.
pub async fn to_send<C: ConnectionTrait + TransactionTrait>(
    db: &C,
    peer: &BTreeMap<String, i64>,
) -> Result<Vec<Change>, MyError> {
    let txn = db.begin().await?;
    let rows = txn
        .query_all_raw(sea_orm::Statement::from_string(
            DbBackend::Sqlite,
            "SELECT DISTINCT entity, row_uid FROM row_version".to_owned(),
        ))
        .await?;
    let mut out = Vec::new();
    for row in rows {
        let entity: String = row.try_get_by_index(0)?;
        let row_uid: String = row.try_get_by_index(1)?;
        let vector = vector_of(&txn, &entity, &row_uid).await?;
        if dominates(peer, &vector) {
            continue; // Peer hat diese Zeile vollständig.
        }
        let meta = row_meta(&txn, &entity, &row_uid).await?;
        let deleted = meta
            .as_ref()
            .map(|m| m.deleted_at.is_some())
            .unwrap_or(false);
        let content_hash = meta.and_then(|m| m.content_hash);
        let fields = if deleted {
            None
        } else {
            match build_fields(&txn, &entity, &row_uid).await? {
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
    txn.rollback().await?; // reine Lese-Transaktion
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
    // Fremdschlüssel erst beim Commit prüfen: dann ist die Reihenfolge innerhalb
    // der Menge egal (Kind darf vor dem Elternteil eintreffen).
    txn.execute_unprepared("PRAGMA defer_foreign_keys = ON")
        .await?;
    // Presets haben seit `m20261228_000006` überall dieselbe UUID; nur ältere
    // Installationen senden noch geräteeigene IDs. Solche Zeilen werden auf die
    // lokale umgebogen (statt am UNIQUE(name) zu scheitern). Die Zuordnung wird
    // dauerhaft gemerkt, damit auch eine spätere Zeile (etwa ein neuer Stoff)
    // die Peer-UID ohne erneutes Senden der Stoffart auflösen kann.
    let batch_remap = kind_remap(&txn, changes).await?;
    store_aliases(&txn, "kind_of_fabric", &batch_remap).await?;
    let mut alias = load_aliases(&txn, "kind_of_fabric").await?;
    alias.extend(batch_remap);
    // Trotzdem geordnet anwenden: Grabsteine löschen hart und kaskadieren, also
    // zuerst alle Upserts (Eltern → Kinder), dann die Deletes (Kinder → Eltern).
    let mut ordered: Vec<Change> =
        changes.iter().map(|c| remap_kind_ref(c, &alias)).collect();
    ordered.sort_by_key(apply_rank);
    let mut applied = 0usize;
    for change in &mut ordered {
        if change.entity == "kind_of_fabric" {
            if let Some(local) = alias.get(&change.row_uid) {
                if KindOfFabric::find_by_id(local.clone())
                    .one(&txn)
                    .await?
                    .is_some()
                {
                    // Die lokale Stoffart bleibt; nur die Vektor-Sicht angleichen.
                    advance_seen(&txn, &change.vector).await?;
                    continue;
                }
                // Zielzeile lokal entfernt: unter der bekannten lokalen ID
                // übernehmen, damit Referenzen weiter auflösen.
                change.row_uid = local.clone();
            }
        }
        if merge_row(&txn, change).await? {
            applied += 1;
        }
    }
    txn.commit().await?;
    Ok(applied)
}

/// Ordnet eingehende `kind_of_fabric`-IDs lokalen Zeilen zu.
///
/// `name` ist UNIQUE; ältere Installationen vergeben für ein Preset eine eigene
/// UUID und aktuelle behalten die Zeile unter einer abweichenden ID (etwa nach
/// einem verweigerten Grabstein). Eine eingehende Zeile, die lokal (noch) nicht
/// per `id` existiert, wird über `preset_key` (wenn beide gesetzt) bzw. `name`
/// auf die lokale Zeile gemappt.
async fn kind_remap<C: ConnectionTrait>(
    db: &C,
    changes: &[Change],
) -> Result<BTreeMap<String, String>, MyError> {
    let local = KindOfFabric::find().all(db).await?;
    let mut remap = BTreeMap::new();
    for change in changes {
        if change.entity != "kind_of_fabric" || change.deleted {
            continue;
        }
        if local.iter().any(|k| k.id == change.row_uid) {
            continue; // Zeile gibt es lokal schon → normaler Merge
        }
        let Some(json) = change.fields.as_ref() else {
            continue;
        };
        let Ok(fields) = serde_json::from_value::<KindFields>(json.clone())
        else {
            continue;
        };
        let hit = local.iter().find(|k| {
            let same_preset = matches!(
                (k.preset_key.as_deref(), fields.preset_key.as_deref()),
                (Some(a), Some(b)) if a == b
            );
            same_preset || k.name == fields.name
        });
        if let Some(k) = hit {
            remap.insert(change.row_uid.clone(), k.id.clone());
        }
    }
    Ok(remap)
}

/// Alle gemerkten Zuordnungen einer Entität (Peer-UID → lokale UID).
async fn load_aliases<C: ConnectionTrait>(
    db: &C,
    entity: &str,
) -> Result<BTreeMap<String, String>, MyError> {
    let rows = db
        .query_all_raw(sea_orm::Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "SELECT from_uid, to_uid FROM sync_alias WHERE entity = ?",
            [entity.into()],
        ))
        .await?;
    let mut out = BTreeMap::new();
    for row in rows {
        out.insert(row.try_get_by_index(0)?, row.try_get_by_index(1)?);
    }
    Ok(out)
}

/// Merkt sich Zuordnungen dauerhaft, damit sie die Sitzung überleben.
async fn store_aliases<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    aliases: &BTreeMap<String, String>,
) -> Result<(), MyError> {
    for (from, to) in aliases {
        db.execute_raw(sea_orm::Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO sync_alias (entity, from_uid, to_uid) VALUES (?, ?, ?) \
             ON CONFLICT(entity, from_uid) DO UPDATE SET to_uid = excluded.to_uid",
            [entity.into(), from.as_str().into(), to.as_str().into()],
        ))
        .await?;
    }
    Ok(())
}

/// Schreibt eine umgebogene Stoffart-Referenz in die Felder um; nur `fabric`
/// referenziert eine `kind_of_fabric`.
fn remap_kind_ref(change: &Change, remap: &BTreeMap<String, String>) -> Change {
    let mut out = change.clone();
    if remap.is_empty() || out.entity != "fabric" {
        return out;
    }
    let Some(fields) = out.fields.as_mut().and_then(Json::as_object_mut) else {
        return out;
    };
    let mapped = fields
        .get("kindOfFabricId")
        .and_then(|v| v.as_str())
        .and_then(|id| remap.get(id))
        .cloned();
    if let Some(local) = mapped {
        fields.insert("kindOfFabricId".to_string(), Json::String(local));
    }
    out
}

/// Anwendungsrang einer Änderung: Upserts Eltern vor Kindern, Deletes umgekehrt.
fn apply_rank(change: &Change) -> (u8, u8) {
    let depth = match change.entity.as_str() {
        "kind_of_fabric" | "person" => 0,
        "fabric" | "project" | "pattern" => 1,
        _ => 2, // file + Verknüpfungen; Unbekanntes scheitert in `merge_row`
    };
    if change.deleted {
        (1, 2 - depth)
    } else {
        (0, depth)
    }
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

    let local_meta = row_meta(db, &change.entity, &change.row_uid).await?;
    let local_deleted = local_meta
        .as_ref()
        .map(|m| m.deleted_at.is_some())
        .unwrap_or(false);
    // Gleicher Inhalt (beide Seiten lebendig, gleicher Hash) ist keine Divergenz.
    let same_content = !change.deleted
        && !local_deleted
        && change.content_hash.as_deref().is_some()
        && change.content_hash.as_deref()
            == local_meta.as_ref().and_then(|m| m.content_hash.as_deref());

    if local_newer && !incoming_newer {
        // Lokal kausal neuer → nichts übernehmen, aber Vektor angleichen.
        union_row_version(db, &change.entity, &change.row_uid, &change.vector)
            .await?;
        advance_seen(db, &change.vector).await?;
        return Ok(false);
    }
    if !incoming_newer && !local_newer {
        // Parallel (keiner dominiert): die lokale Fassung bleibt Arbeitsstand.
        // Identischer Inhalt ist kein Konflikt, sondern nur ein Vektor-Angleich.
        if same_content {
            union_row_version(
                db,
                &change.entity,
                &change.row_uid,
                &change.vector,
            )
            .await?;
            advance_seen(db, &change.vector).await?;
        } else {
            defer_to_local(db, change, &local).await?;
        }
        return Ok(false);
    }

    // Eingehend dominiert lokal → übernehmen (außer identischer Inhalt).
    if change.deleted
        && has_children(db, &change.entity, &change.row_uid).await?
    {
        // Der Grabstein würde per Kaskade noch vorhandene Kinder mitlöschen —
        // womöglich lokal geänderte. Erhalten und als Konflikt festhalten.
        defer_to_local(db, change, &local).await?;
        return Ok(false);
    }

    let mut written = true;
    if change.deleted {
        delete_payload(db, &change.entity, &change.row_uid).await?;
    } else if !same_content {
        if let Some(parent) = missing_parent(db, change).await? {
            // Ohne Elternzeile würde erst der Commit scheitern und die ganze
            // Menge verlieren → als Konflikt festhalten.
            log::warn!(
                "skip {} {}: parent {parent} missing",
                change.entity,
                change.row_uid
            );
            defer_to_local(db, change, &local).await?;
            return Ok(false);
        }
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

/// Hält die eingehende Fassung als Konflikt fest, ohne sie zu übernehmen, und
/// gleicht den Zeilen-Vektor an (sonst käme sie immer wieder).
async fn defer_to_local<C: ConnectionTrait>(
    db: &C,
    change: &Change,
    local: &BTreeMap<String, i64>,
) -> Result<(), MyError> {
    record_conflict(db, change, local).await?;
    union_row_version(db, &change.entity, &change.row_uid, &change.vector)
        .await?;
    advance_seen(db, &change.vector).await?;
    Ok(())
}

/// Hält eine parallele Änderung (unterschiedlicher Inhalt) fest.
///
/// shortcut: der Konflikt wird nur festgehalten, nicht in den lokalen
/// Vektorstand aufgenommen oder aufgelöst (Multi-Geräte-Konfliktvektor,
/// eigenes Ticket); bis dahin bleibt die lokale Fassung Arbeitsstand.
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

/// Kind-Referenzen je Elternzeile: (Tabelle, Spalte) mit FK auf die Zeile.
fn child_refs(entity: &str) -> &'static [(&'static str, &'static str)] {
    match entity {
        "fabric" => &[("file", "fabric_id"), ("fabric_x_project", "fabric_id")],
        "project" => &[
            ("file", "project_id"),
            ("fabric_x_project", "project_id"),
            ("pattern_x_project", "project_id"),
        ],
        "pattern" => {
            &[("file", "pattern_id"), ("pattern_x_project", "pattern_id")]
        }
        "kind_of_fabric" => &[("fabric", "kind_of_fabric_id")],
        "person" => &[("file", "person_id"), ("project", "person_id")],
        _ => &[],
    }
}

/// `true`, wenn noch eine Kindzeile auf die Zeile zeigt (eine Kaskade würde sie
/// mitnehmen).
async fn has_children<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    row_uid: &str,
) -> Result<bool, MyError> {
    for (table, column) in child_refs(entity) {
        // Tabellen-/Spaltennamen stammen ausschließlich aus `child_refs`.
        let rows = db
            .query_all_raw(sea_orm::Statement::from_sql_and_values(
                DbBackend::Sqlite,
                format!("SELECT 1 FROM {table} WHERE {column} = ? LIMIT 1"),
                [row_uid.into()],
            ))
            .await?;
        if !rows.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Eltern-Fremdschlüssel eines Upserts, die lokal vorhanden sein müssen.
fn parent_refs(change: &Change) -> Vec<(&'static str, String)> {
    let Some(fields) = change.fields.as_ref() else {
        return vec![];
    };
    let get = |key: &str| {
        fields.get(key).and_then(|v| v.as_str()).map(str::to_string)
    };
    let mut out: Vec<(&'static str, String)> = Vec::new();
    match change.entity.as_str() {
        "fabric" => {
            if let Some(id) = get("kindOfFabricId") {
                out.push(("kind_of_fabric", id));
            }
        }
        "project" => {
            if let Some(id) = get("personId") {
                out.push(("person", id));
            }
        }
        "file" => {
            for (key, table) in [
                ("patternId", "pattern"),
                ("fabricId", "fabric"),
                ("projectId", "project"),
                ("personId", "person"),
            ] {
                if let Some(id) = get(key) {
                    out.push((table, id));
                }
            }
        }
        "fabric_x_project" | "pattern_x_project" => {
            if let Ok((parent_id, project_id)) = split_uid(&change.row_uid) {
                let parent = if change.entity == "fabric_x_project" {
                    "fabric"
                } else {
                    "pattern"
                };
                out.push((parent, parent_id.to_string()));
                out.push(("project", project_id.to_string()));
            }
        }
        _ => {}
    }
    out
}

/// Die erste Elternzeile, die einem eingehenden Upsert lokal fehlt.
async fn missing_parent<C: ConnectionTrait>(
    db: &C,
    change: &Change,
) -> Result<Option<&'static str>, MyError> {
    for (table, id) in parent_refs(change) {
        // Tabellenname stammt ausschließlich aus `parent_refs`.
        let rows = db
            .query_all_raw(sea_orm::Statement::from_sql_and_values(
                DbBackend::Sqlite,
                format!("SELECT 1 FROM {table} WHERE id = ? LIMIT 1"),
                [id.into()],
            ))
            .await?;
        if rows.is_empty() {
            return Ok(Some(table));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::fabric::{apply_fabric, FabricSave};
    use crate::dtos::person::PersonSave;
    use migration::MigratorTrait;
    use sea_orm::{ActiveModelTrait, ConnectOptions, Database, PaginatorTrait};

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

    async fn conflicts(db: &DatabaseConnection) -> i64 {
        db.query_all_raw(sea_orm::Statement::from_string(
            DbBackend::Sqlite,
            "SELECT count(*) FROM conflict".to_owned(),
        ))
        .await
        .unwrap()
        .first()
        .unwrap()
        .try_get_by_index(0)
        .unwrap()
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
        assert_eq!(conflicts(&b).await, 1, "ein Konflikt festgehalten");
    }

    /// Dieselbe Änderung auf beiden Geräten parallel ist **kein** Konflikt.
    #[tokio::test]
    async fn identical_parallel_change_is_no_conflict() {
        let a = setup().await;
        let b = setup().await;
        apply_fabric(&a, fabric("fab", true, "Blau")).await.unwrap();
        let first = to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        apply_changes(&b, &first).await.unwrap();

        apply_fabric(&a, fabric("fab", false, "Gruen"))
            .await
            .unwrap();
        apply_fabric(&b, fabric("fab", false, "Gruen"))
            .await
            .unwrap();

        let second =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert_eq!(apply_changes(&b, &second).await.unwrap(), 0);
        assert_eq!(conflicts(&b).await, 0, "gleicher Inhalt ist kein Konflikt");
        assert_eq!(fabric_name(&b, "fab").await.as_deref(), Some("Gruen"));
    }

    /// Erstsync mit dem Kind (`file`) vor dem Elternteil (`fabric`) in der
    /// Menge: beides wird angewandt (FK-Prüfung erst beim Commit).
    #[tokio::test]
    async fn out_of_order_parent_and_child_apply_together() {
        let a = setup().await;
        let b = setup().await;
        let mut save = fabric("fab", true, "Blau");
        save.new_photo = Some("fabric/x.jpg".to_string());
        apply_fabric(&a, save).await.unwrap();

        let mut changes =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert_eq!(changes.len(), 2, "Stoff + Foto");
        changes.reverse();
        assert_eq!(changes[0].entity, "file", "Kind zuerst");
        let file_uid = changes[0].row_uid.clone();

        assert_eq!(apply_changes(&b, &changes).await.unwrap(), 2);
        assert!(fabric_name(&b, "fab").await.is_some());
        assert!(
            File::find_by_id(file_uid).one(&b).await.unwrap().is_some(),
            "Kind angewandt"
        );
    }

    /// Ein Eltern-Grabstein nimmt lokal vorhandene Kinder nicht per Kaskade mit:
    /// er wird zum Konflikt, der Rest der Menge läuft weiter (kein Rollback).
    #[tokio::test]
    async fn parent_delete_keeps_locally_changed_children() {
        let a = setup().await;
        let b = setup().await;
        apply_fabric(&a, fabric("fab", true, "Blau")).await.unwrap();
        let first = to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        apply_changes(&b, &first).await.unwrap();

        // B legt lokal ein Foto an (nur die Kindzeile, nicht den Stoff geändert).
        File::insert(file::ActiveModel {
            id: Set("bfile".to_string()),
            path: Set("fabric/b.jpg".to_string()),
            preview_path: Set(None),
            display_name: Set(None),
            pattern_id: Set(None),
            fabric_id: Set(Some("fab".to_string())),
            project_id: Set(None),
            person_id: Set(None),
            is_main: Set(false),
        })
        .exec(&b)
        .await
        .unwrap();
        crate::sync::record_change(&b, "file", "bfile", "h-extra")
            .await
            .unwrap();

        // A löscht den Stoff und legt einen neuen an.
        crate::sync::mark_deleted(&a, "fabric", "fab")
            .await
            .unwrap();
        Fabric::delete_by_id("fab".to_string())
            .exec(&a)
            .await
            .unwrap();
        apply_fabric(&a, fabric("fab2", true, "Neu")).await.unwrap();

        let second =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert_eq!(
            apply_changes(&b, &second).await.unwrap(),
            1,
            "nur der neue Stoff, der Grabstein wird zum Konflikt"
        );
        assert!(
            fabric_name(&b, "fab").await.is_some(),
            "Elternzeile bleibt erhalten"
        );
        assert!(
            File::find_by_id("bfile".to_string())
                .one(&b)
                .await
                .unwrap()
                .is_some(),
            "lokal geändertes Kind nicht still weg"
        );
        assert!(fabric_name(&b, "fab2").await.is_some(), "kein Rollback");
        assert_eq!(conflicts(&b).await, 1);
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

    /// Simuliert eine Alt-Installation (vor dem Preset-Re-Key): die geseedete
    /// Stoffart trägt noch eine Zufalls-UUID statt der statischen.
    async fn legacy_kind_id(db: &DatabaseConnection, name: &str) -> String {
        let id = crate::utils::new_uuid();
        db.query_all_raw(sea_orm::Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "UPDATE kind_of_fabric SET id = ? WHERE name = ?",
            [id.as_str().into(), name.into()],
        ))
        .await
        .unwrap();
        id
    }

    /// `id` der geseedeten Stoffart dieses Namens.
    async fn kind_id(db: &DatabaseConnection, name: &str) -> String {
        KindOfFabric::find()
            .filter(kind_of_fabric::Column::Name.eq(name))
            .one(db)
            .await
            .unwrap()
            .unwrap()
            .id
    }

    /// Zahl der lokalen Stoffarten dieses Namens.
    async fn kind_count(db: &DatabaseConnection, name: &str) -> u64 {
        KindOfFabric::find()
            .filter(kind_of_fabric::Column::Name.eq(name))
            .count(db)
            .await
            .unwrap()
    }

    /// Alt-Installationen tragen für dasselbe Preset eigene UUIDs, `name` ist
    /// aber UNIQUE: die eingehende Stoffart wird über `preset_key`/`name` auf die
    /// lokale Zeile umgebogen statt am `UNIQUE(name)` zu scheitern.
    #[tokio::test]
    async fn same_preset_with_other_id_maps_to_local_kind() {
        let a = setup().await;
        let b = setup().await;
        // Beide Geräte haben die geseedete Stoffart, aber mit eigener UUID.
        let ka = kind_id(&a, "Baumwollwebware").await;
        let kb = legacy_kind_id(&b, "Baumwollwebware").await;
        assert_ne!(ka, kb, "je Gerät eigene UUID");

        for (db, kind, fab, fab_name) in
            [(&a, &ka, "fa", "A-Stoff"), (&b, &kb, "fb", "B-Stoff")]
        {
            crate::sync::record_change(db, "kind_of_fabric", kind, "hk")
                .await
                .unwrap();
            let mut save = fabric(fab, true, fab_name);
            save.kind_of_fabric_id = Some(kind.clone());
            apply_fabric(db, save).await.unwrap();
        }

        for _ in 0..2 {
            let ab =
                to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
            apply_changes(&b, &ab).await.unwrap();
            let ba =
                to_send(&b, &device_seen(&a).await.unwrap()).await.unwrap();
            apply_changes(&a, &ba).await.unwrap();
        }

        for (db, fab, kind) in [(&b, "fa", &kb), (&a, "fb", &ka)] {
            assert_eq!(
                kind_count(db, "Baumwollwebware").await,
                1,
                "keine zweite Zeile gleichen Namens"
            );
            let f = Fabric::find_by_id(fab.to_string())
                .one(db)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(
                f.kind_of_fabric_id.as_deref(),
                Some(kind.as_str()),
                "Referenz auf die lokale Stoffart umgeschrieben"
            );
            assert_eq!(conflicts(db).await, 0);
        }

        // Ein Grabstein auf das Peer-Preset entfernt die lokale Stoffart nicht.
        crate::sync::mark_deleted(&a, "kind_of_fabric", &ka)
            .await
            .unwrap();
        let from_a =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert_eq!(
            from_a
                .iter()
                .filter(|c| c.entity == "kind_of_fabric" && c.deleted)
                .count(),
            1,
            "Grabstein für das Peer-Preset"
        );
        apply_changes(&b, &from_a).await.unwrap();
        assert_eq!(kind_count(&b, "Baumwollwebware").await, 1);
        let f = Fabric::find_by_id("fa".to_string())
            .one(&b)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            f.kind_of_fabric_id.as_deref(),
            Some(kb.as_str()),
            "Referenz bleibt auf der lokalen Stoffart"
        );
    }

    /// Die Stoffart-Zuordnung gilt auch in einer späteren Sitzung, in der nur
    /// noch ein Stoff (ohne die Stoffart) übertragen wird — in beide Richtungen.
    #[tokio::test]
    async fn kind_alias_survives_a_later_session_in_both_directions() {
        let a = setup().await;
        let b = setup().await;
        let ka = kind_id(&a, "Baumwollwebware").await;
        let kb = legacy_kind_id(&b, "Baumwollwebware").await;
        assert_ne!(ka, kb, "Alt-Gerät: eigene UUID");

        // Erstsync: Stoffart + Stoff auf beiden Seiten.
        for (db, kind, fab, fab_name) in
            [(&a, &ka, "fa", "A-Stoff"), (&b, &kb, "fb", "B-Stoff")]
        {
            crate::sync::record_change(db, "kind_of_fabric", kind, "hk")
                .await
                .unwrap();
            let mut save = fabric(fab, true, fab_name);
            save.kind_of_fabric_id = Some(kind.clone());
            apply_fabric(db, save).await.unwrap();
        }
        for _ in 0..2 {
            let ab =
                to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
            apply_changes(&b, &ab).await.unwrap();
            let ba =
                to_send(&b, &device_seen(&a).await.unwrap()).await.unwrap();
            apply_changes(&a, &ba).await.unwrap();
        }

        // Danach je ein **neuer** Stoff ohne erneutes Senden der Stoffart.
        for (db, kind, fab, fab_name) in
            [(&a, &ka, "fa2", "A-Stoff-2"), (&b, &kb, "fb2", "B-Stoff-2")]
        {
            let mut save = fabric(fab, true, fab_name);
            save.kind_of_fabric_id = Some(kind.clone());
            apply_fabric(db, save).await.unwrap();
        }
        let ab = to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert!(
            ab.iter().all(|c| c.entity != "kind_of_fabric"),
            "Stoffart wird nicht erneut gesendet"
        );
        assert_eq!(
            apply_changes(&b, &ab).await.unwrap(),
            1,
            "keine Fremdschlüssel-Verletzung"
        );
        let ba = to_send(&b, &device_seen(&a).await.unwrap()).await.unwrap();
        assert!(ba.iter().all(|c| c.entity != "kind_of_fabric"));
        assert_eq!(apply_changes(&a, &ba).await.unwrap(), 1);

        for (db, fab, kind) in [(&b, "fa2", &kb), (&a, "fb2", &ka)] {
            let f = Fabric::find_by_id(fab.to_string())
                .one(db)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(
                f.kind_of_fabric_id.as_deref(),
                Some(kind.as_str()),
                "Referenz zeigt auf die lokale Stoffart"
            );
            assert_eq!(kind_count(db, "Baumwollwebware").await, 1);
            assert_eq!(conflicts(db).await, 0);
        }
    }

    /// Unterschiedliche Namen: die eingehende Stoffart wird normal übernommen.
    #[tokio::test]
    async fn different_preset_names_are_adopted() {
        let a = setup().await;
        let b = setup().await;
        for (db, kind, name) in [(&a, "ka", "Wolle"), (&b, "kb", "Kaschmir")] {
            kind_of_fabric::ActiveModel {
                id: Set(kind.to_string()),
                name: Set(name.to_string()),
                preset_key: Set(None),
            }
            .insert(db)
            .await
            .unwrap();
            crate::sync::record_change(db, "kind_of_fabric", kind, name)
                .await
                .unwrap();
        }

        let changes =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(apply_changes(&b, &changes).await.unwrap(), 1);
        assert_eq!(kind_count(&b, "Wolle").await, 1);
        assert_eq!(kind_count(&b, "Kaschmir").await, 1);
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

    fn person_save(id: &str, is_new: bool, photo: Option<&str>) -> PersonSave {
        PersonSave {
            id: id.to_string(),
            is_new,
            name: Some("Anna".to_string()),
            notes: Some("Notiz".to_string()),
            measurements: BTreeMap::from([
                ("height".to_string(), 1.75),
                ("waist".to_string(), 0.8),
            ]),
            new_photo: photo.map(str::to_string),
            preview: photo.map(|p| p.replace(".jpg", ".preview.jpg")),
            keep_photo: photo.is_none(),
        }
    }

    /// Person + Foto + Projekt-Verknüpfung werden übertragen; Messwerte bleiben
    /// kanonisch und die Referenzen zeigen auf Person und Foto.
    #[tokio::test]
    async fn person_photo_and_project_link_roundtrip() {
        use crate::dtos::person::apply_person;
        use crate::dtos::project::{apply_project, ProjectSave};

        let a = setup().await;
        let b = setup().await;
        apply_person(&a, person_save("pe1", true, Some("person/a.jpg")))
            .await
            .unwrap();
        apply_project(
            &a,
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

        let changes =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert!(changes.iter().any(|c| c.entity == "person"));
        assert!(changes.iter().any(|c| c.entity == "file"));
        assert!(changes.iter().any(|c| c.entity == "project"));
        assert_eq!(apply_changes(&b, &changes).await.unwrap(), changes.len());

        let person = Person::find_by_id("pe1".to_string())
            .one(&b)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            person.measurements.as_deref(),
            Some(r#"{"height":1.75,"waist":0.8}"#)
        );
        let file = File::find()
            .filter(file::Column::PersonId.eq(Some("pe1".to_string())))
            .one(&b)
            .await
            .unwrap()
            .expect("synced person photo");
        assert_eq!(file.path, "person/a.jpg");
        assert_eq!(file.preview_path.as_deref(), Some("person/a.preview.jpg"));
        let project = Project::find_by_id("p1".to_string())
            .one(&b)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(project.person_id.as_deref(), Some("pe1"));
        assert_eq!(conflicts(&b).await, 0);
    }

    /// Ein Person-Grabstein entfernt beim Peer Person, Foto und Projekt-Link;
    /// die unabhängig gesendete Projekt-Änderung läuft vor dem Löschen.
    #[tokio::test]
    async fn person_delete_unlinks_project_and_removes_photo_on_peer() {
        use crate::dtos::person::{apply_person, delete_person_rows};
        use crate::dtos::project::{apply_project, ProjectSave};

        let a = setup().await;
        let b = setup().await;
        let mut save = person_save("pe1", true, Some("person/a.jpg"));
        save.keep_photo = false;
        apply_person(&a, save).await.unwrap();
        apply_project(
            &a,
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
        let first = to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        apply_changes(&b, &first).await.unwrap();
        assert!(Person::find_by_id("pe1".to_string())
            .one(&b)
            .await
            .unwrap()
            .is_some());

        let txn = a.begin().await.unwrap();
        delete_person_rows(&txn, "pe1").await.unwrap();
        txn.commit().await.unwrap();

        let second =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert!(second.iter().any(|c| c.entity == "person" && c.deleted));
        assert_eq!(apply_changes(&b, &second).await.unwrap(), second.len());

        assert!(Person::find_by_id("pe1".to_string())
            .one(&b)
            .await
            .unwrap()
            .is_none());
        assert!(File::find()
            .filter(file::Column::PersonId.eq(Some("pe1".to_string())))
            .one(&b)
            .await
            .unwrap()
            .is_none());
        let project = Project::find_by_id("p1".to_string())
            .one(&b)
            .await
            .unwrap()
            .expect("project kept");
        assert!(project.person_id.is_none());
        assert_eq!(conflicts(&b).await, 0);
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
struct PersonFields {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    measurements: Option<String>,
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectFields {
    name: String,
    size: Option<i32>,
    notes: Option<String>,
    #[serde(default)]
    person_id: Option<String>,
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
    #[serde(default)]
    person_id: Option<String>,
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
pub(super) async fn build_fields<C: ConnectionTrait>(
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
        "person" => Person::find_by_id(row_uid.to_string())
            .one(db)
            .await?
            .and_then(|m| {
                serde_json::to_value(PersonFields {
                    name: m.name,
                    measurements: crate::dtos::person::measurements_to_db(
                        &crate::dtos::person::measurements_from_db(
                            m.measurements.as_deref(),
                        ),
                    ),
                    notes: m.notes,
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
                    person_id: m.person_id,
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
                    person_id: m.person_id,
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
        "person" => {
            Person::delete_by_id(row_uid.to_string()).exec(db).await?;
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
        "person" => {
            let f: PersonFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            let measurements = crate::dtos::person::measurements_to_db(
                &crate::dtos::person::measurements_from_db(
                    f.measurements.as_deref(),
                ),
            );
            let model = person::ActiveModel {
                id: Set(row_uid.to_string()),
                name: Set(f.name),
                measurements: Set(measurements),
                notes: Set(f.notes.filter(|s| !s.trim().is_empty())),
            };
            Person::insert(model)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::column(person::Column::Id)
                        .update_columns([
                            person::Column::Name,
                            person::Column::Measurements,
                            person::Column::Notes,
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
                person_id: Set(f.person_id.filter(|s| !s.trim().is_empty())),
            };
            Project::insert(model)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::column(project::Column::Id)
                        .update_columns([
                            project::Column::Name,
                            project::Column::Size,
                            project::Column::Notes,
                            project::Column::PersonId,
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
                person_id: Set(f.person_id.filter(|s| !s.trim().is_empty())),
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
                            file::Column::PersonId,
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
