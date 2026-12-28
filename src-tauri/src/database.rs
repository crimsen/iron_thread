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
/// `name`/`platform` are display labels for the paired peer: they are (re)filled
/// on every start, so existing installs get them without a re-pairing.
pub async fn ensure_local_device(db: &DatabaseConnection) -> Result<(), DbErr> {
    use sea_orm::{
        ActiveModelTrait, ActiveValue::Set, ColumnTrait, EntityTrait,
        QueryFilter,
    };

    use crate::entities::{device, prelude::Device};

    let (hostname, platform) = local_labels();
    let existing = Device::find()
        .filter(device::Column::IsLocal.eq(true))
        .one(db)
        .await?;
    let Some(existing) = existing else {
        let model = device::ActiveModel {
            device_id: Set(crate::utils::new_uuid()),
            name: Set(hostname),
            public_key: Set(None),
            is_local: Set(true),
            local_seq: Set(0),
            last_seen: Set(None),
            revoked: Set(false),
            address: Set(None),
            platform: Set(Some(platform)),
        };
        model.insert(db).await?;
        return Ok(());
    };

    // Einen selbst gesetzten Namen nicht überschreiben, Leerfelder auffüllen.
    let name = existing
        .name
        .clone()
        .filter(|n| !n.trim().is_empty())
        .or(hostname);
    if existing.platform.as_deref() == Some(platform.as_str())
        && existing.name == name
    {
        return Ok(());
    }
    let mut active: device::ActiveModel = existing.into();
    active.name = Set(name);
    active.platform = Set(Some(platform));
    active.update(db).await?;
    Ok(())
}

/// Anzeige-Labels dieses Geräts für die Gegenseite: `(Name, Plattform)`.
///
/// Die Plattform ist `ios|android|linux|macos|windows` (sonst `unknown`), der
/// Name der Hostname. Beides dient nur der Anzeige — ein Fehlschlag ist kein
/// Grund, den Start abzubrechen; dann bleibt der Name leer.
fn local_labels() -> (Option<String>, String) {
    let platform = if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    };

    #[cfg(unix)]
    let raw = {
        let mut buf = [0u8; 256];
        // SAFETY: `buf` is a valid writable buffer of exactly `buf.len()` bytes.
        let ok =
            unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) }
                == 0;
        // Without a NUL terminator (truncated/odd result) there is no usable name.
        ok.then(|| std::ffi::CStr::from_bytes_until_nul(&buf).ok())
            .flatten()
            .map(|c| c.to_string_lossy().into_owned())
    };
    #[cfg(windows)]
    let raw = std::env::var("COMPUTERNAME").ok();
    #[cfg(not(any(unix, windows)))]
    let raw: Option<String> = None;

    let name = raw
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case("localhost"));
    (name, platform.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{device, prelude::Device};
    use migration::MigratorTrait;
    use sea_orm::{
        ActiveModelTrait, ColumnTrait, ConnectOptions, Database, EntityTrait,
        QueryFilter,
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
        assert!(
            locals[0].platform.as_deref().is_some_and(|p| !p.is_empty()),
            "Plattform ist gesetzt"
        );
    }

    /// Ein selbst gesetzter Name überlebt, die Plattform wird nachgezogen.
    #[tokio::test]
    async fn ensure_local_device_keeps_a_custom_name() {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        migration::Migrator::up(&db, None).await.unwrap();
        ensure_local_device(&db).await.unwrap();

        let local = Device::find()
            .filter(device::Column::IsLocal.eq(true))
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        let mut active: device::ActiveModel = local.into();
        active.name = sea_orm::ActiveValue::Set(Some("Nähstube".into()));
        active.platform = sea_orm::ActiveValue::Set(None);
        active.update(&db).await.unwrap();

        ensure_local_device(&db).await.unwrap();
        let local = Device::find()
            .filter(device::Column::IsLocal.eq(true))
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(local.name.as_deref(), Some("Nähstube"));
        assert!(local.platform.is_some(), "Plattform nachgezogen");
    }
}
