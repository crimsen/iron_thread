use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        for sql in [
            "CREATE TABLE knowledge (
                id TEXT NOT NULL PRIMARY KEY,
                name TEXT NOT NULL,
                notes TEXT NULL,
                folder_id TEXT NULL
            )",
            "CREATE INDEX ix_knowledge_folder ON knowledge (folder_id)",
            // Explicit deletion allows sync to protect concurrent attachments.
            "ALTER TABLE file ADD COLUMN knowledge_id TEXT NULL REFERENCES knowledge (id)",
            "CREATE INDEX ix_file_knowledge ON file (knowledge_id)",
        ] {
            db.execute_unprepared(sql).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        // As with folders, rolling back a schema that has been used for sync
        // does not support syncing with an older client.
        for sql in [
            "DELETE FROM file WHERE knowledge_id IS NOT NULL",
            "DROP INDEX ix_file_knowledge",
            "ALTER TABLE file DROP COLUMN knowledge_id",
            "DROP TABLE knowledge",
        ] {
            db.execute_unprepared(sql).await?;
        }
        Ok(())
    }

    fn use_transaction(&self) -> Option<bool> {
        Some(true)
    }
}
