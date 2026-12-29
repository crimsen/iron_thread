pub use sea_orm_migration::prelude::*;

mod m20220101_000001_create_table;
mod m20260227_115403_fill_kind_of_fabric;
mod m20260401_072415_add_fabric_length_to_fabric_x_project;
mod m20260408_074450_add_fotopath;
mod m20260408_183817_add_pattern_path;
mod m20260409_190015_update_project_for_fotos;
mod m20260410_000001_unify_file_table;
mod m20261206_000001_add_preview_path;
mod m20261207_000001_add_preset_key;
mod m20261207_000002_add_fabric_total_costs;
mod m20261207_000003_add_fabric_hidden;
mod m20261226_000001_add_pattern_sizes_notes;
mod m20261226_000002_add_pattern_x_project_size;
mod m20261226_000003_add_project_notes;
mod m20261227_000001_add_file_display_name;
mod m20261228_000001_uuid_primary_keys;
mod m20261228_000002_add_sync_tables;
mod m20261228_000003_add_device_address;
mod m20261228_000004_add_device_platform;
mod m20261228_000005_add_sync_alias;
pub mod m20261228_000006_preset_static_ids;
mod m20261228_000007_add_person;
mod m20261229_000001_add_folders_and_categories;
mod m20261229_000002_add_knowledge;
pub mod m20261229_000003_add_device_pairing_confirmation;
pub mod preset_ids;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20220101_000001_create_table::Migration),
            Box::new(m20260227_115403_fill_kind_of_fabric::Migration),
            Box::new(m20260401_072415_add_fabric_length_to_fabric_x_project::Migration),
            Box::new(m20260408_074450_add_fotopath::Migration),
            Box::new(m20260408_183817_add_pattern_path::Migration),
            Box::new(m20260409_190015_update_project_for_fotos::Migration),
            Box::new(m20260410_000001_unify_file_table::Migration),
            Box::new(m20261206_000001_add_preview_path::Migration),
            Box::new(m20261207_000001_add_preset_key::Migration),
            Box::new(m20261207_000002_add_fabric_total_costs::Migration),
            Box::new(m20261207_000003_add_fabric_hidden::Migration),
            Box::new(m20261226_000001_add_pattern_sizes_notes::Migration),
            Box::new(m20261226_000002_add_pattern_x_project_size::Migration),
            Box::new(m20261226_000003_add_project_notes::Migration),
            Box::new(m20261227_000001_add_file_display_name::Migration),
            Box::new(m20261228_000001_uuid_primary_keys::Migration),
            Box::new(m20261228_000002_add_sync_tables::Migration),
            Box::new(m20261228_000003_add_device_address::Migration),
            Box::new(m20261228_000004_add_device_platform::Migration),
            Box::new(m20261228_000005_add_sync_alias::Migration),
            Box::new(m20261228_000006_preset_static_ids::Migration),
            Box::new(m20261228_000007_add_person::Migration),
            Box::new(m20261229_000001_add_folders_and_categories::Migration),
            Box::new(m20261229_000002_add_knowledge::Migration),
            Box::new(m20261229_000003_add_device_pairing_confirmation::Migration),
        ]
    }
}
