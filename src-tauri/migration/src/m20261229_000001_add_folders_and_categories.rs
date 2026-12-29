//! Migration (#28): Ordner-Baum (`folder`) plus `folder_id`-Spalten und die
//! `categories`-JSON-Spalte auf `pattern`.
//!
//! `folder` ist ein Einzelfach-Baum je Liste (`scope ∈ fabric|pattern|project|
//! person`). Der zusammengesetzte FK `(parent_id, scope) → folder(id, scope)`
//! erzwingt, dass ein Kind denselben Scope wie sein Elternteil hat; `parent_id`
//! ist `NULL` an der Wurzel (kein FK-Check bei NULL). Bewusst **keine** Kaskade
//! und kein `SET NULL` — ein belegter Ordner darf nicht gelöscht werden, die
//! Leer-Prüfung macht der Schreibpfad (`dtos/folder.rs`).
//!
//! Die `folder_id`-Spalten der vier Listen tragen bewusst **keinen** FK (wie
//! `person_id`/`project_id`): Verknüpfungen und ihr Aufräumen laufen im Code und
//! in der Sync-Engine (`child_refs`/`has_children`).
//!
//! **Kein sauberer Sync-Downgrade:** `down` entfernt zwar Tabelle/Spalten, aber
//! **nicht** die Sync-Metadaten (`row_version`/`row_meta`) der neuen Entität
//! `folder`. Nach dem Rückbau bleiben `folder`-Zeilen dort stehen, und eine
//! ältere App, die `folder` nicht kennt, scheitert beim Anwenden eines solchen
//! Changes („unknown entity folder"). Ein Downgrade **nach** Nutzung von
//! Ordnern/Tags wird daher nicht unterstützt.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Anlegen in Reihenfolge: Tabelle, Index, Spalten, Spalten-Indizes.
const UP: &[&str] = &[
    "CREATE TABLE folder (
        id        TEXT NOT NULL PRIMARY KEY,
        scope     TEXT NOT NULL,
        name      TEXT NOT NULL,
        parent_id TEXT NULL,
        UNIQUE (id, scope),
        FOREIGN KEY (parent_id, scope) REFERENCES folder (id, scope)
    )",
    "CREATE INDEX ix_folder_scope_parent ON folder (scope, parent_id)",
    "ALTER TABLE fabric ADD COLUMN folder_id TEXT NULL",
    "CREATE INDEX ix_fabric_folder ON fabric (folder_id)",
    "ALTER TABLE pattern ADD COLUMN folder_id TEXT NULL",
    "CREATE INDEX ix_pattern_folder ON pattern (folder_id)",
    "ALTER TABLE project ADD COLUMN folder_id TEXT NULL",
    "CREATE INDEX ix_project_folder ON project (folder_id)",
    "ALTER TABLE person ADD COLUMN folder_id TEXT NULL",
    "CREATE INDEX ix_person_folder ON person (folder_id)",
    // Nur Schnittmuster bekommen Tags/Achsen (generisch angelegt, später erweiterbar).
    "ALTER TABLE pattern ADD COLUMN categories TEXT NULL",
];

/// Rückbau in umgekehrter Reihenfolge.
const DOWN: &[&str] = &[
    "ALTER TABLE pattern DROP COLUMN categories",
    "DROP INDEX IF EXISTS ix_person_folder",
    "ALTER TABLE person DROP COLUMN folder_id",
    "DROP INDEX IF EXISTS ix_project_folder",
    "ALTER TABLE project DROP COLUMN folder_id",
    "DROP INDEX IF EXISTS ix_pattern_folder",
    "ALTER TABLE pattern DROP COLUMN folder_id",
    "DROP INDEX IF EXISTS ix_fabric_folder",
    "ALTER TABLE fabric DROP COLUMN folder_id",
    "DROP INDEX IF EXISTS ix_folder_scope_parent",
    "DROP TABLE IF EXISTS folder",
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        for sql in UP {
            db.execute_unprepared(sql).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        for sql in DOWN {
            db.execute_unprepared(sql).await?;
        }
        Ok(())
    }

    /// DDL und Migrations-Buchhaltung müssen zusammen committen (SQLite
    /// verwendet sonst keine Transaktion): kein halb angewandtes Schema.
    fn use_transaction(&self) -> Option<bool> {
        Some(true)
    }
}
