//! Migration: `preview_path` auf der `file`-Tabelle ergänzen.
//!
//! Fotos werden im Original gespeichert (für Download/Teilen) und zusätzlich
//! als verkleinerte Vorschau (schnellere Anzeige). `preview_path` hält den Pfad
//! zur Vorschau; `path` bleibt das Original.

use sea_orm_migration::prelude::*;
use sea_orm_migration::schema::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("file"))
                    .add_column(string_null(Alias::new("preview_path")))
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
                    .drop_column(Alias::new("preview_path"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
