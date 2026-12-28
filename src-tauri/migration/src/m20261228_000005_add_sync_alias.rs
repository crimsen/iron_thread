//! Migration: dauerhafte Zeilen-Aliase für den Sync (`sync_alias`).
//!
//! Eine Peer-UID, die beim Anwenden auf eine lokale Zeile umgebogen wurde (etwa
//! eine Stoffart, die über `preset_key`/`name` auf die lokale Zeile zeigt), bleibt
//! so auch in späteren Sitzungen auflösbar — auch wenn der Peer die Zeile nicht
//! erneut sendet. Rein additiv.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                "CREATE TABLE sync_alias (
                    entity   TEXT NOT NULL,
                    from_uid TEXT NOT NULL,
                    to_uid   TEXT NOT NULL,
                    PRIMARY KEY (entity, from_uid)
                )",
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP TABLE IF EXISTS sync_alias")
            .await?;
        Ok(())
    }
}
