//! Migration: `sizes` und `notes` auf der `pattern`-Tabelle ergänzen.
//!
//! `sizes` speichert eine JSON-Liste von Größen (z. B. `["74","152"]`),
//! `notes` beliebiges HTML mit mehrzeiligen Notizen.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // SQLite erlaubt nur ein ADD COLUMN pro ALTER TABLE → je Spalte eine Anweisung.
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("pattern"))
                    .add_column(ColumnDef::new(Alias::new("sizes")).text().null())
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("pattern"))
                    .add_column(ColumnDef::new(Alias::new("notes")).text().null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // SQLite erlaubt nur ein DROP COLUMN pro ALTER TABLE → je Spalte eine Anweisung.
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("pattern"))
                    .drop_column(Alias::new("sizes"))
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("pattern"))
                    .drop_column(Alias::new("notes"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
