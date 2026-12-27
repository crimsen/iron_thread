//! Migration: `display_name` auf der `file`-Tabelle ergänzen.
//!
//! Speichert einen optionalen, vom Nutzer vergebenen Anzeigenamen für eine Datei
//! (z. B. ein Schnittmuster-PDF). Der gespeicherte Dateiname bleibt `<uuid>.pdf`.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("file"))
                    .add_column(
                        ColumnDef::new(Alias::new("display_name"))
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
                    .drop_column(Alias::new("display_name"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
