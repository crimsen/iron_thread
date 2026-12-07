//! Migration: `hidden` auf der `fabric`-Tabelle ergänzen.
//!
//! Stoffe, die noch in Projekten verwendet werden, werden beim Löschen nur
//! ausgeblendet (`hidden = true`) statt gelöscht. Ungenutzte ausgeblendete
//! Stoffe werden später automatisch entfernt.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("fabric"))
                    .add_column(
                        ColumnDef::new(Alias::new("hidden"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("fabric"))
                    .drop_column(Alias::new("hidden"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
