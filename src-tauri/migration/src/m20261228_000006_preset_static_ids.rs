//! Migration: mitgelieferte Stoffart-Presets bekommen auf **allen** Geräten
//! dieselbe deterministische UUID (`migration::preset_ids`).
//!
//! Bisher vergab jedes Gerät beim UUID-Umzug eine eigene Zufalls-UUID; beim Sync
//! kollidierte dasselbe Preset am `UNIQUE(name)` und Referenzen mussten über
//! `sync_alias` auf die lokale Zeile umgebogen werden. Mit statischen IDs
//! entfällt beides für Presets.
//!
//! Wirkt für Neu- **und** Bestandsinstallationen (Re-Key statt Rebuild):
//! - `kind_of_fabric.id` je `preset_key` auf die statische UUID,
//! - `fabric.kind_of_fabric_id` von alt auf statisch,
//! - Sync-Metadaten der betroffenen Zeilen verwerfen (`row_version`,
//!   `row_meta`, `conflict`, veraltete `sync_alias`): der Startup-Backfill läuft
//!   **nach** den Migrationen und versioniert sie mit dem Content-Hash der neuen
//!   Felder neu. Ein Umschreiben der Vektorstände wäre falsch (der alte Hash
//!   gehört zu den alten Feldern).
//!
//! Idempotent: Zeilen mit bereits statischer ID werden übersprungen.

use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::{
    ConnectionTrait, DbBackend, Statement, Value,
};

use crate::preset_ids::PRESET_IDS;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        // FK-Prüfung aus (vor BEGIN, sonst wirkungslos): der Umbau hängt Kinder
        // und Eltern um; die Prüfung am Ende stellt die Konsistenz sicher.
        db.execute_unprepared("PRAGMA foreign_keys = OFF").await?;
        db.execute_unprepared("BEGIN").await?;
        let result = async {
            rekey_presets(db).await?;
            assert_fks_intact(db).await
        }
        .await;
        let result = match result {
            Ok(()) => db.execute_unprepared("COMMIT").await.map(|_| ()),
            Err(e) => {
                db.execute_unprepared("ROLLBACK").await.ok();
                Err(e)
            }
        };
        db.execute_unprepared("PRAGMA foreign_keys = ON").await.ok();
        result
    }

    /// Nicht rückbaubar: die IDs sind deterministisch und bereits auf andere
    /// Geräte übertragen. Nichts zu tun.
    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}

/// Hängt alle Presets auf ihre statische UUID um. Muss mit **ausgeschalteter**
/// FK-Prüfung laufen (`fabric.kind_of_fabric_id` zeigt auf `kind_of_fabric`).
pub async fn rekey_presets<C: ConnectionTrait>(db: &C) -> Result<(), DbErr> {
    for (preset_key, static_id) in PRESET_IDS {
        let old = ids(
            db,
            "SELECT id FROM kind_of_fabric WHERE preset_key = ? AND id <> ?",
            vec![Value::from(preset_key), Value::from(static_id)],
        )
        .await?;
        let Some(old_id) = old.first() else {
            continue; // schon statisch oder Preset nicht vorhanden
        };

        // Betroffene Stoffe merken, bevor ihre Referenz umgeschrieben wird.
        let fabrics = ids(
            db,
            "SELECT id FROM fabric WHERE kind_of_fabric_id = ?",
            vec![Value::from(old_id.as_str())],
        )
        .await?;
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "UPDATE fabric SET kind_of_fabric_id = ? WHERE kind_of_fabric_id = ?",
            vec![Value::from(static_id), Value::from(old_id.as_str())],
        ))
        .await?;
        forget_row(db, "kind_of_fabric", old_id).await?;
        for fabric_id in &fabrics {
            forget_row(db, "fabric", fabric_id).await?;
        }

        if ids(
            db,
            "SELECT id FROM kind_of_fabric WHERE id = ?",
            vec![Value::from(static_id)],
        )
        .await?
        .is_empty()
        {
            db.execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "UPDATE kind_of_fabric SET id = ? WHERE id = ?",
                vec![Value::from(static_id), Value::from(old_id.as_str())],
            ))
            .await?;
        } else {
            // Beide Zeilen vorhanden (etwa halb umgestellter Sync): die statische
            // gewinnt, das Duplikat der alten ID entfällt. Die Stoffe zeigen
            // bereits auf die statische ID.
            db.execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "DELETE FROM kind_of_fabric WHERE id = ?",
                vec![Value::from(old_id.as_str())],
            ))
            .await?;
        }
    }
    Ok(())
}

/// Verwirft die Sync-Metadaten einer Zeile (Versionierung übernimmt der Backfill).
async fn forget_row<C: ConnectionTrait>(
    db: &C,
    entity: &str,
    row_uid: &str,
) -> Result<(), DbErr> {
    for sql in [
        "DELETE FROM row_version WHERE entity = ? AND row_uid = ?",
        "DELETE FROM row_meta WHERE entity = ? AND row_uid = ?",
        "DELETE FROM conflict WHERE entity = ? AND row_uid = ?",
    ] {
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            sql,
            vec![Value::from(entity), Value::from(row_uid)],
        ))
        .await?;
    }
    // Aliase auf die alte ID zeigen nach dem Umbau ins Leere.
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "DELETE FROM sync_alias WHERE entity = ? AND (from_uid = ? OR to_uid = ?)",
        vec![
            Value::from(entity),
            Value::from(row_uid),
            Value::from(row_uid),
        ],
    ))
    .await?;
    Ok(())
}

/// Erste Spalte aller Zeilen einer Abfrage.
async fn ids<C: ConnectionTrait>(
    db: &C,
    sql: &str,
    values: Vec<Value>,
) -> Result<Vec<String>, DbErr> {
    db.query_all_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        sql,
        values,
    ))
    .await?
    .into_iter()
    .map(|row| row.try_get_by_index(0))
    .collect()
}

/// Bricht ab, wenn der Umbau eine Fremdschlüssel-Referenz verloren hätte.
async fn assert_fks_intact<C: ConnectionTrait>(db: &C) -> Result<(), DbErr> {
    let broken = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "PRAGMA foreign_key_check",
        ))
        .await?;
    if !broken.is_empty() {
        return Err(DbErr::Migration(format!(
            "Preset-Re-Key abgebrochen: {} FK-Verletzung(en)",
            broken.len()
        )));
    }
    Ok(())
}
