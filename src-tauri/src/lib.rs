use sea_orm::DatabaseConnection;
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
use tauri::Emitter;
use tauri::Manager;
use tauri_plugin_log::{Target, TargetKind};
use tauri_plugin_multicast_lock::MulticastLockExt;

use commands::sync_commands::PendingPairing;

pub struct DbState {
    pub db: DatabaseConnection,
}

mod commands;
mod database;
mod dtos;
mod entities;
mod error;
mod sync;
mod utils;

// Initializes reqwest's default Android certificate verifier with the app `Context`,
// so it uses the system trust store instead of panicking on the first HTTPS check.
// Must not run at the top of `run()`: Tao starts that on its own thread before the
// Android `Context` exists. MainActivity.kt calls this JNI entry before onCreate.
#[cfg(target_os = "android")]
#[jni::jni_mangle("de.ironthread.app.MainActivity")]
pub fn init_platform_verifier<'local>(
    mut env: jni::EnvUnowned<'local>,
    _activity: jni::objects::JObject<'local>,
    context: jni::objects::JObject<'local>,
) {
    env.with_env(|env| {
        rustls_platform_verifier::android::init_with_env(env, context)
    })
    .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Install a process-default rustls crypto provider. reqwest (pulled by tauri
    // on Android/iOS) is built without a bundled provider and panics otherwise.
    // `ring` is used because sqlx/rustls already compile it; aws-lc-rs would add a
    // second provider and a heavier Android toolchain. Deprecation = no post-quantum.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_native_camera::init())
        .plugin(tauri_plugin_fs::init())
        // Buffer for PDFs handed over by the OS; registered before `run`, so the
        // run loop can stage into it even on a cold-start "open with".
        .manage(commands::opened_file_commands::OpenedFiles::default())
        // Buffer für per Deep-Link empfangene Kopplungs-URLs (Kaltstart).
        .manage(PendingPairing::default())
        .manage(commands::sync_commands::SyncServer::default())
        .manage(commands::sync_commands::PairingState::default())
        .manage(commands::sync_commands::DiscoveryState::default())
        .plugin(
            tauri_plugin_log::Builder::default()
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir { file_name: None }),
                    #[cfg(not(any(
                        target_os = "android",
                        target_os = "ios"
                    )))]
                    Target::new(TargetKind::Webview),
                ])
                .level(if cfg!(debug_assertions) {
                    log::LevelFilter::Debug
                } else {
                    log::LevelFilter::Warn
                })
                // .level_for("iron_thread", log::LevelFilter::Debug)
                // mDNS logs every packet at debug/info; that floods the device log.
                .level_for("mdns_sd", log::LevelFilter::Warn)
                .level_for("if_addrs", log::LevelFilter::Warn)
                .build(),
        )
        .plugin(tauri_plugin_sql::Builder::new().build())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_system_bars::init())
        .plugin(tauri_plugin_orientation::init())
        .plugin(tauri_plugin_qr_scan::init())
        .plugin(tauri_plugin_multicast_lock::init())
        .plugin(tauri_plugin_os::init());
    // Native save dialog for the desktop backup export (desktop-only dependency).
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_dialog::init());
    // In-app self-update (#34). The updater reads `plugins.updater`, which exists only
    // in `tauri.windows.conf.json`; registering it on Linux/macOS leaves the plugin
    // with a null config and aborts startup ("invalid type: null, expected struct
    // Config"). Windows is the only platform with an update channel.
    #[cfg(target_os = "windows")]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    builder
        .setup(|app| {
            // Recover an interrupted/finished restore BEFORE migrations run: a confirmed
            // journal must swap the live data in (or roll back) before `mode=rwc` opens
            // the DB, otherwise SQLite could create an empty file over a broken state.
            // Fail closed: an uncertain recovery state must abort startup rather than
            // let DB init / orphan cleanup run over possibly-broken data.
            if let Err(e) =
                crate::commands::restore_commands::recover_pending_restore(
                    app.handle(),
                )
            {
                log::error!("recover_pending_restore failed: {}", e);
                return Err(e.into());
            }

            let db = tauri::async_runtime::block_on(database::init(app))?;
            app.manage(DbState { db: db.clone() });

            // Convert stored absolute paths to relative first (base-independent),
            // so the cleanup below can never mass-delete on a changed container path.
            if let Err(e) = tauri::async_runtime::block_on(
                crate::utils::fotos::normalize_file_paths(app.handle(), &db),
            ) {
                log::error!("normalize_file_paths failed: {}", e);
            }

            // Bestandsdaten (vor dem Sync-Feature) versionieren, damit der erste
            // Sync sie überträgt — **nach** der Pfad-Normalisierung, sonst passen
            // die Hashes der `file`-Zeilen nicht zu den Sendefeldern. Best effort:
            // ein Fehler darf den App-Start nicht verhindern.
            match tauri::async_runtime::block_on(
                crate::sync::backfill::backfill_unversioned_rows(&db),
            ) {
                Ok(0) => {}
                Ok(n) => log::info!("sync backfill: {n} row(s) versioned"),
                Err(e) => log::error!("sync backfill failed: {}", e),
            }

            // Recover disk space from files no longer referenced by DB (best effort).
            if let Err(e) = tauri::async_runtime::block_on(
                crate::utils::fotos::cleanup_orphaned_files(app.handle(), &db),
            ) {
                log::error!("cleanup_orphaned_files failed: {}", e);
            }

            // Sync-Server + mDNS + Auto-Sync-Schleife starten (fest an den Port
            // gebunden). Ein Fehler hier darf den App-Start nicht verhindern.
            match tauri::async_runtime::block_on(
                commands::sync_commands::start_runtime(app.handle()),
            ) {
                Ok(runtime) => {
                    app.manage(runtime);
                }
                Err(e) => log::error!("sync start failed: {}", e),
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::fabric_commands::get_fabrics,
            commands::fabric_commands::get_hidden_fabrics,
            commands::fabric_commands::save_fabric,
            commands::fabric_commands::delete_fabric,
            commands::fabric_commands::restore_fabric,
            commands::fabric_commands::purge_hidden_unused_fabrics,
            commands::kind_of_fabric_commands::get_kind_of_fabrics,
            commands::kind_of_fabric_commands::save_kind_of_fabric,
            commands::kind_of_fabric_commands::delete_kind_of_fabric,
            commands::project_commands::get_projects,
            commands::project_commands::save_project,
            commands::project_commands::delete_project,
            commands::project_commands::delete_project_photo,
            commands::fabric_x_project_commands::save_fabric_x_project,
            commands::fabric_x_project_commands::get_fabric_x_projects,
            commands::file_commands::cleanup_orphaned_files,
            commands::file_commands::store_captured_photo,
            commands::file_commands::process_photo,
            commands::debug_commands::export_debug_logs,
            #[cfg(desktop)]
            commands::debug_commands::save_debug_logs,
            #[cfg(desktop)]
            commands::media_commands::save_media_copy,
            commands::backup_commands::export_backup,
            #[cfg(desktop)]
            commands::restore_commands::pick_restore_backup,
            commands::restore_commands::import_backup,
            commands::restore_commands::confirm_restore,
            commands::restore_commands::cancel_restore,
            commands::pattern_commands::get_patterns,
            commands::pattern_commands::save_pattern,
            commands::pattern_commands::delete_pattern,
            commands::pattern_commands::import_pattern_pdf,
            commands::pattern_commands::attach_pdfs_to_pattern,
            commands::person_commands::get_persons,
            commands::person_commands::save_person,
            commands::person_commands::delete_person,
            commands::folder_commands::get_folders,
            commands::folder_commands::save_folder,
            commands::folder_commands::delete_folder,
            commands::folder_commands::move_entry,
            commands::knowledge_commands::get_knowledge,
            commands::knowledge_commands::save_knowledge,
            commands::knowledge_commands::attach_knowledge_files,
            commands::knowledge_commands::delete_knowledge,
            commands::opened_file_commands::take_opened_files,
            commands::opened_file_commands::stage_pattern_pdf,
            commands::sync_commands::take_pending_pairing,
            commands::sync_commands::device_fingerprint,
            commands::sync_commands::sync_serve,
            commands::sync_commands::sync_device,
            commands::sync_commands::sync_status,
            commands::sync_commands::list_paired_devices,
            commands::sync_commands::unpair,
            commands::sync_commands::rename_device,
            commands::sync_commands::pair_begin,
            commands::sync_commands::pair_accept,
            commands::sync_commands::confirm_pairing,
            commands::sync_commands::cancel_pairing,
            commands::sync_commands::pair_qr_png,
            commands::sync_commands::decode_qr,
            commands::sync_commands::discover_peers,
            commands::update_commands::check_update_hint,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, _event| {
            // The OS hands over opened files as `RunEvent::Opened` (macOS/iOS/Android).
            // Staging runs off the run-loop thread; the frontend is woken by the
            // emitted event and drains the buffer itself.
            // An `ironthread://pair?...` deep link is a pairing code, not a file: it is
            // buffered (cold start) and announced, never staged as a PDF.
            #[cfg(any(
                target_os = "macos",
                target_os = "ios",
                target_os = "android"
            ))]
            if let tauri::RunEvent::Opened { urls } = &_event {
                let mut files = Vec::with_capacity(urls.len());
                for url in urls {
                    match crate::sync::pairing::code_from_url(url) {
                        None => files.push(url.clone()),
                        Some(code) => {
                            if let Some(state) =
                                _app.try_state::<PendingPairing>()
                            {
                                *state.0.lock().unwrap() = Some(code.clone());
                            }
                            if let Err(e) = _app.emit("pairing-deeplink", code)
                            {
                                log::warn!("pairing: emit failed: {}", e);
                            }
                        }
                    }
                }
                if !files.is_empty() {
                    commands::opened_file_commands::stage_opened_urls(
                        _app, files,
                    );
                }
            }
            // Zurück im Vordergrund (App-Resume / Fenster fokussiert): sofort
            // alle gekoppelten Geräte abgleichen.
            match &_event {
                tauri::RunEvent::Resumed
                | tauri::RunEvent::WindowEvent {
                    event: tauri::WindowEvent::Focused(true),
                    ..
                } => {
                    if let Some(runtime) = _app.try_state::<std::sync::Arc<
                        crate::sync::autosync::SyncRuntime,
                    >>() {
                        runtime.trigger_all();
                    }
                }
                _ => {}
            }
            // mDNS sauber abmelden.
            if let tauri::RunEvent::Exit = _event {
                let state =
                    _app.state::<commands::sync_commands::DiscoveryState>();
                let taken = state.0.lock().unwrap().take();
                if let Some(discovery) = taken {
                    discovery.stop();
                }
                // Multicast-Lock (Android) freigeben; No-op sonst.
                let _ = _app.multicast_lock().release();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::entities::*;
    use ts_rs::{Config, TS};

    #[test]
    fn export_types() {
        let config = Config::from_env();
        let _ = fabric::Model::export_all(&config);
        let _ = project::Model::export_all(&config);
        let _ = fabric_x_project::Model::export_all(&config);
        let _ = pattern::Model::export_all(&config);
        let _ = pattern_x_project::Model::export_all(&config);
        let _ = kind_of_fabric::Model::export_all(&config);
        let _ = person::Model::export_all(&config);
        let _ = folder::Model::export_all(&config);
        let _ = file::Model::export_all(&config);
    }
}
