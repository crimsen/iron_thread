//! Migration: SAS-Freigabe (`confirmed`) + `pending_since` auf der `device`-Tabelle,
//! plus ein eindeutiger Index auf `public_key`.
//!
//! Eine gekoppelte Gegenseite ist erst nutzbar, wenn der SAS auf beiden Geräten
//! verglichen und bestätigt wurde (`confirmed = 1`); bis dahin trägt die Zeile
//! `confirmed = 0` und den Zeitpunkt der Kopplung in `pending_since` (Startaufräumen
//! nach Ablauf). Bestehende Kopplungen gelten als vertrauenswürdig und werden
//! nachgetragen. Der eindeutige Index verhindert, dass dasselbe Zertifikat unter
//! zwei Geräte-IDs steht; die lokale Zeile hat `public_key NULL` und bleibt außen vor.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Anlegen in Reihenfolge (DDL + Daten + Index atomar, siehe `use_transaction`).
const UP: &[&str] = &[
    "ALTER TABLE device ADD COLUMN confirmed INTEGER NOT NULL DEFAULT 0",
    "ALTER TABLE device ADD COLUMN pending_since INTEGER NULL",
    // Bestehende Paare bleiben vertraut.
    "UPDATE device SET confirmed = 1 WHERE is_local = 0",
    // Die lokale Zeile ist immer vertraut (frische Installation schreibt `true`).
    "UPDATE device SET confirmed = 1 WHERE is_local = 1",
    // Defensiv: pro `public_key` nur die älteste Zeile behalten.
    "DELETE FROM device WHERE public_key IS NOT NULL AND rowid NOT IN (
        SELECT MIN(rowid) FROM device WHERE public_key IS NOT NULL GROUP BY public_key
     )",
    "CREATE UNIQUE INDEX ux_device_public_key ON device(public_key)
        WHERE public_key IS NOT NULL",
];

/// Rückbau in umgekehrter Reihenfolge.
const DOWN: &[&str] = &[
    "DROP INDEX IF EXISTS ux_device_public_key",
    "ALTER TABLE device DROP COLUMN pending_since",
    "ALTER TABLE device DROP COLUMN confirmed",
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

    /// DDL, Backfill und Index müssen zusammen committen (SQLite verwendet sonst
    /// keine Transaktion): kein halb angewandtes Schema.
    fn use_transaction(&self) -> Option<bool> {
        Some(true)
    }
}
