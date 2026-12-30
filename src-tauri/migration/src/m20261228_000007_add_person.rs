//! Migration: `person`-Tabelle anlegen und `person_id` auf `project`/`file`
//! ergänzen.
//!
//! Bewusst ohne Fremdschlüssel-Constraints (wie bei `notes`): Verknüpfungen und
//! Fotos werden beim Löschen im Code aufgeräumt.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("person"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .text()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("name")).text().null())
                    .col(
                        ColumnDef::new(Alias::new("measurements"))
                            .text()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("notes")).text().null())
                    .to_owned(),
            )
            .await?;

        // SQLite erlaubt nur ein ADD COLUMN pro ALTER TABLE.
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("project"))
                    .add_column(
                        ColumnDef::new(Alias::new("person_id"))
                            .text()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("file"))
                    .add_column(
                        ColumnDef::new(Alias::new("person_id"))
                            .text()
                            .null(),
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
                    .table(Alias::new("file"))
                    .drop_column(Alias::new("person_id"))
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("project"))
                    .drop_column(Alias::new("person_id"))
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(Table::drop().table(Alias::new("person")).to_owned())
            .await?;
        Ok(())
    }
}
