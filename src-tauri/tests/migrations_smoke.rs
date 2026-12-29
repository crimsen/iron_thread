//! Smoke test: every migration applies (and rolls back) on a fresh SQLite database.
//!
//! Guards against DDL that only fails on SQLite — e.g. several `ADD COLUMN` in one
//! `ALTER TABLE`, which SQLite rejects (this broke migration
//! `m20261226_000001_add_pattern_sizes_notes` on device).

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
