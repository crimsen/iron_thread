//! Erstsync-Backfill: Zeilen aus der Zeit vor dem Sync-Feature versionieren,
//! damit `to_send` sie beim ersten Sync überträgt.
//!
//! Idempotent: erfasst werden nur Zeilen **ohne** `row_version`-Eintrag. Der
//! Content-Hash stammt aus derselben Feldprojektion wie der Sendepfad
//! (`changes::build_fields`), damit `same_content` geräteübergreifend greift.

use sea_orm::{
    ConnectionTrait, DatabaseConnection, DbBackend, Statement,
    TransactionTrait, Value,
};

use crate::error::MyError;
use crate::sync::{changes::build_fields, content_hash, record_change};

/// Tabelle, Entity-Name und `row_uid`-Ausdruck. Die `row_uid`-Form muss exakt
/// der Aufzeichnung in `dtos/`/`commands/` entsprechen (`id` bzw. `a|b`).
const ENTITIES: [(&str, &str, &str); 10] = [
    ("fabric", "fabric", "fabric.id"),
    ("project", "project", "project.id"),
    ("pattern", "pattern", "pattern.id"),
    ("file", "file", "file.id"),
    ("kind_of_fabric", "kind_of_fabric", "kind_of_fabric.id"),
    ("person", "person", "person.id"),
    ("folder", "folder", "folder.id"),
    ("knowledge", "knowledge", "knowledge.id"),
    (
        "fabric_x_project",
        "fabric_x_project",
        "fabric_x_project.fabric_id || '|' || fabric_x_project.project_id",
    ),
    (
        "pattern_x_project",
        "pattern_x_project",
        "pattern_x_project.pattern_id || '|' || pattern_x_project.project_id",
    ),
];

/// Versioniert alle noch unversionierten Zeilen in **einer** Transaktion und
/// liefert die Anzahl der erfassten Zeilen.
pub async fn backfill_unversioned_rows(
    db: &DatabaseConnection,
) -> Result<u64, MyError> {
    let txn = db.begin().await?;
    let filled = backfill_in_transaction(&txn).await?;
    txn.commit().await?;
    Ok(filled)
}

pub(crate) async fn backfill_in_transaction(
    txn: &sea_orm::DatabaseTransaction,
) -> Result<u64, MyError> {
    let mut filled: u64 = 0;
    for (entity, table, uid) in ENTITIES {
        let rows = txn
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                format!(
                    "SELECT {uid} FROM {table} WHERE NOT EXISTS (\
                     SELECT 1 FROM row_version \
                     WHERE entity = ? AND row_uid = {uid})"
                ),
                [Value::from(entity)],
            ))
            .await?;
        for row in rows {
            let row_uid: String = row.try_get_by_index(0)?;
            let Some(fields) = build_fields(txn, entity, &row_uid).await?
            else {
                continue; // Zeile nicht (mehr) vorhanden → nichts zu sichern
            };
            record_change(txn, entity, &row_uid, &content_hash(&fields))
                .await?;
            filled += 1;
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use sea_orm::prelude::Date;
    use sea_orm::{
        ActiveModelTrait, ConnectionTrait, DatabaseConnection, DbBackend,
        EntityTrait, PaginatorTrait, Statement, Value,
    };

    use super::*;
    use crate::entities::{
        fabric, fabric_x_project, file, kind_of_fabric, pattern,
        pattern_x_project, person, project,
    };
    use crate::sync::{local_device_id, vector_of};

    async fn setup() -> DatabaseConnection {
        use migration::MigratorTrait;
        use sea_orm::{ConnectOptions, Database};
        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        migration::Migrator::up(&db, None).await.unwrap();
        crate::database::ensure_local_device(&db).await.unwrap();
        db
    }

    #[tokio::test]
    async fn knowledge_backfill_sends_restored_entry_and_attachment() {
        let db = setup().await;
        db.execute_unprepared("INSERT INTO knowledge (id, name, notes) VALUES ('kb', 'Reference', 'Notes')")
            .await.unwrap();
        let path = "knowledge/01234567-89ab-4cde-8f01-234567890abc.pdf";
        db.execute_unprepared(&format!("INSERT INTO file (id, path, knowledge_id, is_main) VALUES ('f', '{path}', 'kb', 0)"))
            .await.unwrap();
        backfill_unversioned_rows(&db).await.unwrap();
        let sent = crate::sync::changes::to_send(&db, &BTreeMap::new())
            .await
            .unwrap();
        let entry = sent
            .iter()
            .find(|c| c.entity == "knowledge" && c.row_uid == "kb")
            .unwrap();
        assert_eq!(entry.fields.as_ref().unwrap()["notes"], "Notes");
        let file = sent
            .iter()
            .find(|c| c.entity == "file" && c.row_uid == "f")
            .unwrap();
        assert_eq!(file.fields.as_ref().unwrap()["knowledgeId"], "kb");
        assert_eq!(file.fields.as_ref().unwrap()["path"], path);
    }

    /// Legt je eine Zeile pro Tabelle an — ohne `row_version`/`row_meta`.
    async fn seed(db: &DatabaseConnection) -> String {
        kind_of_fabric::ActiveModel {
            id: sea_orm::Set("k1".into()),
            name: sea_orm::Set("Baumwolle".into()),
            preset_key: sea_orm::Set(None),
        }
        .insert(db)
        .await
        .unwrap();
        fabric::ActiveModel {
            id: sea_orm::Set("fa1".into()),
            name: sea_orm::Set(Some("Wolle".into())),
            length: sea_orm::Set(Some(1.5)),
            width: sea_orm::Set(Some(1.4)),
            costs: sea_orm::Set(Some(8.0)),
            total_costs: sea_orm::Set(Some(12.0)),
            producer: sea_orm::Set(Some("Hof".into())),
            kind_of_fabric_id: sea_orm::Set(Some("k1".into())),
            date_of_purchase: sea_orm::Set(Some(
                Date::from_ymd_opt(2026, 1, 2).unwrap(),
            )),
            hidden: sea_orm::Set(false),
            folder_id: sea_orm::Set(None),
        }
        .insert(db)
        .await
        .unwrap();
        project::ActiveModel {
            id: sea_orm::Set("p1".into()),
            name: sea_orm::Set("Kleid".into()),
            size: sea_orm::Set(Some(38)),
            notes: sea_orm::Set(None),
            person_id: sea_orm::Set(None),
            folder_id: sea_orm::Set(None),
        }
        .insert(db)
        .await
        .unwrap();
        person::ActiveModel {
            id: sea_orm::Set("pe1".into()),
            name: sea_orm::Set(Some("Anna".into())),
            measurements: sea_orm::Set(Some("{\"height\":1.75}".into())),
            notes: sea_orm::Set(None),
            folder_id: sea_orm::Set(None),
        }
        .insert(db)
        .await
        .unwrap();
        pattern::ActiveModel {
            id: sea_orm::Set("pa1".into()),
            name: sea_orm::Set(Some("Mantel".into())),
            designer: sea_orm::Set(None),
            price: sea_orm::Set(Some(9.5)),
            sizes: sea_orm::Set(Some("[\"S\"]".into())),
            notes: sea_orm::Set(None),
            categories: sea_orm::Set(None),
            folder_id: sea_orm::Set(None),
        }
        .insert(db)
        .await
        .unwrap();
        let saved_file = file::ActiveModel {
            knowledge_id: sea_orm::Set(None),
            id: sea_orm::Set("f1".into()),
            path: sea_orm::Set("fabric/x.jpg".into()),
            preview_path: sea_orm::Set(None),
            display_name: sea_orm::Set(None),
            pattern_id: sea_orm::Set(None),
            fabric_id: sea_orm::Set(Some("fa1".into())),
            project_id: sea_orm::Set(None),
            person_id: sea_orm::Set(None),
            is_main: sea_orm::Set(true),
        }
        .insert(db)
        .await
        .unwrap();
        fabric_x_project::ActiveModel {
            fabric_id: sea_orm::Set("fa1".into()),
            project_id: sea_orm::Set("p1".into()),
            fabric_length: sea_orm::Set(Some(1.5)),
        }
        .insert(db)
        .await
        .unwrap();
        pattern_x_project::ActiveModel {
            pattern_id: sea_orm::Set("pa1".into()),
            project_id: sea_orm::Set("p1".into()),
            size: sea_orm::Set(Some("S".into())),
        }
        .insert(db)
        .await
        .unwrap();
        crate::sync::file_content_hash(&saved_file)
    }

    const EXPECTED: [(&str, &str); 8] = [
        ("fabric", "fa1"),
        ("project", "p1"),
        ("pattern", "pa1"),
        ("file", "f1"),
        ("kind_of_fabric", "k1"),
        ("person", "pe1"),
        ("fabric_x_project", "fa1|p1"),
        ("pattern_x_project", "pa1|p1"),
    ];

    async fn meta_hash(
        db: &DatabaseConnection,
        entity: &str,
        row_uid: &str,
    ) -> Option<Option<String>> {
        let rows = db
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT content_hash FROM row_meta \
                 WHERE entity = ? AND row_uid = ?",
                [Value::from(entity), Value::from(row_uid)],
            ))
            .await
            .unwrap();
        rows.first().map(|r| r.try_get_by_index(0).unwrap())
    }

    async fn max_seen(db: &DatabaseConnection, device: &str) -> Option<i64> {
        let rows = db
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT max_seq FROM device_seen WHERE device_id = ?",
                [Value::from(device)],
            ))
            .await
            .unwrap();
        rows.first().map(|r| r.try_get_by_index(0).unwrap())
    }

    async fn snapshots(
        db: &DatabaseConnection,
    ) -> (Vec<(String, String, String, i64)>, i64) {
        let rows = db
            .query_all_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT entity, row_uid, device_id, seq FROM row_version \
                 ORDER BY entity, row_uid, device_id"
                    .to_owned(),
            ))
            .await
            .unwrap();
        let versions = rows
            .into_iter()
            .map(|r| {
                (
                    r.try_get_by_index(0).unwrap(),
                    r.try_get_by_index(1).unwrap(),
                    r.try_get_by_index(2).unwrap(),
                    r.try_get_by_index(3).unwrap(),
                )
            })
            .collect();
        let seq_rows = db
            .query_all_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT local_seq FROM device WHERE is_local = 1".to_owned(),
            ))
            .await
            .unwrap();
        let local_seq = seq_rows[0].try_get_by_index(0).unwrap();
        (versions, local_seq)
    }

    #[tokio::test]
    async fn backfill_versions_existing_rows_and_they_are_sent() {
        let db = setup().await;
        let file_hash = seed(&db).await;
        let device = local_device_id(&db).await.unwrap();
        // Die Migration legt bereits Stoffarten an; alle sind unversioniert.
        let total =
            kind_of_fabric::Entity::find().count(&db).await.unwrap() + 7; // + fabric, project, pattern, file, person, 2 Junctions

        assert_eq!(backfill_unversioned_rows(&db).await.unwrap(), total);

        for (entity, row_uid) in EXPECTED {
            let vector = vector_of(&db, entity, row_uid).await.unwrap();
            assert!(
                vector.get(&device).is_some_and(|&seq| seq > 0),
                "{entity}/{row_uid} versioniert"
            );
            assert!(
                meta_hash(&db, entity, row_uid)
                    .await
                    .flatten()
                    .is_some_and(|h| !h.is_empty()),
                "{entity}/{row_uid} hat Content-Hash"
            );
        }
        assert_eq!(max_seen(&db, &device).await, Some(total as i64));

        let sent = crate::sync::changes::to_send(&db, &BTreeMap::new())
            .await
            .unwrap();
        for (entity, row_uid) in EXPECTED {
            assert!(
                sent.iter()
                    .any(|c| c.entity == entity && c.row_uid == row_uid),
                "{entity}/{row_uid} wird gesendet"
            );
        }

        // Hash = Projektion des Sendepfads, nicht neu erfunden.
        let fabric = fabric::Entity::find_by_id("fa1".to_string())
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            meta_hash(&db, "fabric", "fa1").await.flatten().unwrap(),
            crate::dtos::fabric::fabric_content_hash(&fabric)
        );
        assert_eq!(
            meta_hash(&db, "file", "f1").await.flatten().unwrap(),
            file_hash
        );
        let person = person::Entity::find_by_id("pe1".to_string())
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            meta_hash(&db, "person", "pe1").await.flatten().unwrap(),
            crate::dtos::person::person_content_hash(&person)
        );
    }

    #[tokio::test]
    async fn backfill_is_idempotent() {
        let db = setup().await;
        seed(&db).await;
        let before = {
            backfill_unversioned_rows(&db).await.unwrap();
            snapshots(&db).await
        };

        assert_eq!(backfill_unversioned_rows(&db).await.unwrap(), 0);
        assert_eq!(snapshots(&db).await, before, "zweiter Lauf ändert nichts");
    }
}
