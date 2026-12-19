//! Migration: `total_costs` auf der `fabric`-Tabelle ergänzen.
//!
//! Erlaubt es, den insgesamt bezahlten Betrag zu erfassen; `costs`
//! (Preis pro Meter) wird daraus abgeleitet. Für bestehende Stoffe wird
//! `total_costs` aus `costs × length` rekonstruiert.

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
                    .table(Alias::new("fabric"))
                    .add_column(float_null(Alias::new("total_costs")))
                    .to_owned(),
            )
            .await?;

        // Bestehende Stoffe: Gesamtpreis aus Preis/m × Länge rekonstruieren.
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"UPDATE fabric SET total_costs = costs * "length"
               WHERE costs IS NOT NULL AND "length" IS NOT NULL"#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("fabric"))
                    .drop_column(Alias::new("total_costs"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
