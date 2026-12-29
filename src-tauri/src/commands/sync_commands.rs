//! Tauri-Commands für Sync + Kopplung (#31).
//!
//! - `device_fingerprint`: eigene Geräte-ID (Fingerprint des Zertifikats).
//! - `sync_serve` / `sync_with`: HTTPS-Server starten bzw. Sitzung gegen einen Peer.
//! - `pair_begin` (QR anzeigen) / `pair_accept` (QR scannen): Kopplung.
//! - `list_paired_devices` / `unpair`: die Allowlist verwalten.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager, State};
use tauri_plugin_multicast_lock::MulticastLockExt;

use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, DbBackend, EntityTrait,
    QueryFilter, Statement, Value,
};

use crate::entities::{device, prelude::Device};
use crate::error::MyError;
use crate::sync::autosync::{DeviceSyncStatus, SyncRuntime, SyncStatuses};
use crate::sync::discovery::Discovery;
use crate::sync::http::{self, ServerState};
use crate::sync::{identity, pairing, session, tls};
use crate::DbState;

/// Fester Port des Sync-Servers, damit gespeicherte Peer-Adressen einen
/// Neustart überleben (der QR-/Discovery-Wert nutzt den tatsächlichen Port).
pub const DEFAULT_SYNC_PORT: u16 = 42719;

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
    /// `ios|android|linux|macos|windows` (sofern der Peer sie gemeldet hat).
    pub platform: Option<String>,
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
pub struct SyncServer(pub Mutex<Option<SyncServerInfo>>, Arc<SyncStatuses>);

/// Verwalteter Zustand: das Einmal-Token der aktuellen Kopplung
/// (Token + Ablaufzeit in Millisekunden).
#[derive(Default)]
pub struct PairingState(pub Arc<Mutex<Option<(String, i64)>>>);

/// Verwalteter Zustand: per Deep-Link (`ironthread://pair?...`) empfangene
/// Kopplungs-URL, bis das Frontend sie abholt. Ein Kaltstart liefert den Link
/// vor dem ersten Abruf, deshalb wird er gepuffert.
#[derive(Default)]
pub struct PendingPairing(pub Mutex<Option<String>>);

impl PendingPairing {
    /// Nimmt die gemerkte URL und leert den Speicher.
    fn drain(&self) -> Option<String> {
        self.0.lock().unwrap().take()
    }
}

/// Nimmt die per Deep-Link empfangene Kopplungs-URL (Kaltstart-Pfad).
///
/// Der Frontend-Warmstart kommt über das Event `pairing-deeplink`.
#[tauri::command]
pub fn take_pending_pairing(
    state: State<'_, PendingPairing>,
) -> Option<String> {
    state.drain()
}

/// Verwalteter Zustand: die laufende mDNS-Discovery (Ankündigen + Browsen).
#[derive(Default)]
pub struct DiscoveryState(pub Mutex<Option<Discovery>>);

/// Ein per mDNS gefundenes Gerät.
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredDeviceDto {
    pub device_id: String,
    pub fingerprint: Option<String>,
    pub addr: String,
    /// Name des gekoppelten Geräts, falls bekannt.
    pub name: Option<String>,
    /// `true`, wenn das Gerät bereits gekoppelt ist.
    pub paired: bool,
}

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
    discovery: &DiscoveryState,
) -> Result<SyncServerInfo, MyError> {
    if let Some(info) = server.0.lock().unwrap().clone() {
        return Ok(info);
    }
    let dir = data_dir(app)?;
    let id = identity::load_or_create(&dir)?;
    let tls_config = tls::server_config(&id)?;
    let listener = match tokio::net::TcpListener::bind((
        "0.0.0.0",
        DEFAULT_SYNC_PORT,
    ))
    .await
    {
        Ok(listener) => listener,
        Err(e) => {
            log::warn!(
                "sync port {DEFAULT_SYNC_PORT} belegt ({e}), nutze einen freien Port"
            );
            tokio::net::TcpListener::bind("0.0.0.0:0").await?
        }
    };
    let addr = listener.local_addr()?;
    // Eigene erreichbare Adresse in die lokale Gerätezeile — so teilt sie jeder
    // Digest mit, und die Gegenseite kann später zurück synchronisieren.
    if let Some(ip) = pairing::lan_ip() {
        let own = format!("{ip}:{}", addr.port());
        let result = db_state
            .db
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "UPDATE device SET address = ? WHERE is_local = 1",
                [Value::from(own)],
            ))
            .await;
        if let Err(e) = result {
            log::warn!("local address not stored: {e}");
        }
    }
    let state = Arc::new(ServerState {
        db: db_state.db.clone(),
        dir,
        fingerprint: id.fingerprint.clone(),
        pairing_token: pairing_state.0.clone(),
        app: Some(app.clone()),
        status: server.1.clone(),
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

    // mDNS: eigenen Dienst ankündigen und Peers suchen (einmalig).
    if discovery.0.lock().unwrap().is_none() {
        let device_id = crate::sync::local_device_id(&db_state.db).await?;
        match Discovery::start(&device_id, &id.fingerprint, addr.port()) {
            Ok(d) => {
                *discovery.0.lock().unwrap() = Some(d);
                // Multicast-Lock (Android) halten, solange die Discovery läuft.
                // Ohne ihn filtert Android eingehende mDNS-Pakete; sonst No-op.
                let _ = app.multicast_lock().acquire();
            }
            Err(e) => log::warn!("discovery start failed: {e}"),
        }
    }

    *server.0.lock().unwrap() = Some(info.clone());
    Ok(info)
}

/// Startet Server + Discovery (einmalig) und die Auto-Sync-Schleife.
///
/// Wird aus `setup` aufgerufen, sobald die States verwaltet sind.
pub async fn start_runtime(
    app: &AppHandle,
) -> Result<Arc<SyncRuntime>, MyError> {
    let db_state = app.state::<DbState>();
    let server = app.state::<SyncServer>();
    let pairing_state = app.state::<PairingState>();
    let discovery = app.state::<DiscoveryState>();
    ensure_server(app, &db_state, &server, &pairing_state, &discovery).await?;
    let dir = data_dir(app)?;
    let identity = identity::load_or_create(&dir)?;
    Ok(SyncRuntime::spawn(
        app.clone(),
        db_state.db.clone(),
        dir,
        identity,
        server.1.clone(),
    ))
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
    discovery: State<'_, DiscoveryState>,
) -> Result<SyncServerInfo, MyError> {
    ensure_server(&app, &db_state, &server, &pairing_state, &discovery).await
}

/// Führt eine Sitzung gegen einen Peer aus (gepinntes Zertifikat).
#[tauri::command]
pub async fn sync_with(
    app: AppHandle,
    db_state: State<'_, DbState>,
    addr: String,
    fingerprint: String,
) -> Result<session::SessionReport, MyError> {
    let paired = Device::find()
        .filter(device::Column::PublicKey.eq(&fingerprint))
        .filter(device::Column::IsLocal.eq(false))
        .filter(device::Column::Revoked.eq(false))
        .one(&db_state.db)
        .await?;
    if let (Some(device), Some(runtime)) =
        (paired, app.try_state::<Arc<SyncRuntime>>())
    {
        return runtime
            .sync_now(&device.device_id, Some(&addr), Some(&fingerprint))
            .await;
    }
    let dir = data_dir(&app)?;
    let sock: std::net::SocketAddr = addr
        .parse()
        .map_err(|_| MyError::Validation(format!("bad address {addr}")))?;
    let peer = http::HttpPeer::new(
        &identity::load_or_create(&dir)?,
        &fingerprint,
        sock,
    )?;
    let report =
        session::run_session(&peer, &db_state.db, &dir, &fingerprint).await?;
    if report.data_changed() {
        app.state::<SyncServer>().1.data_changed(Some(&app));
    }
    Ok(report)
}

/// Synchronisiert mit einem gekoppelten Gerät über dessen gespeicherte Adresse.
///
/// Die Adresse stammt aus der Kopplung (Scan) oder wird per mDNS aufgefrischt.
/// Fehlt sie (nur „QR anzeigen" gekoppelt, noch nicht im Netz gesehen), schlägt
/// der Aufruf mit einem Hinweis fehl.
#[tauri::command]
pub async fn sync_device(
    db_state: State<'_, DbState>,
    runtime: State<'_, Arc<SyncRuntime>>,
    device_id: String,
) -> Result<session::SessionReport, MyError> {
    let device = Device::find_by_id(device_id.clone())
        .one(&db_state.db)
        .await?
        .ok_or_else(|| MyError::Validation("unbekanntes Gerät".into()))?;
    // Läuft über die Runtime: gleicher `session_lock` und Status/Event wie der
    // automatische Sync (fehlende Adresse meldet dabei `offline`).
    runtime
        .sync_now(
            &device.device_id,
            device.address.as_deref(),
            device.public_key.as_deref(),
        )
        .await
}

/// Letzter Sync-Zustand je Gerät (der Auto-Sync veröffentlicht Änderungen
/// zusätzlich als Event `sync-status`).
#[tauri::command]
pub fn sync_status(
    runtime: State<'_, Arc<SyncRuntime>>,
) -> Vec<DeviceSyncStatus> {
    runtime.statuses()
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
        .map(|d| paired_device(d, &our_fingerprint))
        .collect())
}

/// Gerätezeile → DTO (SAS aus dem eigenen + dem gepinnten Fingerprint).
fn paired_device(d: device::Model, our_fingerprint: &str) -> PairedDevice {
    PairedDevice {
        sas: d
            .public_key
            .as_deref()
            .map(|fp| pairing::sas(our_fingerprint, fp)),
        device_id: d.device_id,
        name: d.name,
        platform: d.platform,
        fingerprint: d.public_key,
    }
}

/// Entfernt ein gekoppeltes Gerät.
#[tauri::command]
pub async fn unpair(
    db_state: State<'_, DbState>,
    device_id: String,
) -> Result<(), MyError> {
    forget_device(&db_state.db, &device_id).await
}

/// Löscht die Gerätezeile — nie die eigene (`is_local = 1`).
async fn forget_device(
    db: &DatabaseConnection,
    device_id: &str,
) -> Result<(), MyError> {
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "DELETE FROM device WHERE device_id = ? AND is_local = 0",
        [Value::from(device_id)],
    ))
    .await?;
    Ok(())
}

/// Benennt ein gekoppeltes Gerät um (nur Anzeigename). iOS/Android geben den
/// vom Nutzer gesetzten Gerätenamen nicht an Apps heraus, daher manuell.
#[tauri::command]
pub async fn rename_device(
    db_state: State<'_, DbState>,
    device_id: String,
    name: String,
) -> Result<(), MyError> {
    let trimmed = name.trim();
    let value = if trimmed.is_empty() {
        Value::String(None)
    } else {
        Value::from(trimmed)
    };
    db_state
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "UPDATE device SET name = ? WHERE device_id = ? AND is_local = 0",
            [value, Value::from(device_id.as_str())],
        ))
        .await?;
    Ok(())
}

/// Findet Geräte im LAN per mDNS und frischt die Adresse bekannter Geräte auf.
#[tauri::command]
pub async fn discover_peers(
    app: AppHandle,
    db_state: State<'_, DbState>,
    server: State<'_, SyncServer>,
    pairing_state: State<'_, PairingState>,
    discovery: State<'_, DiscoveryState>,
) -> Result<Vec<DiscoveredDeviceDto>, MyError> {
    ensure_server(&app, &db_state, &server, &pairing_state, &discovery).await?;

    // Momentaufnahme unter dem Lock, danach ohne Lock weiterarbeiten.
    let found = {
        let guard = discovery.0.lock().unwrap();
        guard.as_ref().map(Discovery::peers).unwrap_or_default()
    };

    let matches =
        crate::sync::discovery::match_peers(&db_state.db, found).await?;
    Ok(matches
        .into_iter()
        .map(|m| DiscoveredDeviceDto {
            device_id: m.peer.device_id,
            fingerprint: m.peer.fingerprint,
            addr: m.peer.addr,
            name: m.name,
            paired: m.paired,
        })
        .collect())
}

/// Startet die Kopplung: Server läuft, Einmal-Token wird gesetzt, QR-Inhalt kommt zurück.
#[tauri::command]
pub async fn pair_begin(
    app: AppHandle,
    db_state: State<'_, DbState>,
    server: State<'_, SyncServer>,
    pairing_state: State<'_, PairingState>,
    discovery: State<'_, DiscoveryState>,
) -> Result<PairingTicket, MyError> {
    let info =
        ensure_server(&app, &db_state, &server, &pairing_state, &discovery)
            .await?;
    let token = pairing::new_token();
    *pairing_state.0.lock().unwrap() =
        Some((token.clone(), crate::sync::now_ms() + pairing::TOKEN_TTL_MS));

    let port = info.addr.rsplit(':').next().unwrap_or("0").to_string();
    let ip = pairing::lan_ip().unwrap_or_else(|| "127.0.0.1".to_string());
    let addr = format!("{ip}:{port}");
    let our_id = crate::sync::local_device_id(&db_state.db).await?;
    let (name, platform) =
        crate::sync::local_device_labels(&db_state.db).await?;
    let payload = pairing::build_payload(&pairing::PairPayload {
        device_id: our_id,
        fingerprint: info.fingerprint.clone(),
        token,
        addr: addr.clone(),
        name,
        platform,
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
    runtime: State<'_, Arc<SyncRuntime>>,
    code: String,
) -> Result<PairedDevice, MyError> {
    let payload = pairing::parse_payload(&code)?;
    let our_dir = data_dir(&app)?;
    let our_identity = identity::load_or_create(&our_dir)?;
    let our_fingerprint = our_identity.fingerprint.clone();
    let our_id = crate::sync::local_device_id(&db_state.db).await?;
    let (our_name, our_platform) =
        crate::sync::local_device_labels(&db_state.db).await?;

    let sock: std::net::SocketAddr = payload.addr.parse().map_err(|_| {
        MyError::Validation(format!("bad address {}", payload.addr))
    })?;
    let peer = http::HttpPeer::new(&our_identity, &payload.fingerprint, sock)?;
    let response = peer
        .pair(
            &payload.token,
            &our_id,
            &our_fingerprint,
            our_name.as_deref(),
            our_platform.as_deref(),
        )
        .await?;
    if let Some(error) = response.error {
        return Err(MyError::Validation(error));
    }
    if response.fingerprint != payload.fingerprint {
        return Err(MyError::Validation(
            "Fingerprint weicht vom QR-Code ab".into(),
        ));
    }
    if response.device_id != payload.device_id {
        return Err(MyError::Validation(
            "Geräte-ID weicht vom QR-Code ab".into(),
        ));
    }

    // Den Anzeigenden in die eigene Allowlist aufnehmen (mit Adresse + Labels).
    // Ein alter Code ohne Labels fällt auf die Antwort des Anzeigenden zurück.
    let name = payload.name.as_deref().or(response.name.as_deref());
    let platform = payload.platform.as_deref().or(response.platform.as_deref());
    remember_paired_device(
        &db_state.db,
        &payload.device_id,
        &payload.fingerprint,
        &payload.addr,
        name,
        platform,
    )
    .await?;

    // Frisch gekoppelt: gleich eine Sitzung anstoßen (Status kommt als Event).
    runtime.trigger_all();

    Ok(PairedDevice {
        device_id: payload.device_id,
        name: name.map(str::to_string),
        platform: platform.map(str::to_string),
        fingerprint: Some(payload.fingerprint),
        sas: Some(response.sas),
    })
}

/// Nimmt ein gekoppeltes Gerät in die Allowlist auf.
///
/// Ein bestehender Pin wird nie überschrieben: nur Adresse/Name/Plattform einer
/// bereits bekannten, identischen Kopplung werden aufgefrischt. Ein abweichendes
/// Zertifikat, dasselbe Zertifikat unter anderer Geräte-ID oder ein
/// entkoppeltes Gerät werden abgelehnt (wie serverseitig beim Koppeln).
async fn remember_paired_device(
    db: &DatabaseConnection,
    device_id: &str,
    fingerprint: &str,
    address: &str,
    name: Option<&str>,
    platform: Option<&str>,
) -> Result<(), MyError> {
    if let Some(message) =
        http::pairing_conflict(db, device_id, fingerprint).await?
    {
        return Err(MyError::Validation(message.to_string()));
    }
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "INSERT INTO device \
           (device_id, public_key, address, name, platform, is_local, local_seq, revoked) \
         VALUES (?, ?, ?, ?, ?, 0, 0, 0) \
         ON CONFLICT(device_id) DO UPDATE SET \
           address = excluded.address, \
           name = COALESCE(name, excluded.name), \
           platform = COALESCE(excluded.platform, platform)",
        [
            Value::from(device_id),
            Value::from(fingerprint),
            Value::from(address),
            name.map_or(Value::String(None), Value::from),
            platform.map_or(Value::String(None), Value::from),
        ],
    ))
    .await?;
    Ok(())
}

/// Erzeugt aus dem QR-Inhalt ein PNG als Data-URL (für die Anzeige).
#[tauri::command]
pub async fn pair_qr_png(payload: String) -> Result<String, MyError> {
    crate::sync::qr::png_data_url(&payload)
}

/// Dekodiert einen QR-Code aus einem Bild (vom Kamera-Foto) zu seinem Text.
#[tauri::command]
pub async fn decode_qr(path: String) -> Result<Option<String>, MyError> {
    crate::sync::qr::decode_file(std::path::Path::new(&path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use migration::MigratorTrait;
    use sea_orm::{ConnectOptions, Database};

    const PAIRING_CODE: &str = "ironthread://pair?v=1&did=did-1&fp=abc123&tok=tok-1&addr=192.168.1.5:40000";

    #[test]
    fn pending_pairing_drains() {
        let state = PendingPairing::default();
        *state.0.lock().unwrap() = Some(PAIRING_CODE.to_string());
        assert_eq!(state.drain().as_deref(), Some(PAIRING_CODE));
        assert!(state.drain().is_none());
    }

    async fn test_db() -> DatabaseConnection {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        migration::Migrator::up(&db, None).await.unwrap();
        crate::database::ensure_local_device(&db).await.unwrap();
        db
    }

    async fn pin(
        db: &DatabaseConnection,
        device_id: &str,
    ) -> (Option<String>, Option<String>) {
        let rows = db
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT public_key, address FROM device WHERE device_id = ?",
                [Value::from(device_id)],
            ))
            .await
            .unwrap();
        let row = rows.first().expect("device row");
        (
            row.try_get_by_index(0).unwrap(),
            row.try_get_by_index(1).unwrap(),
        )
    }

    /// Wiederholtes Koppeln derselben Identität ist erlaubt (Adresse frisch),
    /// ein anderes Zertifikat für dieselbe Geräte-ID nicht.
    #[tokio::test]
    async fn repeated_pair_accept_keeps_the_pin() {
        let db = test_db().await;
        remember_paired_device(
            &db,
            "did-1",
            "fp-1",
            "192.168.1.5:42719",
            Some("Handy"),
            Some("android"),
        )
        .await
        .unwrap();
        remember_paired_device(
            &db,
            "did-1",
            "fp-1",
            "192.168.1.7:42719",
            None,
            None,
        )
        .await
        .unwrap();
        assert_eq!(
            pin(&db, "did-1").await,
            (
                Some("fp-1".to_string()),
                Some("192.168.1.7:42719".to_string())
            ),
            "Adresse aufgefrischt, Pin unverändert"
        );

        let error = remember_paired_device(
            &db,
            "did-1",
            "fp-2",
            "192.168.1.8:42719",
            None,
            None,
        )
        .await
        .unwrap_err();
        assert!(error.to_string().contains("Zertifikat"), "{error}");
        assert!(
            remember_paired_device(
                &db,
                "did-2",
                "fp-1",
                "192.168.1.9:42719",
                None,
                None
            )
            .await
            .is_err(),
            "Zertifikat gehört bereits zu einem anderen Gerät"
        );
        assert_eq!(
            pin(&db, "did-1").await,
            (
                Some("fp-1".to_string()),
                Some("192.168.1.7:42719".to_string())
            ),
            "abgelehnte Kopplung ändert nichts"
        );
    }

    /// Die Geräteliste liefert den gemeldeten Namen + die Plattform.
    #[tokio::test]
    async fn paired_device_exposes_name_and_platform() {
        let db = test_db().await;
        remember_paired_device(
            &db,
            "did-1",
            "fp-1",
            "192.168.1.5:42719",
            Some("Handy"),
            Some("android"),
        )
        .await
        .unwrap();
        let model =
            Device::find_by_id("did-1").one(&db).await.unwrap().unwrap();
        let dto = paired_device(model, "eigener-fp");
        assert_eq!(dto.name.as_deref(), Some("Handy"));
        assert_eq!(dto.platform.as_deref(), Some("android"));
        assert!(dto.sas.is_some());
    }

    /// `unpair` entfernt nur gekoppelte Zeilen, nie das eigene Gerät.
    #[tokio::test]
    async fn forget_device_never_deletes_the_local_row() {
        let db = test_db().await;
        remember_paired_device(
            &db,
            "did-1",
            "fp-1",
            "192.168.1.5:42719",
            None,
            None,
        )
        .await
        .unwrap();
        let local = crate::sync::local_device_id(&db).await.unwrap();

        forget_device(&db, "did-1").await.unwrap();
        assert!(
            Device::find_by_id("did-1")
                .one(&db)
                .await
                .unwrap()
                .is_none(),
            "gekoppeltes Gerät entfernt"
        );

        forget_device(&db, &local).await.unwrap();
        assert!(
            Device::find_by_id(local).one(&db).await.unwrap().is_some(),
            "eigene Zeile bleibt"
        );
    }
}
