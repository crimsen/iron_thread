//! Migration: `notes` auf der `project`-Tabelle ergänzen.
//!
//! `notes` speichert beliebiges HTML mit mehrzeiligen Notizen — analog zu
//! `pattern.notes`.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // SQLite erlaubt nur ein ADD COLUMN pro ALTER TABLE.
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("project"))
                    .add_column(ColumnDef::new(Alias::new("notes")).text().null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("project"))
                    .drop_column(Alias::new("notes"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
