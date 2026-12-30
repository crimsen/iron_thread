//! Smoke test: every migration applies (and rolls back) on a fresh SQLite database.
//!
//! Guards against DDL that only fails on SQLite — e.g. several `ADD COLUMN` in one
//! `ALTER TABLE`, which SQLite rejects (this broke migration
//! `m20261226_000001_add_pattern_sizes_notes` on device).

use migration::{
    m20261229_000003_add_device_pairing_confirmation::Migration as PairingMigration,
    MigrationTrait, SchemaManager,
};
use migration::{Migrator, MigratorTrait};
use sea_orm::{
    ConnectOptions, ConnectionTrait, Database, DatabaseBackend, DbConn,
    Statement,
};

/// A fresh in-memory SQLite with a single connection, so the whole pool shares one
/// database image (an in-memory SQLite is per-connection otherwise).
async fn fresh_db() -> DbConn {
    let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
    opt.max_connections(1);
    Database::connect(opt)
        .await
        .expect("connect sqlite::memory:")
}

/// Column names of `table`, read via `pragma_table_info`.
async fn columns(db: &DbConn, table: &str) -> Vec<String> {
    db.query_all_raw(Statement::from_string(
        DatabaseBackend::Sqlite,
        format!("SELECT name FROM pragma_table_info('{table}')"),
    ))
    .await
    .expect("pragma_table_info")
    .iter()
    .map(|row| row.try_get::<String>("", "name").expect("column name"))
    .collect()
}

/// All migrations must run up, down and up again without a database error.
#[tokio::test]
async fn migrations_up_down_up_are_valid() {
    let db = fresh_db().await;

    Migrator::up(&db, None).await.expect("all migrations up");

    // Spot-check the columns added by the newest migration.
    let cols = columns(&db, "pattern").await;
    assert!(
        cols.iter().any(|c| c == "sizes"),
        "pattern.sizes missing: {cols:?}"
    );
    assert!(
        cols.iter().any(|c| c == "notes"),
        "pattern.notes missing: {cols:?}"
    );

    let pxp_cols = columns(&db, "pattern_x_project").await;
    assert!(
        pxp_cols.iter().any(|c| c == "size"),
        "pattern_x_project.size missing: {pxp_cols:?}"
    );

    let project_cols = columns(&db, "project").await;
    assert!(
        project_cols.iter().any(|c| c == "notes"),
        "project.notes missing: {project_cols:?}"
    );

    let file_cols = columns(&db, "file").await;
    assert!(
        file_cols.iter().any(|c| c == "display_name"),
        "file.display_name missing: {file_cols:?}"
    );

    // #28: Ordner-Tabelle und `folder_id`/`categories`-Spalten.
    let folder_cols = columns(&db, "folder").await;
    for column in ["id", "scope", "name", "parent_id"] {
        assert!(
            folder_cols.iter().any(|c| c == column),
            "folder.{column} missing: {folder_cols:?}"
        );
    }
    assert!(
        cols.iter().any(|c| c == "folder_id"),
        "pattern.folder_id missing: {cols:?}"
    );
    assert!(
        cols.iter().any(|c| c == "categories"),
        "pattern.categories missing: {cols:?}"
    );

    // Exercises every `down()` too — the same ALTER restrictions apply there.
    Migrator::down(&db, None)
        .await
        .expect("all migrations down");

    Migrator::up(&db, None)
        .await
        .expect("all migrations up again");
}

/// Single integer cell of a one-row query.
async fn int_cell(db: &DbConn, sql: &str) -> i64 {
    db.query_all_raw(Statement::from_string(
        DatabaseBackend::Sqlite,
        sql.to_owned(),
    ))
    .await
    .expect("query")
    .first()
    .expect("row")
    .try_get_by_index(0)
    .expect("i64")
}

/// `m20261229_000003` (SAS-Freigabe): Backfill, Dedupe und Unique-Index gegen
/// eine synthetische Alt-`device`-Tabelle — inklusive Rückbau.
#[tokio::test]
async fn pairing_confirmation_migration_backfills_dedupes_and_rolls_back() {
    let db = fresh_db().await;
    // Alt-Form der `device`-Tabelle (ohne `confirmed`/`pending_since`).
    db.execute_unprepared(
        "CREATE TABLE device (
            device_id  TEXT NOT NULL PRIMARY KEY,
            name       TEXT NULL,
            public_key TEXT NULL,
            is_local   INTEGER NOT NULL DEFAULT 0,
            local_seq  INTEGER NOT NULL DEFAULT 0,
            last_seen  INTEGER NULL,
            revoked    INTEGER NOT NULL DEFAULT 0,
            address    TEXT NULL,
            platform   TEXT NULL
        )",
    )
    .await
    .expect("create legacy device");
    db.execute_unprepared(
        "INSERT INTO device (device_id, public_key, is_local, local_seq) VALUES
            ('local',      NULL,        1, 0),
            ('peer-a',     'fp-shared', 0, 0),
            ('peer-b',     'fp-shared', 0, 0),
            ('peer-other', 'fp-other',  0, 0)",
    )
    .await
    .expect("seed legacy device rows");

    let migration = PairingMigration;
    migration
        .up(&SchemaManager::new(&db))
        .await
        .expect("pairing migration up");

    let cols = columns(&db, "device").await;
    assert!(cols.iter().any(|c| c == "confirmed"), "{cols:?}");
    assert!(cols.iter().any(|c| c == "pending_since"), "{cols:?}");

    // Bestand bleibt vertraut: lokale Zeile und Peers sind `confirmed = 1`.
    for id in ["local", "peer-a", "peer-other"] {
        assert_eq!(
            int_cell(
                &db,
                &format!(
                    "SELECT confirmed FROM device WHERE device_id = '{id}'"
                ),
            )
            .await,
            1,
            "{id} confirmed"
        );
    }

    // Duplikat entfernt, die älteste Zeile bleibt bestehen.
    assert_eq!(
        int_cell(
            &db,
            "SELECT count(*) FROM device WHERE public_key = 'fp-shared'"
        )
        .await,
        1
    );
    assert_eq!(
        int_cell(
            &db,
            "SELECT count(*) FROM device WHERE device_id = 'peer-b'"
        )
        .await,
        0
    );

    // Unique-Index existiert und lehnt ein Duplikat ab.
    assert_eq!(
        int_cell(
            &db,
            "SELECT count(*) FROM sqlite_master \
             WHERE type = 'index' AND name = 'ux_device_public_key'"
        )
        .await,
        1
    );
    assert!(
        db.execute_unprepared(
            "INSERT INTO device (device_id, public_key, is_local) \
             VALUES ('dup', 'fp-other', 0)"
        )
        .await
        .is_err(),
        "doppeltes Zertifikat abgelehnt"
    );

    // `down` stellt die vorherige Form wieder her.
    migration
        .down(&SchemaManager::new(&db))
        .await
        .expect("pairing migration down");
    let cols = columns(&db, "device").await;
    assert!(!cols.iter().any(|c| c == "confirmed"), "{cols:?}");
    assert!(!cols.iter().any(|c| c == "pending_since"), "{cols:?}");
    assert_eq!(
        int_cell(
            &db,
            "SELECT count(*) FROM sqlite_master \
             WHERE type = 'index' AND name = 'ux_device_public_key'"
        )
        .await,
        0
    );
}
