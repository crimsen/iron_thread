//! Migration: `size` auf der `pattern_x_project`-Tabelle ergänzen.
//!
//! Speichert das pro Projekt gewählte Größen-Label (z. B. `"M"` oder `"80"`)
//! für ein Schnittmuster in diesem Projekt. `NULL` = keine Größe gewählt.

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
                    .table(Alias::new("pattern_x_project"))
                    .add_column(ColumnDef::new(Alias::new("size")).text().null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("pattern_x_project"))
                    .drop_column(Alias::new("size"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
