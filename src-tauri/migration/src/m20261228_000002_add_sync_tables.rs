//! Migration: Tabellen für die Synchronisation (Option B).
//!
//! Rein **additiv** (nur neue Tabellen, kein Rebuild). Vektor-Metadaten liegen in
//! Seitentabellen, damit die Entitätstabellen und die API unberührt bleiben.
//! Spezifikation: `.opencode/DESIGN-sync-optionB.md`.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Tabellen und Indizes in Anlegereihenfolge.
const UP: [&str; 7] = [
    "CREATE TABLE device (
        device_id  TEXT NOT NULL PRIMARY KEY,
        name       TEXT NULL,
        public_key TEXT NULL,
        is_local   INTEGER NOT NULL DEFAULT 0,
        local_seq  INTEGER NOT NULL DEFAULT 0,
        last_seen  INTEGER NULL,
        revoked    INTEGER NOT NULL DEFAULT 0
    )",
    // Genau ein lokales Gerät.
    "CREATE UNIQUE INDEX ux_device_local ON device(is_local) WHERE is_local = 1",
    "CREATE TABLE row_version (
        entity    TEXT NOT NULL,
        row_uid   TEXT NOT NULL,
        device_id TEXT NOT NULL,
        seq       INTEGER NOT NULL,
        PRIMARY KEY (entity, row_uid, device_id)
    )",
    "CREATE INDEX ix_row_version_device ON row_version(device_id, seq)",
    "CREATE TABLE row_meta (
        entity       TEXT NOT NULL,
        row_uid      TEXT NOT NULL,
        content_hash TEXT NULL,
        deleted_at   INTEGER NULL,
        PRIMARY KEY (entity, row_uid)
    )",
    "CREATE TABLE device_seen (
        device_id TEXT NOT NULL PRIMARY KEY,
        max_seq   INTEGER NOT NULL DEFAULT 0
    )",
    "CREATE TABLE conflict (
        entity          TEXT NOT NULL,
        row_uid         TEXT NOT NULL,
        local_json      TEXT NULL,
        incoming_json   TEXT NULL,
        local_vector    TEXT NULL,
        incoming_vector TEXT NULL,
        created_at      INTEGER NOT NULL,
        PRIMARY KEY (entity, row_uid)
    )",
];

/// Rückbau in umgekehrter Reihenfolge.
const DOWN: [&str; 5] = [
    "DROP TABLE IF EXISTS conflict",
    "DROP TABLE IF EXISTS device_seen",
    "DROP TABLE IF EXISTS row_meta",
    "DROP TABLE IF EXISTS row_version",
    "DROP TABLE IF EXISTS device",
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
}
