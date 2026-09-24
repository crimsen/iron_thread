//! Migration: file-Tabelle erweitern, fabric_id/project_id aus fabric/project entfernen.

use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared("PRAGMA foreign_keys = OFF").await?;

        manager.alter_table(Table::alter().table(Alias::new("file")).add_column(integer_null(Alias::new("fabric_id"))).to_owned()).await?;
        manager.alter_table(Table::alter().table(Alias::new("file")).add_column(integer_null(Alias::new("project_id"))).to_owned()).await?;
        manager.alter_table(Table::alter().table(Alias::new("file")).add_column(ColumnDef::new(Alias::new("is_main")).boolean().default(false)).to_owned()).await?;

        db.execute_unprepared("UPDATE file SET fabric_id = (SELECT f.id FROM fabric f WHERE f.file_id = file.id) WHERE EXISTS (SELECT 1 FROM fabric f WHERE f.file_id = file.id)").await?;
        db.execute_unprepared("UPDATE file SET project_id = (SELECT p.id FROM project p WHERE p.file_id = file.id), is_main = 1 WHERE EXISTS (SELECT 1 FROM project p WHERE p.file_id = file.id)").await?;

        manager.create_table(Table::create().table("file_new").if_not_exists()
            .col(pk_auto(FileNew::Id)).col(string(FileNew::Path))
            .col(integer_null(FileNew::PatternId)).col(integer_null(FileNew::FabricId))
            .col(integer_null(FileNew::ProjectId))
            .col(ColumnDef::new(FileNew::IsMain).boolean().default(false))
            .foreign_key(ForeignKey::create().name("fk-file-pattern").from(FileNew::Table,FileNew::PatternId).to(Alias::new("pattern"),Alias::new("id")).on_delete(ForeignKeyAction::Cascade).on_update(ForeignKeyAction::Cascade))
            .foreign_key(ForeignKey::create().name("fk-file-fabric").from(FileNew::Table,FileNew::FabricId).to(Alias::new("fabric"),Alias::new("id")).on_delete(ForeignKeyAction::Cascade).on_update(ForeignKeyAction::Cascade))
            .foreign_key(ForeignKey::create().name("fk-file-project").from(FileNew::Table,FileNew::ProjectId).to(Alias::new("project"),Alias::new("id")).on_delete(ForeignKeyAction::Cascade).on_update(ForeignKeyAction::Cascade))
            .to_owned()).await?;
        db.execute_unprepared("INSERT INTO file_new (id,path,pattern_id,fabric_id,project_id,is_main) SELECT id,path,pattern_id,fabric_id,project_id,is_main FROM file").await?;
        manager.drop_table(Table::drop().table(Alias::new("file")).to_owned()).await?;
        manager.rename_table(Table::rename().table("file_new",Alias::new("file")).to_owned()).await?;

        manager.create_table(Table::create().table("fabric_new").if_not_exists()
            .col(pk_auto(FabNew::Id)).col(string_null(FabNew::Name))
            .col(float_null(FabNew::Length)).col(float_null(FabNew::Width))
            .col(float_null(FabNew::Costs)).col(string_null(FabNew::Producer))
            .col(integer_null(FabNew::KindOfFabricId)).col(date_null(FabNew::DateOfPurchase))
            .foreign_key(ForeignKey::create().name("fk-fab-kof").from(FabNew::Table,FabNew::KindOfFabricId).to(Alias::new("kind_of_fabric"),Alias::new("id")).on_delete(ForeignKeyAction::Restrict).on_update(ForeignKeyAction::Cascade))
            .to_owned()).await?;
        db.execute_unprepared("INSERT INTO fabric_new (id,name,length,width,costs,producer,kind_of_fabric_id,date_of_purchase) SELECT id,name,length,width,costs,producer,kind_of_fabric_id,date_of_purchase FROM fabric").await?;
        manager.drop_table(Table::drop().table(Alias::new("fabric")).to_owned()).await?;
        manager.rename_table(Table::rename().table("fabric_new",Alias::new("fabric")).to_owned()).await?;

        manager.create_table(Table::create().table("project_new").if_not_exists()
            .col(pk_auto(ProjNew::Id)).col(string(ProjNew::Name))
            .col(integer_null(ProjNew::Size))
            .to_owned()).await?;
        db.execute_unprepared("INSERT INTO project_new (id,name,size) SELECT id,name,size FROM project").await?;
        manager.drop_table(Table::drop().table(Alias::new("project")).to_owned()).await?;
        manager.rename_table(Table::rename().table("project_new",Alias::new("project")).to_owned()).await?;

        db.execute_unprepared("PRAGMA foreign_keys = ON").await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared("PRAGMA foreign_keys = OFF").await?;

        // Reverse: project bekommt file_id (Hauptfoto via is_main)
        manager.create_table(Table::create().table("project_old").if_not_exists()
            .col(pk_auto(ProjOld::Id)).col(string(ProjOld::Name))
            .col(integer_null(ProjOld::Size)).col(integer_null(ProjOld::FileId))
            .to_owned()).await?;
        db.execute_unprepared("INSERT INTO project_old (id,name,size,file_id) SELECT p.id,p.name,p.size,f.id FROM project p LEFT JOIN file f ON f.project_id=p.id AND f.is_main=1").await?;
        manager.drop_table(Table::drop().table(Alias::new("project")).to_owned()).await?;
        manager.rename_table(Table::rename().table("project_old",Alias::new("project")).to_owned()).await?;

        // Reverse: fabric bekommt file_id
        manager.create_table(Table::create().table("fabric_old").if_not_exists()
            .col(pk_auto(FabOld::Id)).col(string_null(FabOld::Name))
            .col(float_null(FabOld::Length)).col(float_null(FabOld::Width))
            .col(float_null(FabOld::Costs)).col(string_null(FabOld::Producer))
            .col(integer_null(FabOld::KindOfFabricId)).col(date_null(FabOld::DateOfPurchase))
            .col(integer_null(FabOld::FileId))
            .foreign_key(ForeignKey::create().name("fk-fab-file").from(FabOld::Table,FabOld::FileId).to(Alias::new("file"),Alias::new("id")).on_delete(ForeignKeyAction::Restrict).on_update(ForeignKeyAction::Cascade))
            .foreign_key(ForeignKey::create().name("fk-fab-kof").from(FabOld::Table,FabOld::KindOfFabricId).to(Alias::new("kind_of_fabric"),Alias::new("id")).on_delete(ForeignKeyAction::Restrict).on_update(ForeignKeyAction::Cascade))
            .to_owned()).await?;
        db.execute_unprepared("INSERT INTO fabric_old (id,name,length,width,costs,producer,kind_of_fabric_id,date_of_purchase,file_id) SELECT f.id,f.name,f.length,f.width,f.costs,f.producer,f.kind_of_fabric_id,f.date_of_purchase,file.id FROM fabric f LEFT JOIN file ON file.fabric_id=f.id").await?;
        manager.drop_table(Table::drop().table(Alias::new("fabric")).to_owned()).await?;
        manager.rename_table(Table::rename().table("fabric_old",Alias::new("fabric")).to_owned()).await?;

        // Reverse: file verliert fabric_id, project_id, is_main
        manager.create_table(Table::create().table("file_old").if_not_exists()
            .col(pk_auto(FileOld::Id)).col(string(FileOld::Path))
            .col(integer_null(FileOld::PatternId))
            .foreign_key(ForeignKey::create().name("fk-file-pat").from(FileOld::Table,FileOld::PatternId).to(Alias::new("pattern"),Alias::new("id")).on_delete(ForeignKeyAction::Cascade).on_update(ForeignKeyAction::Cascade))
            .to_owned()).await?;
        db.execute_unprepared("INSERT INTO file_old (id,path,pattern_id) SELECT id,path,pattern_id FROM file").await?;
        manager.drop_table(Table::drop().table(Alias::new("file")).to_owned()).await?;
        manager.rename_table(Table::rename().table("file_old",Alias::new("file")).to_owned()).await?;

        db.execute_unprepared("PRAGMA foreign_keys = ON").await?;
        Ok(())
    }
}

#[derive(DeriveIden)]
enum FileNew { Table, Id, Path, PatternId, FabricId, ProjectId, IsMain }

#[derive(DeriveIden)]
enum FabNew { Table, Id, Name, Length, Width, Costs, Producer, KindOfFabricId, DateOfPurchase }

#[allow(dead_code)]
#[derive(DeriveIden)]
enum ProjNew { Table, Id, Name, Size }

#[allow(dead_code)]
#[derive(DeriveIden)]
enum ProjOld { Table, Id, Name, Size, FileId }

#[derive(DeriveIden)]
enum FabOld { Table, Id, Name, Length, Width, Costs, Producer, KindOfFabricId, DateOfPurchase, FileId }

#[derive(DeriveIden)]
enum FileOld { Table, Id, Path, PatternId }
