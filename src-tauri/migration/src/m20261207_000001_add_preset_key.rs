//! Migration: `preset_key` auf der `kind_of_fabric`-Tabelle ergänzen.
//!
//! Die geseedeten Standard-Stoffarten bekommen einen stabilen Slug (`preset_key`),
//! damit der Anzeigename mehrsprachig über i18n aufgelöst werden kann. `name`
//! bleibt als Fallback (deutsch) erhalten; umbenannte Presets werden zu eigenen
//! Stoffarten (`preset_key = NULL`).

use sea_orm_migration::prelude::*;
use sea_orm_migration::schema::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// (aktueller deutscher Seed-Name, i18n-Slug)
const PRESETS: [(&str, &str); 23] = [
    ("Baumwollwebware", "cotton"),
    ("Webware Jacquard", "jacquard"),
    ("Viskose Webware", "viscose"),
    ("(Stretch-)Satin", "satin"),
    ("Leinen", "linen"),
    ("Jeans/Denim", "denim"),
    ("Canvas/Segeltuch", "canvas"),
    ("Cord", "corduroy"),
    ("Velvet/Samt", "velvet"),
    ("Seide", "silk"),
    ("Voile", "voile"),
    ("Batist", "batiste"),
    ("Chiffon", "chiffon"),
    ("Krepp", "crepe"),
    ("Chambray", "chambray"),
    ("Tüll", "tulle"),
    ("Frottee", "terry"),
    ("Musselin/Spucktuch Stoff", "muslin"),
    ("Molton", "molton"),
    ("Flanell", "flannel"),
    ("Pique/Pikee", "pique"),
    ("Seersucker", "seersucker"),
    ("Tweed", "tweed"),
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("kind_of_fabric"))
                    .add_column(string_null(Alias::new("preset_key")))
                    .to_owned(),
            )
            .await?;

        let db = manager.get_connection();
        for (name, key) in PRESETS {
            let escaped = name.replace('\'', "''");
            db.execute_unprepared(&format!(
                "UPDATE kind_of_fabric SET preset_key = '{key}' WHERE name = '{escaped}'"
            ))
            .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("kind_of_fabric"))
                    .drop_column(Alias::new("preset_key"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
