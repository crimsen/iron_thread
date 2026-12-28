//! Migration: `address` auf der `device`-Tabelle ergänzen.
//!
//! Letzte bekannte Netzwerkadresse eines gekoppelten Geräts (`ip:port`), damit
//! eine Sitzung ohne erneutes Koppeln gestartet werden kann. Rein additiv.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared("ALTER TABLE device ADD COLUMN address TEXT NULL")
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared("ALTER TABLE device DROP COLUMN address")
            .await?;
        Ok(())
    }
}
