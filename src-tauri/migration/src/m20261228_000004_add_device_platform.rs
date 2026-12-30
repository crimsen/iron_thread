//! Migration: `platform` auf der `device`-Tabelle ergänzen.
//!
//! Anzeige-Plattform eines Geräts (`ios`, `android`, `linux`, `macos`,
//! `windows`), damit die Geräteliste einen Typ statt nur einer rohen UUID
//! zeigen kann. Rein additiv.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            "ALTER TABLE device ADD COLUMN platform TEXT NULL",
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared("ALTER TABLE device DROP COLUMN platform")
            .await?;
        Ok(())
    }
}
