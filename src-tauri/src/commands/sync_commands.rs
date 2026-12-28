//! Tauri-Commands für den Sync-Transport (#31).
//!
//! - `device_fingerprint`: eigene Geräte-ID (Fingerprint des Zertifikats).
//! - `sync_serve`: startet den HTTPS-Sync-Server und liefert Adresse + Fingerprint.
//! - `sync_with`: führt eine Sitzung gegen einen Peer aus (gepinntes Zertifikat).

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::{AppHandle, Manager, State};

use crate::error::MyError;
use crate::sync::{http, identity, session, tls};
use crate::DbState;

/// Handle des laufenden Sync-Servers (Adresse + eigener Fingerprint).
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncServerInfo {
    pub addr: String,
    pub fingerprint: String,
}

/// Verwalteter Zustand: der zuletzt gestartete Sync-Server.
#[derive(Default)]
pub struct SyncServer(pub Mutex<Option<SyncServerInfo>>);

fn data_dir(app: &AppHandle) -> Result<PathBuf, MyError> {
    app.path()
        .app_data_dir()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))
}

/// Der eigene Fingerprint (Geräte-ID) für die Kopplung.
#[tauri::command]
pub async fn device_fingerprint(app: AppHandle) -> Result<String, MyError> {
    Ok(identity::load_or_create(&data_dir(&app)?)?.fingerprint)
}

/// Startet den Sync-Server (HTTPS über TLS) und liefert Adresse + Fingerprint.
#[tauri::command]
pub async fn sync_serve(
    app: AppHandle,
    db_state: State<'_, DbState>,
    server: State<'_, SyncServer>,
) -> Result<SyncServerInfo, MyError> {
    let dir = data_dir(&app)?;
    let id = identity::load_or_create(&dir)?;
    let tls_config = tls::server_config(&id)?;
    let listener = tokio::net::TcpListener::bind("0.0.0.0:0").await?;
    let addr = listener.local_addr()?;
    let db = db_state.db.clone();
    let serve_dir = dir.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) =
            http::serve_tls(listener, tls_config, db, serve_dir).await
        {
            log::error!("sync serve stopped: {e}");
        }
    });
    let info = SyncServerInfo {
        addr: addr.to_string(),
        fingerprint: id.fingerprint.clone(),
    };
    *server.0.lock().unwrap() = Some(info.clone());
    Ok(info)
}

/// Führt eine Sitzung gegen einen Peer aus (gepinntes Zertifikat).
#[tauri::command]
pub async fn sync_with(
    app: AppHandle,
    db_state: State<'_, DbState>,
    addr: String,
    fingerprint: String,
) -> Result<session::SessionReport, MyError> {
    let dir = data_dir(&app)?;
    let sock: std::net::SocketAddr = addr
        .parse()
        .map_err(|_| MyError::Validation(format!("bad address {addr}")))?;
    let peer = http::HttpPeer::new(&fingerprint, sock)?;
    session::run_session(&peer, &db_state.db, &dir).await
}
