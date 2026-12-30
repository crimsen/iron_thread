//! Sync-Engine-Kern (Option B, transportneutral).
//!
//! Änderungen pro Zeile erfassen (Versionsvektor + Metadaten) und Vektor-Helfer.
//! Spezifikation: `.opencode/DESIGN-sync-optionB.md`.
//!
//! Aufbau in Etappen: diese Datei enthält den Kern (Aufnahme + Vektorlogik). Die
//! Aufrufstellen und der eigentliche Merge folgen in späteren Etappen.
#![allow(dead_code)]

pub(crate) mod autosync;
pub(crate) mod backfill;
pub(crate) mod changes;
pub(crate) mod discovery;
pub(crate) mod http;
pub(crate) mod identity;
pub(crate) mod media;
pub(crate) mod pairing;
#[cfg(test)]
mod preset_ids;
pub(crate) mod qr;
pub(crate) mod session;
pub(crate) mod tls;

use std::collections::BTreeMap;

use sea_orm::{ConnectionTrait, DbBackend, Statement, Value};
use serde_json::Value as Json;
use sha2::Digest;

use crate::error::MyError;

/// Kanonischer Content-Hash der semantischen Felder einer Zeile.
///
/// Die Objektschlüssel werden explizit sortiert (unabhängig von der
/// `serde_json`-Feature-Lage) und dann gehasht. Gleicher Inhalt ⇒ gleicher Hash,
/// unabhängig von der Reihenfolge — aber **nur** über die semantischen Felder,
/// ohne Version oder Zeitstempel.
pub fn content_hash(value: &Json) -> String {
    sha256_hex(canonical_json(value).as_bytes())
}

/// SHA-256 (hex, klein) über beliebige Bytes — für Inhalts-Hashes und für die
/// Integritätsprüfung übertragener Mediendateien.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = sha2::Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest.iter() {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Rekursiv stabile JSON-Darstellung (Objektschlüssel sortiert, Arrays in
/// Reihenfolge). Vermeidet die Abhängigkeit vom `preserve_order`-Feature.
fn canonical_json(value: &Json) -> String {
    match value {
        Json::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys
                .iter()
                .map(|k| {
                    format!(
                        "{}:{}",
                        Json::String((*k).clone()),
                        canonical_json(&map[*k])
                    )
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        Json::Array(items) => {
            let parts: Vec<String> = items.iter().map(canonical_json).collect();
            format!("[{}]", parts.join(","))
        }
        other => other.to_string(),
    }
}

/// Fügt optionale String-Felder **nur wenn gesetzt** in ein JSON-Objekt ein.
///
/// So bleiben Content-Hashes und Sendefelder bestehender Zeilen ohne Ordner/Tags
/// unverändert (kein Scheinkonflikt beim ersten Sync mit `folderId`/`categories`).
pub fn insert_optional_fields<'a>(
    value: &mut Json,
    fields: impl IntoIterator<Item = (&'static str, Option<&'a str>)>,
) {
    let Some(obj) = value.as_object_mut() else {
        return;
    };
    for (key, val) in fields {
        if let Some(v) = val {
            obj.insert(key.to_string(), Json::String(v.to_string()));
        }
    }
}

/// Aktuelle Zeit in Millisekunden seit der Unix-Epoche (für Anzeige/Grabsteine).
pub fn now_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Die ID des lokalen Geräts (genau eine Zeile mit `is_local = 1`).
pub async fn local_device_id<C: ConnectionTrait>(
    db: &C,
) -> Result<String, MyError> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT device_id FROM device WHERE is_local = 1 LIMIT 1"
                .to_owned(),
        ))
        .await?;
    let row = rows
        .into_iter()
        .next()
        .ok_or_else(|| MyError::Validation("no local device row".into()))?;
    Ok(row.try_get_by_index(0)?)
}

/// Die Anzeige-Labels (Name, Plattform) der lokalen Gerätezeile.
///
/// Leer, solange keine lokale Zeile existiert — sie dienen nur der Anzeige auf
/// der Gegenseite.
pub async fn local_device_labels<C: ConnectionTrait>(
    db: &C,
) -> Result<(Option<String>, Option<String>), MyError> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT name, platform FROM device WHERE is_local = 1 LIMIT 1"
                .to_owned(),
        ))
        .await?;
    let Some(row) = rows.into_iter().next() else {
        return Ok((None, None));
    };
    Ok((row.try_get_by_index(0)?, row.try_get_by_index(1)?))
}

/// Die eigene erreichbare Adresse (`ip:port`) aus der lokalen Gerätezeile.
///
/// Wird vom Sync-Server beim Binden gesetzt; `None`, solange keine LAN-Adresse
/// bestimmbar war (dann bleibt die Gegenseite auf mDNS angewiesen).
pub async fn local_device_address<C: ConnectionTrait>(
    db: &C,
) -> Result<Option<String>, MyError> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT address FROM device WHERE is_local = 1 LIMIT 1".to_owned(),
        ))
        .await?;
    let Some(row) = rows.into_iter().next() else {
        return Ok(None);
    };
    Ok(row.try_get_by_index(0)?)
}

/// Erhöht und liefert den lokalen Änderungszähler (monoton, persistiert).
pub async fn next_local_seq<C: ConnectionTrait>(
    db: &C,
    device_id: &str,
) -> Result<i64, MyError> {
    let rows = db
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "UPDATE device SET local_seq = local_seq + 1 \
             WHERE device_id = ? RETURNING local_seq",
            [Value::from(device_id)],
        ))
        .await?;
    let row = rows.into_iter().next().ok_or_else(|| {
        MyError::Validation("local device row missing".into())
    })?;
    Ok(row.try_get_by_index(0)?)
}

/// Aufnahme einer lokalen Änderung: eigenen Zähler erhöhen, Vektor-Eintrag und
/// Metadaten setzen (ein etwaiger Grabstein wird dabei wieder aufgehoben).
///
/// Muss in **derselben** Transaktion wie die eigentliche Datenänderung laufen.
pub async fn record_change<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    row_uid: &str,
    content_hash: &str,
) -> Result<i64, MyError> {
    let device_id = local_device_id(db).await?;
    let seq = next_local_seq(db, &device_id).await?;

    // Eigene Vektor-Sicht mitführen, damit Peers wissen, was wir schon haben.
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "INSERT INTO device_seen (device_id, max_seq) VALUES (?, ?) \
         ON CONFLICT(device_id) DO UPDATE SET max_seq = MAX(max_seq, excluded.max_seq)",
        [Value::from(device_id.as_str()), Value::from(seq)],
    ))
    .await?;

    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "INSERT INTO row_version (entity, row_uid, device_id, seq) \
         VALUES (?, ?, ?, ?) \
         ON CONFLICT(entity, row_uid, device_id) DO UPDATE SET seq = excluded.seq",
        [
            Value::from(entity),
            Value::from(row_uid),
            Value::from(device_id.as_str()),
            Value::from(seq),
        ],
    ))
    .await?;

    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "INSERT INTO row_meta (entity, row_uid, content_hash, deleted_at) \
         VALUES (?, ?, ?, NULL) \
         ON CONFLICT(entity, row_uid) DO UPDATE SET \
           content_hash = excluded.content_hash, deleted_at = NULL",
        [
            Value::from(entity),
            Value::from(row_uid),
            Value::from(content_hash),
        ],
    ))
    .await?;

    Ok(seq)
}

/// Grabstein für eine Zeile setzen (mit frischer Version). Der Inhalt zählt
/// nicht mehr, daher ein leerer Hash.
pub async fn mark_deleted<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    row_uid: &str,
) -> Result<i64, MyError> {
    let seq = record_change(db, entity, row_uid, "").await?;
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "UPDATE row_meta SET deleted_at = ? WHERE entity = ? AND row_uid = ?",
        [
            Value::from(now_ms()),
            Value::from(entity),
            Value::from(row_uid),
        ],
    ))
    .await?;
    Ok(seq)
}

/// Der Versionsvektor einer Zeile: Gerät → höchste Sequenz.
pub async fn vector_of<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    row_uid: &str,
) -> Result<BTreeMap<String, i64>, MyError> {
    let rows = db
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "SELECT device_id, seq FROM row_version WHERE entity = ? AND row_uid = ?",
            [Value::from(entity), Value::from(row_uid)],
        ))
        .await?;
    let mut vector = BTreeMap::new();
    for row in rows {
        let device_id: String = row.try_get_by_index(0)?;
        let seq: i64 = row.try_get_by_index(1)?;
        vector.insert(device_id, seq);
    }
    Ok(vector)
}

/// `true`, wenn `a` `b` dominiert: für jedes Gerät in `b` ist `a >= b`
/// (fehlender Eintrag zählt als 0). Dominanz = kausal neuer, kein Konflikt.
pub fn dominates(a: &BTreeMap<String, i64>, b: &BTreeMap<String, i64>) -> bool {
    b.iter()
        .all(|(device, &seq)| a.get(device).map_or(0, |&v| v) >= seq)
}

/// Vereinigt `b` in `a` (je Gerät das Maximum).
pub fn union_vectors(a: &mut BTreeMap<String, i64>, b: &BTreeMap<String, i64>) {
    for (device, &seq) in b {
        let entry = a.entry(device.clone()).or_insert(0);
        if seq > *entry {
            *entry = seq;
        }
    }
}

/// Kanonischer Hash der semantischen Felder einer `file`-Zeile.
pub fn file_content_hash(model: &crate::entities::file::Model) -> String {
    let mut fields = serde_json::json!({
        "path": model.path,
        "previewPath": model.preview_path,
        "displayName": model.display_name,
        "patternId": model.pattern_id,
        "fabricId": model.fabric_id,
        "projectId": model.project_id,
        "personId": model.person_id,
        "isMain": model.is_main,
    });
    insert_optional_fields(
        &mut fields,
        [("knowledgeId", model.knowledge_id.as_deref())],
    );
    content_hash(&fields)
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

    async fn deleted_at<C: ConnectionTrait>(
        db: &C,
        row_uid: &str,
    ) -> Option<i64> {
        let rows = db
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT deleted_at FROM row_meta WHERE entity = 'fabric' AND row_uid = ?",
                [Value::from(row_uid)],
            ))
            .await
            .unwrap();
        rows.first().and_then(|r| r.try_get_by_index(0).unwrap())
    }

    #[test]
    fn content_hash_is_order_independent() {
        let v1: Json = serde_json::from_str(r#"{"b":2,"a":1}"#).unwrap();
        let v2: Json = serde_json::from_str(r#"{"a":1,"b":2}"#).unwrap();
        let v3: Json = serde_json::from_str(r#"{"a":2,"b":2}"#).unwrap();
        assert_eq!(content_hash(&v1), content_hash(&v2));
        assert_ne!(content_hash(&v1), content_hash(&v3));
    }

    #[test]
    fn dominates_and_union_vectors() {
        let mut a = BTreeMap::from([("A".to_string(), 3i64)]);
        let younger = BTreeMap::from([("A".to_string(), 2i64)]);
        let parallel =
            BTreeMap::from([("A".to_string(), 2i64), ("B".to_string(), 1i64)]);

        assert!(dominates(&a, &younger));
        assert!(!dominates(&younger, &a));
        // Parallel: A neuer auf der einen Seite, B fehlt auf der anderen.
        assert!(!dominates(&a, &parallel));
        assert!(!dominates(&parallel, &a));

        union_vectors(&mut a, &parallel);
        assert_eq!(
            a,
            BTreeMap::from([("A".to_string(), 3i64), ("B".to_string(), 1i64)])
        );
    }

    #[tokio::test]
    async fn record_change_bumps_monotonically_and_updates_meta() {
        let db = setup().await;
        let s1 = record_change(&db, "fabric", "r1", "h1").await.unwrap();
        let s2 = record_change(&db, "fabric", "r1", "h2").await.unwrap();
        assert_eq!((s1, s2), (1, 2));

        let vector = vector_of(&db, "fabric", "r1").await.unwrap();
        assert_eq!(vector.len(), 1, "ein Gerät hat die Zeile geändert");
        assert_eq!(*vector.values().next().unwrap(), 2);
        assert!(deleted_at(&db, "r1").await.is_none());
    }

    #[tokio::test]
    async fn tombstone_is_set_and_cleared_by_a_new_change() {
        let db = setup().await;
        record_change(&db, "fabric", "r1", "h1").await.unwrap();
        let s2 = mark_deleted(&db, "fabric", "r1").await.unwrap();
        assert_eq!(s2, 2);
        assert!(deleted_at(&db, "r1").await.is_some(), "Grabstein gesetzt");

        let s3 = record_change(&db, "fabric", "r1", "h3").await.unwrap();
        assert_eq!(s3, 3);
        assert!(
            deleted_at(&db, "r1").await.is_none(),
            "neue Änderung hebt den Grabstein auf"
        );
    }
}
