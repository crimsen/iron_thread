//! Deterministische Preset-IDs: Regressionstests für `migration::preset_ids`.
//!
//! Die Ableitung und die Literale leben in der Migration (sie dürfen sich nicht
//! mehr ändern); hier wird geprüft, dass
//! - frische Installationen je `preset_key` dieselbe ID tragen,
//! - der Re-Key Bestandsdaten (Stoff-Referenz, Sync-Metadaten, Aliase) korrekt
//!   umhängt und der Backfill neu versioniert,
//! - zwei Geräte Presets danach **per ID** synchronisieren (kein Remap, kein
//!   Konflikt, keine Alias-Einträge).

#[cfg(test)]
mod tests {
    use sea_orm::{
        ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectOptions,
        ConnectionTrait, Database, DatabaseConnection, DbBackend, EntityTrait,
        PaginatorTrait, QueryFilter, Statement, Value,
    };

    use crate::entities::{fabric, kind_of_fabric, prelude::KindOfFabric};
    use crate::sync::backfill::backfill_unversioned_rows;
    use crate::sync::changes::{apply_changes, device_seen, to_send};
    use crate::sync::record_change;
    use migration::preset_ids::{preset_uid, PRESET_IDS};
    use migration::MigratorTrait;

    /// Anzahl der Migrationen **ohne** den Preset-Re-Key (für den Alt-Zustand).
    const BEFORE_REKEY: u32 = 20;

    async fn connect() -> DatabaseConnection {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        Database::connect(opt).await.unwrap()
    }

    /// Frische Installation: alle Migrationen + lokale Gerätezeile.
    async fn fresh() -> DatabaseConnection {
        let db = connect().await;
        migration::Migrator::up(&db, None).await.unwrap();
        crate::database::ensure_local_device(&db).await.unwrap();
        db
    }

    async fn preset_id(db: &DatabaseConnection, key: &str) -> Option<String> {
        KindOfFabric::find()
            .filter(kind_of_fabric::Column::PresetKey.eq(key))
            .all(db)
            .await
            .unwrap()
            .first()
            .map(|k| k.id.clone())
    }

    async fn count(db: &DatabaseConnection, sql: &str, uid: &str) -> i64 {
        db.query_all_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            sql,
            [Value::from(uid)],
        ))
        .await
        .unwrap()
        .first()
        .unwrap()
        .try_get_by_index(0)
        .unwrap()
    }

    async fn count_all(db: &DatabaseConnection, sql: &str) -> i64 {
        db.query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            sql.to_owned(),
        ))
        .await
        .unwrap()
        .first()
        .unwrap()
        .try_get_by_index(0)
        .unwrap()
    }

    /// Frische DBs tragen je `preset_key` dieselbe, aus dem Key abgeleitete ID.
    #[tokio::test]
    async fn presets_have_the_same_ids_on_every_install() {
        let (a, b) = (fresh().await, fresh().await);
        for (key, uid) in PRESET_IDS {
            assert_eq!(preset_uid(key), uid, "Literal für {key}");
            assert_eq!(preset_id(&a, key).await.as_deref(), Some(uid), "{key}");
            assert_eq!(preset_id(&b, key).await.as_deref(), Some(uid), "{key}");
        }
    }

    /// Bestand: Preset mit Zufalls-UUID, Stoff-Referenz und Sync-Metadaten.
    /// Der Re-Key hängt alles um und lässt den Backfill neu versionieren.
    #[tokio::test]
    async fn rekey_moves_a_legacy_install_to_the_static_id() {
        let db = connect().await;
        migration::Migrator::up(&db, Some(BEFORE_REKEY))
            .await
            .unwrap();
        // Bestand ohne die späteren `device`-Spalten (`confirmed`): die lokale
        // Zeile per Roh-SQL anlegen, sonst liest die Entity eine fehlende Spalte.
        db.execute_unprepared(
            "INSERT INTO device (device_id, is_local, local_seq, revoked) \
             VALUES ('local-device', 1, 0, 0)",
        )
        .await
        .unwrap();

        let old = preset_id(&db, "cotton").await.unwrap();
        let uid = preset_uid("cotton");
        assert_ne!(old, uid, "Alt-Zustand hat eine Zufalls-UUID");

        // Der Bestand ist älter als `folder_id`/`categories`; die Zeile daher per
        // Roh-SQL einfügen (die Entity kennt die neuen Spalten schon).
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO fabric (id, name, length, kind_of_fabric_id) \
             VALUES ('f1', 'Blau', 1.0, ?)",
            [old.as_str().into()],
        ))
        .await
        .unwrap();
        // Eigene Stoffart (kein Preset) als Kontrolle: darf unangetastet bleiben.
        kind_of_fabric::ActiveModel {
            id: Set("own".into()),
            name: Set("Mein Stoff".into()),
            preset_key: Set(None),
        }
        .insert(&db)
        .await
        .unwrap();
        for (entity, row_uid) in [
            ("kind_of_fabric", old.as_str()),
            ("fabric", "f1"),
            ("kind_of_fabric", "own"),
        ] {
            record_change(&db, entity, row_uid, "alt").await.unwrap();
        }
        db.execute_unprepared(&format!(
            "INSERT INTO conflict (entity, row_uid, created_at) \
             VALUES ('kind_of_fabric', '{old}', 1)"
        ))
        .await
        .unwrap();
        db.execute_unprepared(&format!(
            "INSERT INTO sync_alias (entity, from_uid, to_uid) \
             VALUES ('kind_of_fabric', 'peer-preset', '{old}')"
        ))
        .await
        .unwrap();

        migration::Migrator::up(&db, None).await.unwrap();

        assert_eq!(
            preset_id(&db, "cotton").await.as_deref(),
            Some(uid.as_str())
        );
        let saved =
            crate::entities::prelude::Fabric::find_by_id("f1".to_string())
                .one(&db)
                .await
                .unwrap()
                .unwrap();
        assert_eq!(saved.kind_of_fabric_id.as_deref(), Some(uid.as_str()));

        // Metadaten der umgehängten Zeilen sind weg, der Backfill versioniert neu.
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM row_version WHERE entity = 'kind_of_fabric' AND row_uid = ?",
                &old
            )
            .await,
            0
        );
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM row_meta WHERE entity = 'kind_of_fabric' AND row_uid = ?",
                &old
            )
            .await,
            0
        );
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM row_version WHERE entity = 'fabric' AND row_uid = ?",
                "f1"
            )
            .await,
            0
        );
        assert_eq!(count_all(&db, "SELECT count(*) FROM conflict").await, 0);
        assert_eq!(count_all(&db, "SELECT count(*) FROM sync_alias").await, 0);
        // Kontrolle: eigene Stoffart behält ID und Versionierung.
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM row_version \
                 WHERE entity = 'kind_of_fabric' AND row_uid = ?",
                "own"
            )
            .await,
            1
        );

        assert!(backfill_unversioned_rows(&db).await.unwrap() >= 2);
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM row_version \
                 WHERE entity = 'kind_of_fabric' AND row_uid = ?",
                &uid
            )
            .await,
            1
        );

        // Zweiter Lauf ist unschädlich.
        let before = preset_id(&db, "cotton").await;
        migration::m20261228_000006_preset_static_ids::rekey_presets(&db)
            .await
            .unwrap();
        assert_eq!(preset_id(&db, "cotton").await, before);
        assert_eq!(
            count_all(
                &db,
                "SELECT count(*) FROM kind_of_fabric WHERE preset_key = 'cotton'"
            )
            .await,
            1
        );
    }

    /// Zwei Geräte synchronisieren Presets und Stoff-Referenzen **per ID** —
    /// ohne Alias-Eintrag und ohne Konflikt.
    #[tokio::test]
    async fn presets_sync_by_id_between_two_devices() {
        let (a, b) = (fresh().await, fresh().await);
        let cotton = preset_uid("cotton");
        fabric::ActiveModel {
            id: Set("f1".into()),
            name: Set(Some("Blau".into())),
            length: Set(Some(1.0)),
            width: Set(None),
            costs: Set(None),
            total_costs: Set(None),
            producer: Set(None),
            kind_of_fabric_id: Set(Some(cotton.clone())),
            date_of_purchase: Set(None),
            hidden: Set(false),
            folder_id: Set(None),
        }
        .insert(&a)
        .await
        .unwrap();
        for db in [&a, &b] {
            backfill_unversioned_rows(db).await.unwrap();
        }

        let ab = to_send(&a, &device_seen(&b).await.unwrap()).await.unwrap();
        assert!(ab.iter().any(|c| c.row_uid == cotton));
        apply_changes(&b, &ab).await.unwrap();

        let ba = to_send(&b, &device_seen(&a).await.unwrap()).await.unwrap();
        apply_changes(&a, &ba).await.unwrap();

        for db in [&a, &b] {
            assert_eq!(
                KindOfFabric::find().count(db).await.unwrap(),
                PRESET_IDS.len() as u64,
                "kein Duplikat, kein Remap"
            );
            for (key, uid) in PRESET_IDS {
                assert_eq!(preset_id(db, key).await.as_deref(), Some(uid));
            }
            assert_eq!(count_all(db, "SELECT count(*) FROM conflict").await, 0);
            assert_eq!(
                count_all(db, "SELECT count(*) FROM sync_alias").await,
                0,
                "Presets brauchen keinen Alias"
            );
        }
        // Die Stoffart-Referenz kam ohne Umbiegen an: gleiche ID auf beiden Seiten.
        let saved =
            crate::entities::prelude::Fabric::find_by_id("f1".to_string())
                .one(&b)
                .await
                .unwrap()
                .unwrap();
        assert_eq!(saved.kind_of_fabric_id.as_deref(), Some(cotton.as_str()));

        // Nichts mehr zu senden, nichts mehr anzuwenden.
        assert!(
            to_send(&a, &device_seen(&b).await.unwrap())
                .await
                .unwrap()
                .iter()
                .all(|c| c.entity != "kind_of_fabric"),
            "Presets sind beim Peer vollständig gesehen"
        );
        assert_eq!(apply_changes(&b, &ab).await.unwrap(), 0, "idempotent");
    }
}
