//! Migration: Create unified `file` table and migrate fabric photos.
//!
//! Replaces the previous `foto_path` table with a generic `file` table
//! that can store images for fabrics/projects and PDFs for patterns.
//!
//! # Changes
//! - Creates `file` table: `id`, `path`, `pattern_id` (nullable FK to pattern)
//! - Migrates existing fabric `foto_path` data into `file` table
//! - Replaces `fabric.foto_path_id` with `fabric.file_id`

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        // Step 1: Create the unified `file` table
        // - pattern_id is NULL for fabric/project files,
        //   set to pattern.id for pattern PDFs
        manager
            .create_table(
                Table::create()
                    .table(File::Table)
                    .if_not_exists()
                    .col(pk_auto(File::Id))
                    .col(string(File::Path))
                    .col(integer_null(File::PatternId))
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-file-pattern-id")
                            .from(File::Table, File::PatternId)
                            .to(Pattern::Table, Pattern::Id)
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        // Step 2: Copy existing fabric foto paths into `file`
        db.execute_unprepared("PRAGMA foreign_keys = OFF").await?;
        db.execute_unprepared(
            "INSERT INTO file (path) SELECT foto_path FROM fabric WHERE foto_path IS NOT NULL",
        )
        .await?;

        // Step 3: Create `fabric_new` with `file_id` column instead of `foto_path_id`
        manager
            .create_table(
                Table::create()
                    .table("fabric_new")
                    .if_not_exists()
                    .col(pk_auto(Fabric::Id))
                    .col(string_null(Fabric::Name))
                    .col(float_null(Fabric::Length))
                    .col(float_null(Fabric::Width))
                    .col(float_null(Fabric::Costs))
                    .col(string_null(Fabric::Producer))
                    .col(integer_null(Fabric::KindOfFabricId))
                    .col(date_null(Fabric::DateOfPurchase))
                    .col(integer_null(Fabric::FileId))
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-fabric-file-id")
                            .from(Fabric::Table, Fabric::FileId)
                            .to(File::Table, File::Id)
                            .on_delete(ForeignKeyAction::Restrict)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-fabric-kind-of-fabric-id")
                            .from(Fabric::Table, Fabric::KindOfFabricId)
                            .to(KindOfFabric::Table, KindOfFabric::Id)
                            .on_delete(ForeignKeyAction::Restrict)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        // Step 4: Migrate data - map old `foto_path` strings to new `file.id` references
        db.execute_unprepared(
            "INSERT INTO fabric_new (id, name, length, width, costs, producer, kind_of_fabric_id, date_of_purchase, file_id) \
             SELECT f.id, f.name, f.length, f.width, f.costs, f.producer, f.kind_of_fabric_id, f.date_of_purchase, p.id \
             FROM fabric f LEFT JOIN file p ON f.foto_path = p.path",
        )
        .await?;

        // Step 5: Replace old `fabric` with new `fabric_new`
        manager
            .drop_table(Table::drop().table(Fabric::Table).to_owned())
            .await?;
        manager
            .rename_table(
                Table::rename()
                    .table("fabric_new", Fabric::Table)
                    .to_owned(),
            )
            .await?;
        db.execute_unprepared("PRAGMA foreign_keys = ON").await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared("PRAGMA foreign_keys = OFF").await?;

        // Recreate old fabric table with `foto_path` string column
        manager
            .create_table(
                Table::create()
                    .table("fabric_old")
                    .if_not_exists()
                    .col(pk_auto(Fabric::Id))
                    .col(string_null(Fabric::Name))
                    .col(float_null(Fabric::Length))
                    .col(float_null(Fabric::Width))
                    .col(float_null(Fabric::Costs))
                    .col(string_null(Fabric::FotoPath))
                    .col(string_null(Fabric::Producer))
                    .col(integer_null(Fabric::KindOfFabricId))
                    .col(date_null(Fabric::DateOfPurchase))
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-fabric-kind-of-fabric-id")
                            .from(Fabric::Table, Fabric::KindOfFabricId)
                            .to(KindOfFabric::Table, KindOfFabric::Id)
                            .on_delete(ForeignKeyAction::Restrict)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        // Copy data back: resolve `file_id` back to file paths
        db.execute_unprepared(
            "INSERT INTO fabric_old (id, name, length, width, costs, producer, kind_of_fabric_id, date_of_purchase, foto_path) \
             SELECT f.id, f.name, f.length, f.width, f.costs, f.producer, f.kind_of_fabric_id, f.date_of_purchase, p.path \
             FROM fabric f LEFT JOIN file p ON f.file_id = p.id",
        )
        .await?;

        // Clean up new tables and rename back
        manager
            .drop_table(Table::drop().table(File::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(Fabric::Table).to_owned())
            .await?;
        manager
            .rename_table(
                Table::rename()
                    .table("fabric_old", Fabric::Table)
                    .to_owned(),
            )
            .await?;
        db.execute_unprepared("PRAGMA foreign_keys = ON").await?;
        Ok(())
    }
}

/// Schema identifiers for the `file` table.
#[derive(DeriveIden)]
enum File {
    Table,
    Id,
    Path,
    PatternId,
}

/// Schema identifiers for the `fabric` table columns.
#[derive(DeriveIden)]
enum Fabric {
    Table,
    Id,
    Name,
    Length,
    Width,
    Costs,
    Producer,
    DateOfPurchase,
    KindOfFabricId,
    FotoPath,
    FileId,
}

#[derive(DeriveIden)]
enum Pattern {
    Table,
    Id,
}

#[allow(dead_code)]
#[derive(DeriveIden)]
enum Project {
    Table,
    Id,
}

#[derive(DeriveIden)]
pub enum KindOfFabric {
    Table,
    Id,
}
