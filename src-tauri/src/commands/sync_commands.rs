//! Tauri-Commands für Sync + Kopplung (#31).
//!
//! - `device_fingerprint`: eigene Geräte-ID (Fingerprint des Zertifikats).
//! - `sync_serve` / `sync_with`: HTTPS-Server starten bzw. Sitzung gegen einen Peer.
//! - `pair_begin` (QR anzeigen) / `pair_accept` (QR scannen): Kopplung.
//! - `list_paired_devices` / `unpair`: die Allowlist verwalten.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager, State};

use sea_orm::{
    ColumnTrait, ConnectionTrait, DbBackend, EntityTrait, QueryFilter,
    Statement, Value,
};

use crate::entities::{device, prelude::Device};
use crate::error::MyError;
use crate::sync::http::{self, ServerState};
use crate::sync::{identity, pairing, session, tls};
use crate::DbState;

/// Adresse + eigener Fingerprint des laufenden Sync-Servers.
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncServerInfo {
    pub addr: String,
    pub fingerprint: String,
}

/// Ein gekoppeltes Gerät.
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairedDevice {
    pub device_id: String,
    pub name: Option<String>,
    pub fingerprint: Option<String>,
    /// Nur direkt nach der Kopplung gesetzt (zum Abgleichen).
    pub sas: Option<String>,
}

/// QR-Inhalt + Anzeige-Infos für die Kopplung.
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingTicket {
    pub payload: String,
    pub fingerprint: String,
    pub addr: String,
}

/// Verwalteter Zustand: der zuletzt gestartete Sync-Server.
#[derive(Default)]
pub struct SyncServer(pub Mutex<Option<SyncServerInfo>>);

/// Verwalteter Zustand: das Einmal-Token der aktuellen Kopplung.
#[derive(Default)]
pub struct PairingState(pub Arc<Mutex<Option<String>>>);

fn data_dir(app: &AppHandle) -> Result<PathBuf, MyError> {
    app.path()
        .app_data_dir()
        .map_err(|e| MyError::Validation(format!("no app data dir: {e}")))
}

/// Startet den HTTPS-Server (einmalig) und liefert Adresse + Fingerprint.
async fn ensure_server(
    app: &AppHandle,
    db_state: &DbState,
    server: &SyncServer,
    pairing_state: &PairingState,
) -> Result<SyncServerInfo, MyError> {
    if let Some(info) = server.0.lock().unwrap().clone() {
        return Ok(info);
    }
    let dir = data_dir(app)?;
    let id = identity::load_or_create(&dir)?;
    let tls_config = tls::server_config(&id)?;
    let listener = tokio::net::TcpListener::bind("0.0.0.0:0").await?;
    let addr = listener.local_addr()?;
    let state = Arc::new(ServerState {
        db: db_state.db.clone(),
        dir,
        fingerprint: id.fingerprint.clone(),
        pairing_token: pairing_state.0.clone(),
    });
    tauri::async_runtime::spawn(async move {
        if let Err(e) = http::serve_tls(listener, tls_config, state).await {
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

/// Der eigene Fingerprint (Geräte-ID).
#[tauri::command]
pub async fn device_fingerprint(app: AppHandle) -> Result<String, MyError> {
    Ok(identity::load_or_create(&data_dir(&app)?)?.fingerprint)
}

/// Startet den Sync-Server (HTTPS über TLS), liefert Adresse + Fingerprint.
#[tauri::command]
pub async fn sync_serve(
    app: AppHandle,
    db_state: State<'_, DbState>,
    server: State<'_, SyncServer>,
    pairing_state: State<'_, PairingState>,
) -> Result<SyncServerInfo, MyError> {
    ensure_server(&app, &db_state, &server, &pairing_state).await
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

/// Alle gekoppelten Geräte (ohne das eigene), je mit SAS zum Abgleich.
#[tauri::command]
pub async fn list_paired_devices(
    app: AppHandle,
    db_state: State<'_, DbState>,
) -> Result<Vec<PairedDevice>, MyError> {
    let our_fingerprint =
        identity::load_or_create(&data_dir(&app)?)?.fingerprint;
    let rows = Device::find()
        .filter(device::Column::IsLocal.eq(false))
        .all(&db_state.db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|d| PairedDevice {
            sas: d
                .public_key
                .as_deref()
                .map(|fp| pairing::sas(&our_fingerprint, fp)),
            device_id: d.device_id,
            name: d.name,
            fingerprint: d.public_key,
        })
        .collect())
}

/// Entfernt ein gekoppeltes Gerät.
#[tauri::command]
pub async fn unpair(
    db_state: State<'_, DbState>,
    device_id: String,
) -> Result<(), MyError> {
    Device::delete_by_id(device_id).exec(&db_state.db).await?;
    Ok(())
}

/// Startet die Kopplung: Server läuft, Einmal-Token wird gesetzt, QR-Inhalt kommt zurück.
#[tauri::command]
pub async fn pair_begin(
    app: AppHandle,
    db_state: State<'_, DbState>,
    server: State<'_, SyncServer>,
    pairing_state: State<'_, PairingState>,
) -> Result<PairingTicket, MyError> {
    let info = ensure_server(&app, &db_state, &server, &pairing_state).await?;
    let token = pairing::new_token();
    *pairing_state.0.lock().unwrap() = Some(token.clone());

    let port = info.addr.rsplit(':').next().unwrap_or("0").to_string();
    let ip = pairing::lan_ip().unwrap_or_else(|| "127.0.0.1".to_string());
    let addr = format!("{ip}:{port}");
    let our_id = crate::sync::local_device_id(&db_state.db).await?;
    let payload = pairing::build_payload(&pairing::PairPayload {
        device_id: our_id,
        fingerprint: info.fingerprint.clone(),
        token,
        addr: addr.clone(),
    });
    Ok(PairingTicket {
        payload,
        fingerprint: info.fingerprint,
        addr,
    })
}

/// Schließt eine Kopplung ab: verbindet gepinnt, schickt das Token, speichert den Peer.
#[tauri::command]
pub async fn pair_accept(
    app: AppHandle,
    db_state: State<'_, DbState>,
    code: String,
) -> Result<PairedDevice, MyError> {
    let payload = pairing::parse_payload(&code)?;
    let our_dir = data_dir(&app)?;
    let our_fingerprint = identity::load_or_create(&our_dir)?.fingerprint;
    let our_id = crate::sync::local_device_id(&db_state.db).await?;

    let sock: std::net::SocketAddr = payload.addr.parse().map_err(|_| {
        MyError::Validation(format!("bad address {}", payload.addr))
    })?;
    let peer = http::HttpPeer::new(&payload.fingerprint, sock)?;
    let response = peer
        .pair(&payload.token, &our_id, &our_fingerprint, None)
        .await?;
    if let Some(error) = response.error {
        return Err(MyError::Validation(error));
    }
    if response.fingerprint != payload.fingerprint {
        return Err(MyError::Validation(
            "Fingerprint weicht vom QR-Code ab".into(),
        ));
    }

    // Den Anzeigenden in die eigene Allowlist aufnehmen (mit Adresse).
    db_state
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO device \
               (device_id, public_key, address, is_local, local_seq, revoked) \
             VALUES (?, ?, ?, 0, 0, 0) \
             ON CONFLICT(device_id) DO UPDATE SET \
               public_key = excluded.public_key, address = excluded.address",
            [
                Value::from(payload.device_id.as_str()),
                Value::from(payload.fingerprint.as_str()),
                Value::from(payload.addr.as_str()),
            ],
        ))
        .await?;

    Ok(PairedDevice {
        device_id: payload.device_id,
        name: None,
        fingerprint: Some(payload.fingerprint),
        sas: Some(response.sas),
    })
}

/// Erzeugt aus dem QR-Inhalt ein PNG als Data-URL (für die Anzeige).
#[tauri::command]
pub async fn pair_qr_png(payload: String) -> Result<String, MyError> {
    qr_data_url(&payload)
}

fn qr_data_url(payload: &str) -> Result<String, MyError> {
    let code = qrcode::QrCode::new(payload.as_bytes())
        .map_err(|e| MyError::Validation(format!("qr: {e}")))?;
    let image = code
        .render::<image::Luma<u8>>()
        .min_dimensions(256, 256)
        .build();
    let mut png = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut png);
    image::DynamicImage::ImageLuma8(image)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| MyError::Validation(format!("png: {e}")))?;
    use base64::Engine as _;
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png);
    Ok(format!("data:image/png;base64,{encoded}"))
}

/// Dekodiert einen QR-Code aus einem Bild (vom Kamera-Foto) zu seinem Text.
#[tauri::command]
pub async fn decode_qr(path: String) -> Result<Option<String>, MyError> {
    let image = image::open(&path)
        .map_err(|e| MyError::Validation(format!("image: {e}")))?
        .to_luma8();
    let mut prepared = rqrr::PreparedImage::prepare(image);
    for grid in prepared.detect_grids() {
        if let Ok((_meta, content)) = grid.decode() {
            return Ok(Some(content));
        }
    }
    Ok(None)
}
