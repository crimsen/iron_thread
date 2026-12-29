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
    fabric, fabric_x_project, file, folder, kind_of_fabric, pattern,
    pattern_x_project, person,
    prelude::{
        Fabric, FabricXProject, File, Folder, KindOfFabric, Knowledge, Pattern,
        PatternXProject, Person, Project,
    },
    project,
};
use crate::error::MyError;
use crate::sync::media::is_managed_media_path;
use crate::sync::{content_hash, dominates, now_ms, vector_of};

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
    order_folder_dependencies(&mut ordered);
    let mut applied = 0usize;
    // Ordner-Moves/Grabsteine können im selben Batch von einer *anderen* Änderung
    // abhängen (vorübergehender Zyklus bzw. Kind-Grabstein noch nicht angewandt).
    // Solche Änderungen werden erneut versucht; erst ohne Fortschritt im ganzen
    // Durchlauf werden sie als echter Konflikt festgehalten.
    let mut queue = ordered;
    loop {
        let mut progress = false;
        let mut blocked: Vec<Change> = Vec::new();
        for mut change in queue.drain(..) {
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
            match merge_row(&txn, &change).await? {
                Merge::Applied => {
                    applied += 1;
                    progress = true;
                }
                Merge::Noop => {}
                Merge::Blocked => blocked.push(change),
            }
        }
        if blocked.is_empty() {
            break;
        }
        if !progress {
            // Kein Fortschritt: die verbleibenden Änderungen sind nicht auflösbar
            // → als Konflikt festhalten (nichts still verlieren).
            for change in &blocked {
                let local =
                    vector_of(&txn, &change.entity, &change.row_uid).await?;
                defer_to_local(&txn, change, &local).await?;
            }
            break;
        }
        queue = blocked;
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
///
/// Ordner stehen vor allem anderen (Upserts) bzw. zuletzt (Tombstones), damit
/// Eintrags-Moves im selben Batch ihren Ordner schon vorfinden.
fn apply_rank(change: &Change) -> (u8, u8) {
    let depth = match change.entity.as_str() {
        "folder" => 0,
        "kind_of_fabric" | "person" => 1,
        "fabric" | "project" | "pattern" | "knowledge" => 2,
        _ => 3, // file + Verknüpfungen; Unbekanntes scheitert in `merge_row`
    };
    if change.deleted {
        (1, 3 - depth)
    } else {
        (0, depth)
    }
}

/// Ordnet die Ordner-**Upserts** eines Batches abhängigkeitsgerecht: Eltern vor
/// Kindern. Ein fester Rang allein reicht nicht — ein noch fehlender
/// Ordner-Elternteil würde sonst als Konflikt festgehalten, obwohl er im selben
/// Batch mitkommt.
///
/// Ordner-**Tombstones** bleiben in ihrer Reihenfolge: sie tragen keine
/// `fields`/`parentId`, ihre Abhängigkeit (Kinder zuerst) löst die
/// Wiederholungsrunde in `apply_changes` (ein belegter Elternteil wird erneut
/// geprüft, sobald sein Kind gelöscht ist).
fn order_folder_dependencies(changes: &mut Vec<Change>) {
    let parent_of = |c: &Change| -> Option<String> {
        c.fields
            .as_ref()?
            .get("parentId")?
            .as_str()
            .map(str::to_string)
    };
    let upserts: Vec<Change> = changes
        .iter()
        .filter(|c| c.entity == "folder" && !c.deleted)
        .cloned()
        .collect();
    if upserts.is_empty() {
        return;
    }
    let tombstones: Vec<Change> = changes
        .iter()
        .filter(|c| c.entity == "folder" && c.deleted)
        .cloned()
        .collect();
    let upserts = dependency_order(upserts, &parent_of);
    changes.retain(|c| c.entity != "folder");
    changes.splice(0..0, upserts);
    changes.extend(tombstones);
}

/// Sortiert die Ordner-Upserts nach Abhängigkeit: ein Elternteil steht vor
/// seinen Kindern. Ein Zyklus bricht die Schleife ab und lässt die Reste in
/// ursprünglicher Reihenfolge stehen.
fn dependency_order(
    items: Vec<Change>,
    parent_of: &impl Fn(&Change) -> Option<String>,
) -> Vec<Change> {
    let mut pending = items;
    let mut ordered: Vec<Change> = Vec::new();
    while !pending.is_empty() {
        let pending_ids: std::collections::HashSet<String> =
            pending.iter().map(|c| c.row_uid.clone()).collect();
        let mut ready: Vec<Change> = Vec::new();
        let mut deferred: Vec<Change> = Vec::new();
        for change in pending.drain(..) {
            // Blockiert, solange ein Elternteil noch im selben Batch aussteht.
            let blocked =
                parent_of(&change).is_some_and(|p| pending_ids.contains(&p));
            if blocked {
                deferred.push(change);
            } else {
                ready.push(change);
            }
        }
        if ready.is_empty() {
            ordered.extend(deferred); // Zyklus: Rest unverändert anhängen
            break;
        }
        ordered.extend(ready);
        pending = deferred;
    }
    ordered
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

/// Ergebnis eines Merge-Versuchs.
enum Merge {
    /// Zeile wurde übernommen.
    Applied,
    /// Nichts (mehr) zu tun: idempotent, lokal neuer, paralleler Konflikt o. Ä.
    Noop,
    /// Vorläufig nicht möglich (Ordner-Reihenfolge im Batch) — im nächsten
    /// Durchlauf erneut versuchen.
    Blocked,
}

/// Kanonischer Hash des **lokal gespeicherten** Zeileninhalts.
///
/// Wird nach einem angewandten Upsert statt des Peer-Hashs gespeichert: sind die
/// eingehenden Felder normalisiert worden (leeres `folderId` → NULL, kanonisches
/// `categories`), würde der Peer-Hash sonst nicht mehr zum Inhalt passen.
async fn local_content_hash<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    row_uid: &str,
) -> Result<Option<String>, MyError> {
    Ok(build_fields(db, entity, row_uid)
        .await?
        .map(|v| content_hash(&v)))
}

/// Merged eine einzelne Zeile in der offenen Transaktion.
async fn merge_row<C: ConnectionTrait>(
    db: &C,
    change: &Change,
) -> Result<Merge, MyError> {
    let local = vector_of(db, &change.entity, &change.row_uid).await?;
    let incoming_newer = dominates(&change.vector, &local);
    let local_newer = dominates(&local, &change.vector);

    if local == change.vector {
        advance_seen(db, &change.vector).await?;
        return Ok(Merge::Noop); // idempotent
    }

    let local_meta = row_meta(db, &change.entity, &change.row_uid).await?;
    let local_deleted = local_meta
        .as_ref()
        .map(|m| m.deleted_at.is_some())
        .unwrap_or(false);
    // Felder **einmal** dekodieren und kanonisieren: die Referenzprüfung, der
    // Inhaltsvergleich und der Write nutzen dieselben normalisierten Felder.
    let normalized = match change.deleted {
        true => None,
        false => match normalize_fields(&change.entity, change.fields.as_ref())
        {
            Ok(fields) => Some(fields),
            Err(()) => {
                // Strukturell ungültiger Inhalt (z. B. kaputtes
                // `categories`-JSON): als Konflikt festhalten, nichts anwenden.
                defer_to_local(db, change, &local).await?;
                return Ok(Merge::Noop);
            }
        },
    };
    let incoming_hash = normalized.as_ref().map(content_hash);
    let local_hash = local_meta.as_ref().and_then(|m| m.content_hash.clone());
    // Gleicher **tatsächlicher** Inhalt (beide Seiten lebendig) ist keine
    // Divergenz. Verglichen wird der kanonische Hash der normalisierten Felder,
    // nicht der vom Peer behauptete Hash — sonst würde ein abweichender Inhalt
    // ohne Konflikt quittiert.
    let same_content = !change.deleted
        && !local_deleted
        && incoming_hash.is_some()
        && incoming_hash == local_hash;

    if local_newer && !incoming_newer {
        // Lokal kausal neuer → nichts übernehmen, aber Vektor angleichen.
        union_row_version(db, &change.entity, &change.row_uid, &change.vector)
            .await?;
        advance_seen(db, &change.vector).await?;
        return Ok(Merge::Noop);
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
        return Ok(Merge::Noop);
    }

    // Eingehend dominiert lokal → übernehmen (außer identischer Inhalt).
    if change.deleted
        && has_children(db, &change.entity, &change.row_uid).await?
    {
        // Ordner: ein im selben Batch mitgelieferter Kind-Grabstein kann den
        // Eltern noch leeren → erneut versuchen (sonst Scheinkonflikt und der
        // leere Elternordner bliebe für immer stehen).
        if change.entity == "folder" {
            return Ok(Merge::Blocked);
        }
        // Sonst würde die Kaskade lokal geänderte Kinder mitlöschen → erhalten
        // und als Konflikt festhalten.
        defer_to_local(db, change, &local).await?;
        return Ok(Merge::Noop);
    }

    if change.deleted {
        delete_payload(db, &change.entity, &change.row_uid).await?;
    } else if !same_content {
        // Referenz-/Existenzprüfung auf den **normalisierten** Feldern (ein per
        // Whitespace „verunstaltetes" `folderId` trifft so den echten Ordner).
        let normalized_change = Change {
            fields: normalized.clone(),
            ..change.clone()
        };
        if let Some(parent) = missing_parent(db, &normalized_change).await? {
            // Der Elternteil kann im selben Batch noch eintreffen → erneut
            // versuchen; fehlt er endgültig, wird er unten zum Konflikt.
            log::debug!(
                "defer {} {}: parent {parent} not applied yet",
                change.entity,
                change.row_uid
            );
            return Ok(Merge::Blocked);
        }
        let written = apply_payload(
            db,
            &change.entity,
            &change.row_uid,
            normalized.as_ref(),
        )
        .await?;
        if !written {
            // Abgelehnt (Scope/Zyklus/fremder Pfad): **nicht** als aktuellen
            // Inhalt buchen. Ein Ordner-Move kann im selben Batch noch auflösbar
            // sein; alles andere wird als Konflikt festgehalten.
            if change.entity == "folder" {
                return Ok(Merge::Blocked);
            }
            defer_to_local(db, change, &local).await?;
            return Ok(Merge::Noop);
        }
    }

    // Bei einem Grabstein bleibt der leere Peer-Hash; sonst den kanonischen Hash
    // des tatsächlich gespeicherten Inhalts ablegen.
    let stored_hash = if change.deleted {
        change.content_hash.clone()
    } else {
        local_content_hash(db, &change.entity, &change.row_uid).await?
    };
    set_row_meta(
        db,
        &change.entity,
        &change.row_uid,
        stored_hash.as_deref(),
        change.deleted,
    )
    .await?;
    union_row_version(db, &change.entity, &change.row_uid, &change.vector)
        .await?;
    advance_seen(db, &change.vector).await?;
    Ok(Merge::Applied)
}

/// Hält die eingehende Fassung als Konflikt fest, ohne sie zu übernehmen.
///
/// Nur die **Dedup-Sicht** (`device_seen`) wird fortgeschrieben, damit dieselbe
/// Änderung nicht immer wieder gemeldet wird. Die abgelehnte Peer-Version darf
/// **nicht** in `row_version` landen: sonst trüge ein weitergegebenes Abbild der
/// lokal behaltenen Zeile den Vektor des Peer-Grabsteins, und ein drittes Gerät
/// würde den echten Grabstein als Dublette verwerfen (A→B→C).
async fn defer_to_local<C: ConnectionTrait>(
    db: &C,
    change: &Change,
    local: &BTreeMap<String, i64>,
) -> Result<(), MyError> {
    record_conflict(db, change, local).await?;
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
        "knowledge" => &[("file", "knowledge_id")],
        // Ein belegter Ordner (Unterordner oder Eintrag, auch versteckte Stoffe)
        // darf nicht gelöscht werden.
        "folder" => &[
            ("folder", "parent_id"),
            ("fabric", "folder_id"),
            ("pattern", "folder_id"),
            ("project", "folder_id"),
            ("person", "folder_id"),
            ("knowledge", "folder_id"),
        ],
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
        "folder" => {
            if let Some(id) = get("parentId") {
                out.push(("folder", id));
            }
        }
        "fabric" => {
            if let Some(id) = get("kindOfFabricId") {
                out.push(("kind_of_fabric", id));
            }
            if let Some(id) = get("folderId") {
                out.push(("folder", id));
            }
        }
        "project" => {
            if let Some(id) = get("personId") {
                out.push(("person", id));
            }
            if let Some(id) = get("folderId") {
                out.push(("folder", id));
            }
        }
        "pattern" | "person" | "knowledge" => {
            if let Some(id) = get("folderId") {
                out.push(("folder", id));
            }
        }
        "file" => {
            for (key, table) in [
                ("patternId", "pattern"),
                ("fabricId", "fabric"),
                ("projectId", "project"),
                ("personId", "person"),
                ("knowledgeId", "knowledge"),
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

/// Prüft die Elternkette eines Ordner-Upserts: Der Elternteil muss existieren,
/// denselben Scope haben und darf kein Nachfahre des Ordners sein (Zyklus).
/// `false` = ablehnen.
async fn folder_parent_ok<C: ConnectionTrait>(
    db: &C,
    child_id: &str,
    parent_id: &str,
    scope: &str,
) -> Result<bool, MyError> {
    let mut current = Some(parent_id.to_string());
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = current {
        if id == child_id || !seen.insert(id.clone()) {
            return Ok(false); // eigener/wiederholter Vorfahre → Zyklus
        }
        let Some(parent) = Folder::find_by_id(id).one(db).await? else {
            return Ok(false); // Elternteil fehlt
        };
        if parent.scope.as_str() != scope {
            return Ok(false); // Scope-Wechsel entlang der Kette
        }
        current = parent.parent_id;
    }
    Ok(true)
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

    async fn relay(
        from: &DatabaseConnection,
        to: &DatabaseConnection,
    ) -> Vec<Change> {
        let batch = to_send(from, &device_seen(to).await.unwrap())
            .await
            .unwrap();
        apply_changes(to, &batch).await.unwrap();
        batch
    }

    async fn knowledge_file(
        db: &DatabaseConnection,
        parent: &str,
    ) -> file::Model {
        let id = crate::utils::new_uuid();
        let row = file::ActiveModel {
            id: Set(id.clone()),
            knowledge_id: Set(Some(parent.into())),
            path: Set(format!("knowledge/{id}.pdf")),
            is_main: Set(false),
            ..Default::default()
        }
        .insert(db)
        .await
        .unwrap();
        crate::sync::record_change(
            db,
            "file",
            &id,
            &crate::sync::file_content_hash(&row),
        )
        .await
        .unwrap();
        row
    }

    async fn knowledge_entry(
        db: &DatabaseConnection,
    ) -> crate::dtos::knowledge::KnowledgeDTO {
        crate::dtos::knowledge::save_knowledge(
            db,
            std::path::Path::new("/"),
            crate::dtos::knowledge::KnowledgeDTO {
                name: "Instructions".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn knowledge_sync_concurrent_attachments_and_parent_tombstone_relay()
    {
        use crate::dtos::knowledge::delete_knowledge;
        let (a, b, c) = (setup().await, setup().await, setup().await);
        let entry = knowledge_entry(&a).await;
        relay(&a, &b).await;

        let a_file = knowledge_file(&a, &entry.id).await;
        let b_file = knowledge_file(&b, &entry.id).await;
        relay(&a, &b).await;
        relay(&b, &a).await;
        relay(&b, &c).await;
        for db in [&a, &b, &c] {
            assert_eq!(
                File::find()
                    .filter(file::Column::KnowledgeId.eq(&entry.id))
                    .count(db)
                    .await
                    .unwrap(),
                2
            );
            assert_eq!(conflicts(db).await, 0);
        }

        // A deletes the entry and both known attachments while B adds a third.
        let b_new = knowledge_file(&b, &entry.id).await;
        let live_parent_vector =
            vector_of(&b, "knowledge", &entry.id).await.unwrap();
        delete_knowledge(&a, entry.id.clone()).await.unwrap();
        let tombstones = relay(&a, &b).await;
        assert_eq!(tombstones.len(), 3);
        assert!(tombstones.iter().all(|change| change.deleted));
        assert!(File::find_by_id(a_file.id).one(&b).await.unwrap().is_none());
        assert!(File::find_by_id(b_file.id).one(&b).await.unwrap().is_none());
        assert!(File::find_by_id(b_new.id.clone())
            .one(&b)
            .await
            .unwrap()
            .is_some());
        assert_eq!(conflicts(&b).await, 1);
        assert_eq!(
            vector_of(&b, "knowledge", &entry.id).await.unwrap(),
            live_parent_vector
        );
        assert_eq!(apply_changes(&b, &tombstones).await.unwrap(), 0);
        assert_eq!(conflicts(&b).await, 1);
        assert!(to_send(&a, &device_seen(&b).await.unwrap())
            .await
            .unwrap()
            .is_empty());

        // C can receive A's real tombstones and delete in the absence of B's
        // third attachment. A (deleted parent) rejects B's new child.
        relay(&a, &c).await;
        assert!(Knowledge::find_by_id(entry.id.clone())
            .one(&c)
            .await
            .unwrap()
            .is_none());
        relay(&b, &a).await;
        assert!(File::find_by_id(b_new.id).one(&a).await.unwrap().is_none());
        assert_eq!(conflicts(&a).await, 1);
    }

    #[tokio::test]
    async fn knowledge_sync_rejects_bad_file_owners_and_preserves_legacy_hashes(
    ) {
        let (a, b) = (setup().await, setup().await);
        let entry = knowledge_entry(&a).await;
        let other_entry = knowledge_entry(&a).await;
        apply_fabric(&a, fabric("legacy", true, "Existing fabric"))
            .await
            .unwrap();
        let row = knowledge_file(&a, &entry.id).await;
        let first = relay(&a, &b).await;
        let mut bad_folder = first
            .iter()
            .find(|c| c.entity == "knowledge" && c.row_uid == entry.id)
            .unwrap()
            .clone();
        *bad_folder.vector.values_mut().next().unwrap() += 1000;
        bad_folder.fields.as_mut().unwrap()["folderId"] =
            serde_json::json!({"not":"a string"});
        assert_eq!(apply_changes(&b, &[bad_folder]).await.unwrap(), 0);
        assert_eq!(conflicts(&b).await, 1);
        let good = first.into_iter().find(|c| c.entity == "file").unwrap();
        assert_eq!(
            good.content_hash.as_deref(),
            Some(crate::sync::file_content_hash(&row).as_str())
        );
        for (i, fields) in [
            serde_json::json!({"knowledgeId": "missing"}),
            serde_json::json!({"knowledgeId": "legacy"}),
            serde_json::json!({"fabricId": "legacy"}),
            serde_json::json!({"knowledgeId": 99}),
            serde_json::json!({"isMain": true}),
            serde_json::json!({"path": "pattern/a.pdf"}),
            serde_json::json!({"knowledgeId": other_entry.id}),
        ]
        .into_iter()
        .enumerate()
        {
            let mut change = good.clone();
            *change.vector.values_mut().next().unwrap() += i as i64 + 100;
            let payload =
                change.fields.as_mut().unwrap().as_object_mut().unwrap();
            payload.extend(fields.as_object().unwrap().clone());
            assert_eq!(apply_changes(&b, &[change]).await.unwrap(), 0);
        }
        assert_eq!(vector_of(&b, "file", &row.id).await.unwrap(), good.vector);
        assert_eq!(
            File::find_by_id(row.id)
                .one(&b)
                .await
                .unwrap()
                .unwrap()
                .knowledge_id,
            Some(entry.id)
        );

        // A row with no knowledge parent must still hash exactly like the old schema.
        let old = file::ActiveModel {
            id: Set("old".into()),
            path: Set("fabric/old.jpg".into()),
            fabric_id: Set(Some("legacy".into())),
            is_main: Set(true),
            ..Default::default()
        }
        .insert(&a)
        .await
        .unwrap();
        let legacy = serde_json::json!({
            "path": "fabric/old.jpg", "previewPath": null, "displayName": null,
            "patternId": null, "fabricId": "legacy", "projectId": null,
            "personId": null, "isMain": true
        });
        assert_eq!(crate::sync::file_content_hash(&old), content_hash(&legacy));
        assert_eq!(
            build_fields(&a, "file", &old.id).await.unwrap(),
            Some(legacy)
        );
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
            knowledge_id: Set(None),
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

    /// Ordner + Move: Ein Muster wird in einen Ordner gelegt und überträgt sich
    /// samt Zuordnung auf das zweite Gerät.
    #[tokio::test]
    async fn folder_and_move_transfer_to_the_peer() {
        use crate::dtos::folder::{move_entry, save_folder};

        let a = setup().await;
        let b = setup().await;
        let folder = save_folder(
            &a,
            None,
            "pattern".to_string(),
            "Kinder".to_string(),
            None,
        )
        .await
        .unwrap();
        a.execute_unprepared(
            "INSERT INTO pattern (id, name) VALUES ('pat1', 'M')",
        )
        .await
        .unwrap();
        move_entry(
            &a,
            "pattern".to_string(),
            "pat1".to_string(),
            Some(folder.id.clone()),
        )
        .await
        .unwrap();

        let changes =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert!(changes.iter().any(|c| c.entity == "folder"));
        assert!(changes.iter().any(|c| c.entity == "pattern"));
        assert_eq!(apply_changes(&b, &changes).await.unwrap(), changes.len());

        assert!(
            Folder::find_by_id(folder.id.clone())
                .one(&b)
                .await
                .unwrap()
                .is_some(),
            "Ordner übertragen"
        );
        let pattern = Pattern::find_by_id("pat1".to_string())
            .one(&b)
            .await
            .unwrap()
            .expect("Muster übertragen");
        assert_eq!(pattern.folder_id.as_deref(), Some(folder.id.as_str()));
        assert_eq!(conflicts(&b).await, 0);
    }

    /// Ein Ordner-Grabstein mit einem noch vorhandenen Kind wird zum Konflikt;
    /// der belegte Ordner samt Kind bleibt beim Peer erhalten.
    #[tokio::test]
    async fn folder_tombstone_with_a_child_is_a_conflict_and_keeps_it() {
        use crate::dtos::folder::save_folder;

        let a = setup().await;
        let b = setup().await;
        let parent = save_folder(
            &a,
            None,
            "pattern".to_string(),
            "Eltern".to_string(),
            None,
        )
        .await
        .unwrap();
        let child = save_folder(
            &a,
            None,
            "pattern".to_string(),
            "Kind".to_string(),
            Some(parent.id.clone()),
        )
        .await
        .unwrap();
        let first = to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        apply_changes(&b, &first).await.unwrap();
        assert!(Folder::find_by_id(parent.id.clone())
            .one(&b)
            .await
            .unwrap()
            .is_some());

        // A setzt einen Grabstein auf den belegten Eltern-Ordner, obwohl das Kind
        // bleibt (hartes Löschen würde der FK verbieten; hier zählt die Änderung).
        crate::sync::mark_deleted(&a, "folder", &parent.id)
            .await
            .unwrap();

        let second =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert!(second.iter().any(|c| c.entity == "folder" && c.deleted));
        apply_changes(&b, &second).await.unwrap();

        assert!(
            Folder::find_by_id(parent.id.clone())
                .one(&b)
                .await
                .unwrap()
                .is_some(),
            "belegter Ordner bleibt"
        );
        assert!(Folder::find_by_id(child.id)
            .one(&b)
            .await
            .unwrap()
            .is_some());
        assert_eq!(conflicts(&b).await, 1);
    }

    /// A→B→C: Behält B eine Zeile lokal (hier ein belegter Ordner), darf die
    /// **abgelehnte** Grabstein-Version nicht in `row_version` wandern. Sonst
    /// gibt B das lebende Abbild samt Grabstein-Vektor weiter, und C verwirft den
    /// echten Grabstein als Dublette (der Ordner bliebe für immer stehen).
    #[tokio::test]
    async fn deferred_tombstone_does_not_poison_the_relay() {
        use crate::dtos::folder::{delete_folder, save_folder};

        let a = setup().await;
        let b = setup().await;
        let c = setup().await;

        // A legt X an; B kennt X.
        let x = save_folder(&a, None, "pattern".into(), "X".into(), None)
            .await
            .unwrap();
        let first = to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        apply_changes(&b, &first).await.unwrap();

        // B hängt ein lokales Kind unter X.
        let child = save_folder(
            &b,
            None,
            "pattern".into(),
            "Kind".into(),
            Some(x.id.clone()),
        )
        .await
        .unwrap();
        let b_vector_before = vector_of(&b, "folder", &x.id).await.unwrap();

        // A setzt einen Grabstein auf den (bei A leeren) Ordner X.
        crate::sync::mark_deleted(&a, "folder", &x.id)
            .await
            .unwrap();
        Folder::delete_by_id(x.id.clone()).exec(&a).await.unwrap();

        // A→B: B behält X (lokales Kind) → Konflikt, kein Vektor-Merge.
        let second =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        apply_changes(&b, &second).await.unwrap();
        assert!(
            Folder::find_by_id(x.id.clone())
                .one(&b)
                .await
                .unwrap()
                .is_some(),
            "B behält den belegten Ordner"
        );
        assert_eq!(conflicts(&b).await, 1);
        assert_eq!(
            vector_of(&b, "folder", &x.id).await.unwrap(),
            b_vector_before,
            "abgelehnter Grabstein nicht in den Zeilen-Vektor übernommen"
        );

        // B wird wieder leer, liefert X (lebend) + Kind-Grabstein an C; C hat
        // danach X **ohne** Kind.
        delete_folder(&b, child.id.clone()).await.unwrap();
        let third = to_send(&b, &device_seen(&c).await.unwrap()).await.unwrap();
        apply_changes(&c, &third).await.unwrap();
        assert!(
            Folder::find_by_id(x.id.clone())
                .one(&c)
                .await
                .unwrap()
                .is_some(),
            "C kennt X lebend (von B)"
        );

        // A→C: der echte Grabstein muss ankommen **und** greifen.
        let fourth =
            to_send(&a, &device_seen(&c).await.unwrap()).await.unwrap();
        assert!(
            fourth.iter().any(|ch| ch.entity == "folder"
                && ch.row_uid == x.id
                && ch.deleted),
            "der echte Grabstein wird an C gesendet"
        );
        apply_changes(&c, &fourth).await.unwrap();
        assert!(
            Folder::find_by_id(x.id.clone())
                .one(&c)
                .await
                .unwrap()
                .is_none(),
            "C wendet den echten Grabstein an"
        );
    }

    /// Ein per Whitespace „verunstaltetes" `folderId` wird kanonisiert, **bevor**
    /// die Referenzprüfung läuft — sonst entstünde dafür ein Scheinkonflikt.
    #[tokio::test]
    async fn inbound_folder_id_is_trimmed_before_the_reference_check() {
        use crate::dtos::folder::save_folder;

        let b = setup().await;
        let folder = save_folder(&b, None, "pattern".into(), "F".into(), None)
            .await
            .unwrap();
        let change = Change {
            entity: "pattern".to_string(),
            row_uid: "patws".to_string(),
            fields: Some(serde_json::json!({
                "name": "Muster",
                "designer": null,
                "price": null,
                "sizes": null,
                "notes": null,
                "categories": null,
                "folderId": format!("  {}  ", folder.id),
            })),
            vector: BTreeMap::from([("peer".to_string(), 1)]),
            content_hash: Some("h".to_string()),
            deleted: false,
        };

        assert_eq!(apply_changes(&b, &[change]).await.unwrap(), 1);
        let pattern = Pattern::find_by_id("patws".to_string())
            .one(&b)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(pattern.folder_id.as_deref(), Some(folder.id.as_str()));
        assert_eq!(conflicts(&b).await, 0, "kein Scheinkonflikt");
    }

    /// Strukturell ungültiges `categories`-JSON ist ein Konflikt (nicht still
    /// `NULL`), eine leere Liste dagegen gültig und kein Konflikt.
    #[tokio::test]
    async fn invalid_incoming_categories_are_a_conflict() {
        let b = setup().await;
        let bad = Change {
            entity: "pattern".to_string(),
            row_uid: "patbad".to_string(),
            fields: Some(serde_json::json!({
                "name": "Muster",
                "designer": null,
                "price": null,
                "sizes": null,
                "notes": null,
                "categories": "not json",
                "folderId": null,
            })),
            vector: BTreeMap::from([("peer".to_string(), 1)]),
            content_hash: Some("h".to_string()),
            deleted: false,
        };
        assert_eq!(apply_changes(&b, &[bad]).await.unwrap(), 0);
        assert!(
            Pattern::find_by_id("patbad".to_string())
                .one(&b)
                .await
                .unwrap()
                .is_none(),
            "ungültige Tags nicht als akzeptiertes Löschen verbucht"
        );
        assert_eq!(conflicts(&b).await, 1);

        let empty = Change {
            entity: "pattern".to_string(),
            row_uid: "patempty".to_string(),
            fields: Some(serde_json::json!({
                "name": "Muster",
                "designer": null,
                "price": null,
                "sizes": null,
                "notes": null,
                "categories": "[]",
                "folderId": null,
            })),
            vector: BTreeMap::from([("peer".to_string(), 2)]),
            content_hash: Some("h2".to_string()),
            deleted: false,
        };
        assert_eq!(apply_changes(&b, &[empty]).await.unwrap(), 1);
        assert_eq!(
            conflicts(&b).await,
            1,
            "leere Tags kein zusätzlicher Konflikt"
        );
    }

    /// Ein Eltern- und ein Kind-Ordner-Grabstein im **selben** Batch löschen
    /// beide; der zuerst gelieferte Eltern-Grabstein wird nach dem Löschen des
    /// Kindes erneut geprüft (kein Scheinkonflikt, kein liegenbleibender Ordner).
    #[tokio::test]
    async fn batched_parent_and_child_folder_delete_applies_without_conflict() {
        use crate::dtos::folder::{delete_folder, save_folder};

        let a = setup().await;
        let b = setup().await;
        let parent = save_folder(
            &a,
            None,
            "pattern".to_string(),
            "Eltern".to_string(),
            None,
        )
        .await
        .unwrap();
        let child = save_folder(
            &a,
            None,
            "pattern".to_string(),
            "Kind".to_string(),
            Some(parent.id.clone()),
        )
        .await
        .unwrap();
        let first = to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        apply_changes(&b, &first).await.unwrap();
        assert_eq!(conflicts(&b).await, 0);

        // Kind zuerst (leer), dann der nun leere Eltern-Ordner.
        delete_folder(&a, child.id.clone()).await.unwrap();
        delete_folder(&a, parent.id.clone()).await.unwrap();

        let mut second =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert_eq!(
            second.iter().filter(|c| c.entity == "folder").count(),
            2,
            "zwei Ordner-Grabsteine"
        );
        // Eltern-Grabstein zuerst liefern: der Kind-Grabstein im selben Batch
        // muss ihn auflösen.
        second.sort_by_key(|c| if c.row_uid == parent.id { 0 } else { 1 });
        assert_eq!(apply_changes(&b, &second).await.unwrap(), 2);
        assert!(
            Folder::find_by_id(parent.id.clone())
                .one(&b)
                .await
                .unwrap()
                .is_none(),
            "Eltern-Ordner gelöscht"
        );
        assert!(
            Folder::find_by_id(child.id.clone())
                .one(&b)
                .await
                .unwrap()
                .is_none(),
            "Kind-Ordner gelöscht"
        );
        assert_eq!(conflicts(&b).await, 0, "kein falscher Konflikt");
    }

    /// Ein gültiger Batch-Move, bei dem ein **unveränderter** Zwischenordner
    /// nicht im Batch liegt: der neue Elternteil bildet vorübergehend einen
    /// Zyklus, den erst ein anderer Move im selben Batch auflöst. Beide Moves
    /// werden angewandt, kein Scheinkonflikt.
    #[tokio::test]
    async fn batched_move_with_unchanged_intermediate_folder_applies() {
        use crate::dtos::folder::save_folder;

        let a = setup().await;
        let b = setup().await;
        // X (Wurzel) → M (Kind von X) → P (Kind von M).
        let x =
            save_folder(&a, None, "pattern".to_string(), "X".to_string(), None)
                .await
                .unwrap();
        let m = save_folder(
            &a,
            None,
            "pattern".to_string(),
            "M".to_string(),
            Some(x.id.clone()),
        )
        .await
        .unwrap();
        let p = save_folder(
            &a,
            None,
            "pattern".to_string(),
            "P".to_string(),
            Some(m.id.clone()),
        )
        .await
        .unwrap();
        let first = to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert_eq!(apply_changes(&b, &first).await.unwrap(), first.len());

        // A verschiebt M an die Wurzel und X unter P (lokal gültig, in dieser
        // Reihenfolge). Endbaum: Wurzel → M → P → X; P bleibt unverändert.
        save_folder(
            &a,
            Some(m.id.clone()),
            "pattern".to_string(),
            "M".to_string(),
            None,
        )
        .await
        .unwrap();
        save_folder(
            &a,
            Some(x.id.clone()),
            "pattern".to_string(),
            "X".to_string(),
            Some(p.id.clone()),
        )
        .await
        .unwrap();

        let mut second =
            to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        // X (neuer Elternteil P, P nicht im Batch) **vor** M liefern: der Move
        // von X sähe P → M → X als vorübergehenden Zyklus, den erst der M-Move
        // auflöst.
        second.sort_by_key(|c| if c.row_uid == x.id { 0 } else { 1 });
        assert_eq!(
            apply_changes(&b, &second).await.unwrap(),
            2,
            "beide Moves werden angewandt"
        );
        assert_eq!(conflicts(&b).await, 0, "kein Scheinkonflikt");

        let m_row = Folder::find_by_id(m.id.clone())
            .one(&b)
            .await
            .unwrap()
            .unwrap();
        let x_row = Folder::find_by_id(x.id.clone())
            .one(&b)
            .await
            .unwrap()
            .unwrap();
        assert!(m_row.parent_id.is_none(), "M an der Wurzel");
        assert_eq!(
            x_row.parent_id.as_deref(),
            Some(p.id.as_str()),
            "X unter P"
        );
    }

    /// Ein eingehendes `folderId` mit fremdem Scope (Muster → Stoff-Ordner) wird
    /// als Konflikt festgehalten statt still übernommen.
    #[tokio::test]
    async fn peer_folder_id_with_wrong_scope_is_a_conflict() {
        use crate::dtos::folder::save_folder;

        let b = setup().await;
        let fabric_folder = save_folder(
            &b,
            None,
            "fabric".to_string(),
            "Stoffe".to_string(),
            None,
        )
        .await
        .unwrap();

        let change = Change {
            entity: "pattern".to_string(),
            row_uid: "patx".to_string(),
            fields: Some(serde_json::json!({
                "name": "Muster",
                "designer": null,
                "price": null,
                "sizes": null,
                "notes": null,
                "categories": null,
                "folderId": fabric_folder.id,
            })),
            vector: BTreeMap::from([("peer".to_string(), 1)]),
            content_hash: Some("h".to_string()),
            deleted: false,
        };

        assert_eq!(apply_changes(&b, &[change]).await.unwrap(), 0);
        assert!(
            Pattern::find_by_id("patx".to_string())
                .one(&b)
                .await
                .unwrap()
                .is_none(),
            "fremde Zuordnung nicht übernommen"
        );
        assert_eq!(conflicts(&b).await, 1, "ungültige Zuordnung als Konflikt");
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder_id: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct KnowledgeFields {
    name: String,
    notes: Option<String>,
    folder_id: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectFields {
    name: String,
    size: Option<i32>,
    notes: Option<String>,
    #[serde(default)]
    person_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder_id: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PatternFields {
    name: Option<String>,
    designer: Option<String>,
    price: Option<f32>,
    sizes: Option<String>,
    notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    categories: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder_id: Option<String>,
}

/// Felder eines Ordners. `parentId` ist immer enthalten (`null` = Wurzel).
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FolderFields {
    scope: String,
    name: String,
    #[serde(default)]
    parent_id: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    knowledge_id: Option<String>,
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

/// Kanonisiert ein eingehendes `folderId`: leer/whitespace → NULL, sonst
/// getrimmt (wie der lokale Speicherpfad), damit gespeicherter Inhalt und
/// Content-Hash zusammenpassen.
fn canonical_folder_id(id: Option<String>) -> Option<String> {
    id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Dekodiert und normalisiert die semantischen Felder eines Changes **einmal**:
/// `folderId` wird getrimmt (leer → Schlüssel entfernt, wie `build_fields`),
/// `categories` (nur `pattern`) kanonisiert.
///
/// `Err(())` = strukturell ungültig (kein JSON-Objekt bzw. kaputtes
/// `categories`-JSON) → der Aufrufer behandelt das als Konflikt. Der
/// zurückgegebene Wert ist mit `build_fields` hash-kompatibel.
fn normalize_fields(entity: &str, fields: Option<&Json>) -> Result<Json, ()> {
    let mut value = fields.cloned().ok_or(())?;
    let Some(obj) = value.as_object_mut() else {
        return Err(());
    };
    if matches!(
        entity,
        "fabric" | "pattern" | "project" | "person" | "knowledge"
    ) {
        if entity == "knowledge"
            && obj
                .get("folderId")
                .is_some_and(|id| !id.is_null() && !id.is_string())
        {
            return Err(());
        }
        match canonical_folder_id(
            obj.get("folderId")
                .and_then(Json::as_str)
                .map(str::to_string),
        ) {
            Some(id) => {
                obj.insert("folderId".to_string(), Json::String(id));
            }
            None => {
                obj.remove("folderId");
            }
        }
    }
    if entity == "file" {
        match obj.get("knowledgeId") {
            None => (),
            Some(Json::Null) => {
                obj.remove("knowledgeId");
            }
            Some(Json::String(id)) if !id.trim().is_empty() => (),
            _ => return Err(()),
        }
    }
    if entity == "knowledge" {
        let name = obj
            .get("name")
            .and_then(Json::as_str)
            .and_then(crate::dtos::knowledge::normalized_name)
            .ok_or(())?;
        obj.insert("name".to_owned(), Json::String(name.to_owned()));
        match obj.get("notes") {
            Some(Json::String(notes))
                if crate::dtos::knowledge::normalized_notes(Some(notes))
                    .is_some() => {}
            Some(Json::String(_) | Json::Null) | None => {
                obj.insert("notes".to_owned(), Json::Null);
            }
            _ => return Err(()),
        }
    }
    if entity == "pattern" {
        let raw = obj
            .get("categories")
            .and_then(Json::as_str)
            .map(str::to_string);
        match crate::dtos::pattern::canonicalize_categories_checked(
            raw.as_deref(),
        ) {
            Ok(Some(json)) => {
                obj.insert("categories".to_string(), Json::String(json));
            }
            Ok(None) => {
                obj.remove("categories");
            }
            Err(()) => return Err(()),
        }
    }
    Ok(value)
}

/// Prüft das `folderId` eines Eintrags gegen dessen festen Scope. `false`, wenn
/// der Ordner fehlt oder zu einer anderen Liste gehört (ungültige Zuordnung).
async fn entry_folder_ok<C: ConnectionTrait>(
    db: &C,
    folder_id: Option<&str>,
    scope: &str,
) -> Result<bool, MyError> {
    match folder_id {
        Some(fid) => {
            crate::dtos::folder::folder_scope_matches(db, fid, scope).await
        }
        None => Ok(true),
    }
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
                    folder_id: m.folder_id,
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
                    folder_id: m.folder_id,
                })
                .ok()
            }),
        "knowledge" => Knowledge::find_by_id(row_uid.to_string())
            .one(db)
            .await?
            .map(|m| crate::dtos::knowledge::knowledge_fields(&m)),
        "project" => Project::find_by_id(row_uid.to_string())
            .one(db)
            .await?
            .and_then(|m| {
                serde_json::to_value(ProjectFields {
                    name: m.name,
                    size: m.size,
                    notes: m.notes,
                    person_id: m.person_id,
                    folder_id: m.folder_id,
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
                    categories: m.categories,
                    folder_id: m.folder_id,
                })
                .ok()
            }),
        "folder" => Folder::find_by_id(row_uid.to_string())
            .one(db)
            .await?
            .and_then(|m| {
                serde_json::to_value(FolderFields {
                    scope: m.scope,
                    name: m.name,
                    parent_id: m.parent_id,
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
                    knowledge_id: m.knowledge_id,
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
        "knowledge" => {
            Knowledge::delete_by_id(row_uid.to_string())
                .exec(db)
                .await?;
        }
        "folder" => {
            Folder::delete_by_id(row_uid.to_string()).exec(db).await?;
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
/// (Upsert ohne Cascade-Effekt auf Kinder). `false`, wenn der Peer-Inhalt
/// abgelehnt wurde (fremde Medienpfade, unbekannter/wechselnder Ordner-Scope,
/// leerer Ordnername, ungültiges `folderId`, Ordner-Zyklus).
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
            let folder_id = canonical_folder_id(f.folder_id);
            if !entry_folder_ok(db, folder_id.as_deref(), "fabric").await? {
                log::warn!(
                    "reject fabric {row_uid}: folder {:?} scope mismatch",
                    folder_id
                );
                return Ok(false);
            }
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
                folder_id: Set(folder_id),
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
                            fabric::Column::FolderId,
                        ])
                        .to_owned(),
                )
                .exec(db)
                .await?;
        }
        "person" => {
            let f: PersonFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            let folder_id = canonical_folder_id(f.folder_id);
            if !entry_folder_ok(db, folder_id.as_deref(), "person").await? {
                log::warn!(
                    "reject person {row_uid}: folder {:?} scope mismatch",
                    folder_id
                );
                return Ok(false);
            }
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
                folder_id: Set(folder_id),
            };
            Person::insert(model)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::column(person::Column::Id)
                        .update_columns([
                            person::Column::Name,
                            person::Column::Measurements,
                            person::Column::Notes,
                            person::Column::FolderId,
                        ])
                        .to_owned(),
                )
                .exec(db)
                .await?;
        }
        "knowledge" => {
            let f: KnowledgeFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            let folder_id = canonical_folder_id(f.folder_id);
            if f.name.trim().is_empty()
                || !entry_folder_ok(db, folder_id.as_deref(), "knowledge")
                    .await?
            {
                return Ok(false);
            }
            use crate::entities::knowledge::{ActiveModel, Column};
            Knowledge::insert(ActiveModel {
                id: Set(row_uid.to_string()),
                name: Set(f.name.trim().to_owned()),
                notes: Set(f.notes.filter(|s| !s.trim().is_empty())),
                folder_id: Set(folder_id),
            })
            .on_conflict(
                sea_orm::sea_query::OnConflict::column(Column::Id)
                    .update_columns([
                        Column::Name,
                        Column::Notes,
                        Column::FolderId,
                    ])
                    .to_owned(),
            )
            .exec(db)
            .await?;
        }
        "project" => {
            let f: ProjectFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            let folder_id = canonical_folder_id(f.folder_id);
            if !entry_folder_ok(db, folder_id.as_deref(), "project").await? {
                log::warn!(
                    "reject project {row_uid}: folder {:?} scope mismatch",
                    folder_id
                );
                return Ok(false);
            }
            let model = project::ActiveModel {
                id: Set(row_uid.to_string()),
                name: Set(f.name),
                size: Set(f.size),
                notes: Set(f.notes),
                person_id: Set(f.person_id.filter(|s| !s.trim().is_empty())),
                folder_id: Set(folder_id),
            };
            Project::insert(model)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::column(project::Column::Id)
                        .update_columns([
                            project::Column::Name,
                            project::Column::Size,
                            project::Column::Notes,
                            project::Column::PersonId,
                            project::Column::FolderId,
                        ])
                        .to_owned(),
                )
                .exec(db)
                .await?;
        }
        "pattern" => {
            let f: PatternFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            let folder_id = canonical_folder_id(f.folder_id);
            if !entry_folder_ok(db, folder_id.as_deref(), "pattern").await? {
                log::warn!(
                    "reject pattern {row_uid}: folder {:?} scope mismatch",
                    folder_id
                );
                return Ok(false);
            }
            // `categories` sind in `merge_row`/`normalize_fields` bereits
            // kanonisiert (ungültiges JSON wurde dort zum Konflikt).
            let categories = f.categories;
            let model = pattern::ActiveModel {
                id: Set(row_uid.to_string()),
                name: Set(f.name),
                designer: Set(f.designer),
                price: Set(f.price),
                sizes: Set(f.sizes),
                notes: Set(f.notes),
                categories: Set(categories),
                folder_id: Set(folder_id),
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
                            pattern::Column::Categories,
                            pattern::Column::FolderId,
                        ])
                        .to_owned(),
                )
                .exec(db)
                .await?;
        }
        "folder" => {
            let f: FolderFields =
                serde_json::from_value(fields.clone()).map_err(json_err)?;
            // Dieselben Prüfungen wie der lokale Schreibpfad (`save_folder`):
            // unbekannter Scope und leerer Name werden abgelehnt.
            if let Err(e) =
                crate::dtos::folder::validate_folder(&f.scope, &f.name)
            {
                log::warn!("reject folder {row_uid}: {e}");
                return Ok(false);
            }
            // Scope ist unveränderlich: nur derselbe Ordner wird umbenannt/verschoben.
            if let Some(local) =
                Folder::find_by_id(row_uid.to_string()).one(db).await?
            {
                if local.scope != f.scope {
                    log::warn!(
                        "reject folder {row_uid}: scope change {} -> {}",
                        local.scope,
                        f.scope
                    );
                    return Ok(false);
                }
            }
            // Zyklenschutz direkt vor dem Upsert (gleiche Transaktion): fehlender
            // Elternteil, Scope-Wechsel oder eigener Nachfahre werden abgelehnt.
            if let Some(parent_id) = &f.parent_id {
                if !folder_parent_ok(db, row_uid, parent_id, &f.scope).await? {
                    log::warn!(
                        "reject folder {row_uid}: invalid parent {parent_id}"
                    );
                    return Ok(false);
                }
            }
            let model = folder::ActiveModel {
                id: Set(row_uid.to_string()),
                scope: Set(f.scope),
                name: Set(f.name.trim().to_string()),
                parent_id: Set(f.parent_id),
            };
            Folder::insert(model)
                .on_conflict(
                    sea_orm::sea_query::OnConflict::column(folder::Column::Id)
                        .update_columns([
                            folder::Column::Name,
                            folder::Column::ParentId,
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
            let knowledge_path = crate::dtos::knowledge::is_knowledge_media;
            if f.knowledge_id.is_some() {
                if f.is_main
                    || f.pattern_id.is_some()
                    || f.project_id.is_some()
                    || f.fabric_id.is_some()
                    || f.person_id.is_some()
                    || !crate::dtos::knowledge::valid_attachment_paths(
                        &f.path,
                        f.preview_path.as_deref(),
                    )
                {
                    return Ok(false);
                }
            } else if knowledge_path(&f.path)
                || f.preview_path.as_deref().is_some_and(knowledge_path)
            {
                return Ok(false);
            }
            if let Some(old) =
                File::find_by_id(row_uid.to_owned()).one(db).await?
            {
                // Attachments cannot change owners or swap original bytes under an
                // existing id. Originals and their previews are immutable media.
                if (old.knowledge_id.is_some() || f.knowledge_id.is_some())
                    && (old.knowledge_id != f.knowledge_id
                        || old.path != f.path
                        || old.preview_path != f.preview_path)
                {
                    return Ok(false);
                }
            } else if f.knowledge_id.is_some()
                && File::find()
                    .filter(file::Column::Path.eq(&f.path))
                    .one(db)
                    .await?
                    .is_some()
            {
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
                knowledge_id: Set(f.knowledge_id),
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
                            file::Column::KnowledgeId,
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
