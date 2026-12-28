use migration::MigratorTrait;
use sea_orm::{ConnectOptions, Database, DatabaseConnection, DbErr};
use tauri::Manager;

pub async fn init(app: &tauri::App) -> Result<DatabaseConnection, DbErr> {
    let app_dir = app
        .path()
        .app_data_dir()
        .expect("Failed to get app data dir");
    std::fs::create_dir_all(&app_dir).ok();

    let db_path = app_dir.join("iron_thread.db");
    log::info!("db_path: {:?}", db_path);
    let db_url = format!("sqlite:{}?mode=rwc", db_path.display());

    let mut opt = ConnectOptions::new(db_url);
    opt.sqlx_logging(false);
    let db = Database::connect(opt).await?;

    migration::Migrator::up(&db, None).await?;
    ensure_local_device(&db).await?;
    // Bestandsdaten (vor dem Sync-Feature) versionieren, damit der erste Sync
    // sie überträgt. Best effort: ein Fehler darf den App-Start nicht verhindern.
    match crate::sync::backfill::backfill_unversioned_rows(&db).await {
        Ok(0) => {}
        Ok(n) => log::info!("sync backfill: {n} row(s) versioned"),
        Err(e) => log::error!("sync backfill failed: {e}"),
    }
    Ok(db)
}

/// Ensure exactly one local device row exists.
///
/// The `device_id` is this install's permanent sync identity; it is created once
/// and stored in the `device` table (`is_local = 1`). Later sync reuses it.
pub async fn ensure_local_device(db: &DatabaseConnection) -> Result<(), DbErr> {
    use sea_orm::{
        ActiveModelTrait, ActiveValue::Set, ColumnTrait, EntityTrait,
        QueryFilter,
    };

    use crate::entities::{device, prelude::Device};

    let existing = Device::find()
        .filter(device::Column::IsLocal.eq(true))
        .one(db)
        .await?;
    if existing.is_some() {
        return Ok(());
    }

    let model = device::ActiveModel {
        device_id: Set(crate::utils::new_uuid()),
        name: Set(None),
        public_key: Set(None),
        is_local: Set(true),
        local_seq: Set(0),
        last_seen: Set(None),
        revoked: Set(false),
        address: Set(None),
    };
    model.insert(db).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{device, prelude::Device};
    use migration::MigratorTrait;
    use sea_orm::{
        ColumnTrait, ConnectOptions, Database, EntityTrait, QueryFilter,
    };

    /// `ensure_local_device` legt genau eine lokale Gerätezeile an und ist idempotent.
    #[tokio::test]
    async fn ensure_local_device_creates_exactly_one_and_is_idempotent() {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        migration::Migrator::up(&db, None).await.unwrap();

        ensure_local_device(&db).await.unwrap();
        ensure_local_device(&db).await.unwrap();

        let locals = Device::find()
            .filter(device::Column::IsLocal.eq(true))
            .all(&db)
            .await
            .unwrap();
        assert_eq!(locals.len(), 1, "genau eine lokale Gerätezeile");
        assert!(!locals[0].device_id.is_empty(), "device_id gesetzt");
        assert_eq!(locals[0].local_seq, 0);
        assert!(!locals[0].revoked);
    }
}
