//! Migration: No-op migration for pattern files.
//!
//! Pattern PDFs are now stored in the unified `file` table
//! (created in migration m20260408_074450_add_fotopath).
//! This table exists as a placeholder for backward compatibility.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        // No-op: Pattern PDFs are handled by the `file` table from the fotopath migration.
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        // No-op: Nothing to revert.
        Ok(())
    }
}
