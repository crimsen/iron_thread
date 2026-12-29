//! Transport: HTTPS über TLS (Option B).
//!
//! Server: `axum`-Routen über `tokio-rustls`/`hyper-util` (`/sync/digest`,
//! `/sync/changes`, `/pair`, `/media/{*path}`). Client: `reqwest` mit dem
//! gepinnten TLS-Config. Setzt die transportneutrale Sitzung aus {@link session}
//! um; `pair_handler` nimmt eine Gegenstelle in die Allowlist auf.

use std::io::Read;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::body::Bytes;
use axum::extract::{
    DefaultBodyLimit, Extension, Path as UrlPath, Request, State,
};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use hyper::service::{service_fn, Service as _};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as AutoBuilder;
use hyper_util::service::TowerToHyperService;
use sea_orm::{
    ConnectionTrait, DatabaseConnection, DbBackend, Statement, Value,
};
use tauri::Emitter;
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

use crate::error::MyError;
use crate::sync::autosync::{DeviceSyncStatus, SyncStatuses};
use crate::sync::identity::DeviceIdentity;
use crate::sync::media::{is_referenced_media, safe_media_path, store_media};
use crate::sync::session::{
    changes_reply, digest_reply, ChangesRequest, ChangesResponse,
    DigestRequest, DigestResponse, Peer,
};
use crate::sync::{local_device_id, now_ms, pairing, sha256_hex, tls};

const SHA_HEADER: &str = "x-media-sha256";
const CONTENT_TYPE: &str = "content-type";
const JSON: &str = "application/json";
/// Obergrenze für ein übertragenes Medium (Originalfoto in voller Qualität).
const MAX_MEDIA_BYTES: usize = 50 * 1024 * 1024;

/// Gemeinsamer Server-Zustand (Sync + Kopplung).
pub struct ServerState {
    pub db: DatabaseConnection,
    pub dir: PathBuf,
    /// Eigener Fingerprint (für die SAS beim Koppeln).
    pub fingerprint: String,
    /// Einmal-Token des aktuell laufenden Kopplungs-Vorgangs: (Token, Ablauf in ms).
    pub pairing_token: Arc<Mutex<Option<(String, i64)>>>,
    /// Tauri-Handle für Events (`data-changed` bei übernommenen Änderungen).
    /// `None` in Tests.
    pub app: Option<tauri::AppHandle>,
    pub(crate) status: Arc<SyncStatuses>,
}

/// SHA-256-Fingerprint des Client-Zertifikats dieser Verbindung. Einzige
/// Identität der Gegenseite — nie IP, SNI, Header oder Body.
#[derive(Clone, Debug)]
pub struct TlsPeerFingerprint(pub String);

/// Der (per Allowlist geprüfte) Fingerprint der Gegenseite dieses Requests und
/// die `device_id` der zugehörigen Gerätezeile. Nur diese Bindung zählt — nie
/// eine `deviceId` aus dem Body.
#[derive(Clone, Debug)]
pub struct AuthorizedPeer {
    pub fingerprint: String,
    pub device_id: String,
}

/// Serviert die Sync-API über TLS, bis der Prozess endet.
pub async fn serve_tls(
    listener: TcpListener,
    tls: Arc<rustls::ServerConfig>,
    state: Arc<ServerState>,
) -> Result<(), MyError> {
    let app = router(state);

    let acceptor = TlsAcceptor::from(tls);
    loop {
        let (stream, _peer) = listener.accept().await?;
        let acceptor = acceptor.clone();
        let app = app.clone();
        tokio::spawn(async move {
            let tls_stream = match acceptor.accept(stream).await {
                Ok(s) => s,
                Err(e) => {
                    log::warn!("tls accept failed: {e}");
                    return;
                }
            };
            // Client-Zertifikat ist Pflicht (mTLS): ohne Leaf gibt es keine
            // Identität, also keine Verbindung.
            let Some(leaf) = tls_stream
                .get_ref()
                .1
                .peer_certificates()
                .and_then(|c| c.first())
                .cloned()
            else {
                return;
            };
            let peer = TlsPeerFingerprint(sha256_hex(leaf.as_ref()));
            let tower = TowerToHyperService::new(app);
            let service = service_fn(
                move |mut req: axum::http::Request<hyper::body::Incoming>| {
                    req.extensions_mut().insert(peer.clone());
                    let tower = tower.clone();
                    async move { tower.call(req).await }
                },
            );
            let _ = AutoBuilder::new(TokioExecutor::new())
                .serve_connection_with_upgrades(
                    TokioIo::new(tls_stream),
                    service,
                )
                .await;
        });
    }
}

/// `/pair` autorisiert über das Einmal-Token, alles andere nur für gekoppelte
/// Geräte.
fn router(state: Arc<ServerState>) -> Router {
    let media = Router::new()
        .route("/media/{*path}", get(get_media).put(put_media))
        .layer(DefaultBodyLimit::max(MAX_MEDIA_BYTES));

    let protected = Router::new()
        .route("/sync/digest", post(digest_handler))
        .route("/sync/changes", post(changes_handler))
        .merge(media)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            require_paired,
        ))
        .with_state(state.clone());

    Router::new()
        .route("/pair", post(pair_handler))
        .layer(middleware::from_fn(require_tls_peer))
        .with_state(state)
        .merge(protected)
}

/// Kopplung braucht keine Allowlist, aber zwingend ein Client-Zertifikat.
async fn require_tls_peer(
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    if req.extensions().get::<TlsPeerFingerprint>().is_none() {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(next.run(req).await)
}

/// Nur Geräte aus der Allowlist (gekoppelt, nicht entkoppelt) dürfen
/// synchronisieren. Fehlt die Identität oder schlägt die DB fehl: 403.
async fn require_paired(
    State(state): State<Arc<ServerState>>,
    mut req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let Some(TlsPeerFingerprint(peer)) =
        req.extensions().get::<TlsPeerFingerprint>().cloned()
    else {
        return Err(StatusCode::FORBIDDEN);
    };
    // Die Gerätezeile zum TLS-Fingerprint liefert die verbindliche `device_id`.
    let device_id = state
        .db
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "SELECT device_id FROM device WHERE public_key = ? \
             AND is_local = 0 AND revoked = 0 AND confirmed = 1 LIMIT 1",
            [Value::from(peer.as_str())],
        ))
        .await
        .ok()
        .and_then(|rows| {
            rows.into_iter().next()?.try_get_by_index::<String>(0).ok()
        });
    let Some(device_id) = device_id else {
        return Err(StatusCode::FORBIDDEN);
    };
    req.extensions_mut().insert(AuthorizedPeer {
        fingerprint: peer,
        device_id,
    });
    Ok(next.run(req).await)
}

async fn digest_handler(
    State(state): State<Arc<ServerState>>,
    Extension(peer): Extension<AuthorizedPeer>,
    Json(req): Json<DigestRequest>,
) -> Json<DigestResponse> {
    // Adresse des Absenders merken — in der Zeile, die zum autorisierten
    // TLS-Fingerprint gehört (kein Adress-Spoofing für fremde Geräte).
    if let Some(addr) = req.addr.as_deref() {
        let result = state
            .db
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "UPDATE device SET address = ? \
                 WHERE device_id = ? AND is_local = 0",
                [Value::from(addr), Value::from(peer.device_id.as_str())],
            ))
            .await;
        if let Err(e) = result {
            log::warn!("digest: peer address not stored: {e}");
        }
    }
    Json(digest_reply(&state.db, req, &peer.device_id).await)
}

async fn changes_handler(
    State(state): State<Arc<ServerState>>,
    Extension(peer): Extension<AuthorizedPeer>,
    Json(req): Json<ChangesRequest>,
) -> Json<ChangesResponse> {
    let peer_id = peer.device_id;
    let resp = changes_reply(&state.db, &state.dir, req).await;
    if resp.error.is_none() {
        publish_incoming_status(
            &state,
            &peer_id,
            resp.applied,
            resp.applied > 0,
        )
        .await;
    }
    Json(resp)
}

async fn publish_incoming_status(
    state: &ServerState,
    device_id: &str,
    applied: usize,
    refresh: bool,
) {
    let pending =
        crate::sync::media::pending_media_count(&state.db, &state.dir).await;
    state.status.publish(
        state.app.as_ref(),
        DeviceSyncStatus::for_media(device_id, applied, 0, pending),
    );
    if refresh {
        state.status.data_changed(state.app.as_ref());
    }
}

/// Body einer Kopplungs-Anfrage (vom scannenden Gerät).
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairRequest {
    pub token: String,
    pub device_id: String,
    pub fingerprint: String,
    pub name: Option<String>,
    /// Fehlt bei Anfragen älterer Versionen.
    #[serde(default)]
    pub platform: Option<String>,
}

/// Antwort auf eine Kopplungs-Anfrage (Identity des Anzeigenden + SAS).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairResponse {
    pub device_id: String,
    pub fingerprint: String,
    pub sas: String,
    pub error: Option<String>,
    /// Anzeige-Labels des Antwortenden (für Codes ohne `name`/`platform`).
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
}

impl PairResponse {
    fn error(state: &ServerState, message: String) -> Self {
        Self {
            device_id: String::new(),
            fingerprint: state.fingerprint.clone(),
            sas: String::new(),
            error: Some(message),
            name: None,
            platform: None,
        }
    }
}

/// Prüft, ob der Upsert einen bestehenden Pin überschreiben würde.
///
/// `device_id` mit anderem Zertifikat, ein Zertifikat unter anderer `device_id`
/// oder ein entkoppeltes Gerät werden abgelehnt.
pub(crate) async fn pairing_conflict(
    db: &DatabaseConnection,
    device_id: &str,
    fingerprint: &str,
) -> Result<Option<&'static str>, MyError> {
    let rows = db
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "SELECT device_id, public_key, revoked FROM device \
             WHERE device_id = ? OR public_key = ?",
            [Value::from(device_id), Value::from(fingerprint)],
        ))
        .await?;
    for row in rows {
        let id: String = row.try_get_by_index(0)?;
        let key: Option<String> = row.try_get_by_index(1)?;
        let revoked: bool = row.try_get_by_index(2)?;
        if id != device_id {
            return Ok(Some(
                "dieses Zertifikat gehört bereits zu einem anderen Gerät",
            ));
        }
        if revoked {
            return Ok(Some("dieses Gerät wurde entkoppelt"));
        }
        if key.as_deref() != Some(fingerprint) {
            return Ok(Some(
                "dieses Gerät ist bereits mit einem anderen Zertifikat gekoppelt",
            ));
        }
    }
    Ok(None)
}

/// Nimmt eine Gegenstelle als **offene** (unbestätigte) Kopplung auf.
///
/// Schreibt `confirmed = 0` + `pending_since` und überschreibt einen bestehenden
/// Pin nie (Guard auf `public_key`). **Fail closed:** hätte der Guard den
/// Schreibvorgang stillschweigend verworfen (`rows_affected = 0`), wird ein Fehler
/// gemeldet statt eines Erfolgs.
pub(crate) async fn upsert_pending_peer(
    db: &DatabaseConnection,
    device_id: &str,
    fingerprint: &str,
    address: Option<&str>,
    name: Option<&str>,
    platform: Option<&str>,
) -> Result<Option<i64>, MyError> {
    let result = db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO device \
               (device_id, public_key, address, name, platform, is_local, \
                local_seq, revoked, confirmed, pending_since) \
             VALUES (?, ?, ?, ?, ?, 0, 0, 0, 0, ?) \
             ON CONFLICT(device_id) DO UPDATE SET \
               address = COALESCE(excluded.address, device.address), \
               name = COALESCE(device.name, excluded.name), \
               platform = COALESCE(excluded.platform, device.platform), \
               public_key = COALESCE(device.public_key, excluded.public_key), \
               pending_since = CASE WHEN device.confirmed = 1 \
                 THEN NULL ELSE excluded.pending_since END \
             WHERE device.public_key IS NULL \
                OR device.public_key = excluded.public_key",
            [
                Value::from(device_id),
                Value::from(fingerprint),
                address.map_or(Value::String(None), Value::from),
                name.map_or(Value::String(None), Value::from),
                platform.map_or(Value::String(None), Value::from),
                Value::from(now_ms()),
            ],
        ))
        .await?;
    if result.rows_affected() != 1 {
        return Err(MyError::Validation(
            "dieses Gerät ist bereits mit einem anderen Zertifikat gekoppelt"
                .into(),
        ));
    }
    // Die offene Zeile trägt die Kennung dieses Versuchs; eine bereits
    // bestätigte Zeile wurde oben auf `pending_since = NULL` gesetzt.
    pending_since_of(db, device_id).await
}

/// `pending_since` der Zeile — `None`, wenn sie (nicht mehr) offen ist.
async fn pending_since_of(
    db: &DatabaseConnection,
    device_id: &str,
) -> Result<Option<i64>, MyError> {
    let rows = db
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "SELECT pending_since FROM device WHERE device_id = ?",
            [Value::from(device_id)],
        ))
        .await?;
    Ok(rows
        .into_iter()
        .next()
        .and_then(|row| row.try_get_by_index::<Option<i64>>(0).ok().flatten()))
}

async fn pair_handler(
    State(state): State<Arc<ServerState>>,
    Extension(TlsPeerFingerprint(peer)): Extension<TlsPeerFingerprint>,
    Json(req): Json<PairRequest>,
) -> Json<PairResponse> {
    // Einmal-Token: prüfen und im selben Lock verbrauchen (kein await dazwischen).
    // Ein abgelaufenes Token wird dabei verworfen.
    let ok = {
        let now = now_ms();
        let mut guard = state.pairing_token.lock().unwrap();
        match guard.as_ref() {
            Some((_, expires)) if now >= *expires => {
                *guard = None;
                false
            }
            Some((token, _)) if token == &req.token => {
                *guard = None;
                true
            }
            _ => false,
        }
    };
    if !ok {
        log::warn!(
            "pairing rejected: bad/expired token (claimed device {})",
            req.device_id
        );
        return Json(PairResponse::error(
            &state,
            "ungültiges oder abgelaufenes Token".into(),
        ));
    }

    // Identität kommt ausschließlich aus dem TLS-Zertifikat.
    if !req.fingerprint.is_empty() && req.fingerprint != peer {
        return Json(PairResponse::error(
            &state,
            "Fingerprint weicht vom TLS-Zertifikat ab".into(),
        ));
    }

    match pairing_conflict(&state.db, &req.device_id, &peer).await {
        Ok(None) => {}
        Ok(Some(message)) => {
            return Json(PairResponse::error(&state, message.to_string()));
        }
        Err(e) => {
            return Json(PairResponse::error(&state, format!("device: {e}")));
        }
    }

    // Gegenstelle als offene Kopplung aufnehmen (Pin bleibt der TLS-Wert).
    let pending_since = match upsert_pending_peer(
        &state.db,
        &req.device_id,
        &peer,
        None,
        req.name.as_deref(),
        req.platform.as_deref(),
    )
    .await
    {
        Ok(pending_since) => pending_since,
        Err(e) => return Json(PairResponse::error(&state, e.to_string())),
    };

    log::info!("pairing accepted: device {}", req.device_id);
    let our_id = local_device_id(&state.db).await.unwrap_or_default();
    // Das gerade verbrauchte Einmal-Token geht in den SAS ein; der Scanner
    // bekommt denselben Wert in der Antwort (er rechnet ihn nicht selbst).
    let sas = pairing::sas(&state.fingerprint, &peer, &req.token);
    // Der Anzeigende erfährt so vom erfolgreichen Scan (ohne Token).
    if let Some(app) = &state.app {
        let _ = app.emit(
            "pairing-completed",
            serde_json::json!({
                "deviceId": req.device_id,
                "name": req.name,
                "platform": req.platform,
                "sas": sas,
                // Zertifikat der Gegenseite — bindet die spätere Freigabe.
                "fingerprint": peer.as_str(),
                // Kennung genau dieses Versuchs (die eigene offene Zeile).
                // Nicht in der Antwort an den Scanner: der hat sein eigenes.
                "pendingSince": pending_since,
            }),
        );
    }
    let (name, platform) = crate::sync::local_device_labels(&state.db)
        .await
        .unwrap_or_default();
    Json(PairResponse {
        device_id: our_id,
        fingerprint: state.fingerprint.clone(),
        sas,
        error: None,
        name,
        platform,
    })
}

async fn get_media(
    State(state): State<Arc<ServerState>>,
    UrlPath(path): UrlPath<String>,
) -> Result<(HeaderMap, Vec<u8>), StatusCode> {
    // Fail closed: nur Medien, die diese Instanz selbst in `file` referenziert.
    match is_referenced_media(&state.db, &path).await {
        Ok(true) => {}
        Ok(false) => return Err(StatusCode::NOT_FOUND),
        Err(e) => {
            log::warn!("get_media lookup failed: {e}");
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
    }
    let full =
        safe_media_path(&state.dir, &path).ok_or(StatusCode::BAD_REQUEST)?;
    match std::fs::metadata(&full) {
        Ok(meta) if meta.is_file() => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(StatusCode::NOT_FOUND)
        }
        _ => return Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
    let bytes = if crate::dtos::knowledge::is_knowledge_media(&path) {
        tokio::task::spawn_blocking(move || {
            let mut bytes = Vec::new();
            std::fs::File::open(full)
                .and_then(|file| {
                    file.take(MAX_MEDIA_BYTES as u64 + 1)
                        .read_to_end(&mut bytes)
                })
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            if bytes.len() > MAX_MEDIA_BYTES {
                return Err(StatusCode::PAYLOAD_TOO_LARGE);
            }
            Ok(bytes)
        })
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)??
    } else {
        std::fs::read(&full).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    };
    let value = HeaderValue::from_str(&sha256_hex(&bytes))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut headers = HeaderMap::new();
    headers.insert(SHA_HEADER, value);
    Ok((headers, bytes))
}

async fn put_media(
    State(state): State<Arc<ServerState>>,
    Extension(peer): Extension<AuthorizedPeer>,
    UrlPath(path): UrlPath<String>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    // Fail closed: nur referenzierte Medien dürfen geschrieben werden.
    match is_referenced_media(&state.db, &path).await {
        Ok(true) => {}
        Ok(false) => return StatusCode::BAD_REQUEST,
        Err(e) => {
            log::warn!("put_media lookup failed: {e}");
            return StatusCode::INTERNAL_SERVER_ERROR;
        }
    }
    let Some(sha) = headers.get(SHA_HEADER).and_then(|v| v.to_str().ok())
    else {
        return StatusCode::BAD_REQUEST;
    };
    let declared = headers
        .get(axum::http::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok());
    if declared.is_some_and(|len| len > MAX_MEDIA_BYTES)
        || body.len() > MAX_MEDIA_BYTES
    {
        return StatusCode::PAYLOAD_TOO_LARGE;
    }
    let sha = sha.to_owned();
    let dir = state.dir.clone();
    match tokio::task::spawn_blocking(move || {
        store_media(&dir, &path, &body, &sha)
    })
    .await
    {
        Ok(Ok(())) => {
            publish_incoming_status(&state, &peer.device_id, 0, true).await;
            StatusCode::NO_CONTENT
        }
        Ok(Err(e)) => {
            log::warn!("put_media rejected: {e}");
            StatusCode::BAD_REQUEST
        }
        Err(e) => {
            log::warn!("put_media worker failed: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

/// Ein Peer über HTTPS: präsentiert die eigene Identität und akzeptiert nur das
/// gepinnte Zertifikat.
pub struct HttpPeer {
    client: reqwest::Client,
    base: String,
}

impl HttpPeer {
    pub fn new(
        identity: &DeviceIdentity,
        pinned_fingerprint: &str,
        addr: SocketAddr,
    ) -> Result<Self, MyError> {
        let config = tls::client_config(identity, pinned_fingerprint)?;
        // LAN client: bound a stalled peer (so it can't hold the single sync
        // session slot forever) and never route through a proxy or follow
        // redirects — the connection must go straight to the pinned address.
        let client = reqwest::Client::builder()
            .use_preconfigured_tls((*config).clone())
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(60))
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| MyError::Validation(format!("http client: {e}")))?;
        Ok(Self {
            client,
            base: format!("https://{addr}"),
        })
    }

    /// Schickt eine Kopplungs-Anfrage an einen laufenden Sync-Server.
    pub async fn pair(
        &self,
        token: &str,
        device_id: &str,
        fingerprint: &str,
        name: Option<&str>,
        platform: Option<&str>,
    ) -> Result<PairResponse, MyError> {
        let body = serde_json::to_vec(&serde_json::json!({
            "token": token,
            "deviceId": device_id,
            "fingerprint": fingerprint,
            "name": name,
            "platform": platform,
        }))
        .map_err(|e| MyError::Validation(e.to_string()))?;
        let resp = self
            .client
            .post(format!("{}/pair", self.base))
            .header(CONTENT_TYPE, JSON)
            .body(body)
            .send()
            .await
            .map_err(reqwest_err)?;
        decode(resp).await
    }
}

/// Transport-Fehler: keine Verbindung oder Zeitüberschreitung heißt „nicht
/// erreichbar" (`Offline`), alles andere ist ein echter Protokoll-/HTTP-Fehler.
fn reqwest_err(e: reqwest::Error) -> MyError {
    if e.is_connect() || e.is_timeout() {
        MyError::Offline(e.to_string())
    } else {
        MyError::Validation(format!("http: {e}"))
    }
}

async fn decode<T: serde::de::DeserializeOwned>(
    resp: reqwest::Response,
) -> Result<T, MyError> {
    let status = resp.status();
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| MyError::Validation(format!("http body: {e}")))?;
    if !status.is_success() {
        return Err(MyError::Validation(format!(
            "http {status}: {}",
            String::from_utf8_lossy(&bytes)
        )));
    }
    serde_json::from_slice(&bytes)
        .map_err(|e| MyError::Validation(format!("http json: {e}")))
}

impl Peer for HttpPeer {
    async fn digest(
        &self,
        req: DigestRequest,
    ) -> Result<DigestResponse, MyError> {
        let body = serde_json::to_vec(&req)
            .map_err(|e| MyError::Validation(e.to_string()))?;
        let resp = self
            .client
            .post(format!("{}/sync/digest", self.base))
            .header(CONTENT_TYPE, JSON)
            .body(body)
            .send()
            .await
            .map_err(reqwest_err)?;
        decode(resp).await
    }

    async fn send_changes(
        &self,
        req: ChangesRequest,
    ) -> Result<ChangesResponse, MyError> {
        let body = serde_json::to_vec(&req)
            .map_err(|e| MyError::Validation(e.to_string()))?;
        let resp = self
            .client
            .post(format!("{}/sync/changes", self.base))
            .header(CONTENT_TYPE, JSON)
            .body(body)
            .send()
            .await
            .map_err(reqwest_err)?;
        decode(resp).await
    }

    async fn get_media(
        &self,
        relative: &str,
    ) -> Result<Option<(String, Vec<u8>)>, MyError> {
        let mut resp = self
            .client
            .get(format!("{}/media/{relative}", self.base))
            .send()
            .await
            .map_err(reqwest_err)?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        resp = resp.error_for_status().map_err(reqwest_err)?;
        let sha = resp
            .headers()
            .get(SHA_HEADER)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
            .ok_or_else(|| {
                MyError::Validation("media response has no content hash".into())
            })?;
        if crate::dtos::knowledge::is_knowledge_media(relative) {
            if resp
                .content_length()
                .is_some_and(|len| len > MAX_MEDIA_BYTES as u64)
            {
                return Err(MyError::Validation(
                    "knowledge media body is too large".into(),
                ));
            }
            let mut bytes = Vec::new();
            while let Some(chunk) = resp.chunk().await.map_err(reqwest_err)? {
                if chunk.len() > MAX_MEDIA_BYTES - bytes.len() {
                    return Err(MyError::Validation(
                        "knowledge media body is too large".into(),
                    ));
                }
                bytes.extend_from_slice(&chunk);
            }
            return Ok(Some((sha, bytes)));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| MyError::Validation(format!("http body: {e}")))?;
        Ok(Some((sha, bytes.to_vec())))
    }

    async fn put_media(
        &self,
        relative: &str,
        sha256: &str,
        bytes: &[u8],
    ) -> Result<(), MyError> {
        let resp = self
            .client
            .put(format!("{}/media/{relative}", self.base))
            .header(SHA_HEADER, sha256)
            .body(bytes.to_vec())
            .send()
            .await
            .map_err(reqwest_err)?;
        if !resp.status().is_success() {
            return Err(MyError::Validation(format!(
                "put media {}",
                resp.status()
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::fabric::{apply_fabric, FabricSave};
    use crate::entities::prelude::Fabric;
    use crate::sync::identity;
    use crate::sync::session::{run_session, PROTOCOL_VERSION};
    use migration::MigratorTrait;
    use sea_orm::{ConnectOptions, Database, EntityTrait};
    use std::path::PathBuf;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    pub(super) async fn setup() -> DatabaseConnection {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        migration::Migrator::up(&db, None).await.unwrap();
        crate::database::ensure_local_device(&db).await.unwrap();
        db
    }

    pub(super) fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("it-http-{tag}-{}", uuid::Uuid::new_v4()))
    }

    /// Trägt eine Gegenstelle in die Allowlist ein (wie nach der Kopplung).
    pub(super) async fn allow(
        db: &DatabaseConnection,
        device_id: &str,
        fingerprint: &str,
        revoked: bool,
    ) {
        allow_with_confirmation(db, device_id, fingerprint, revoked, true)
            .await;
    }

    /// Wie `allow`, aber ohne SAS-Freigabe (`confirmed = 0`).
    pub(super) async fn allow_unconfirmed(
        db: &DatabaseConnection,
        device_id: &str,
        fingerprint: &str,
    ) {
        allow_with_confirmation(db, device_id, fingerprint, false, false).await;
    }

    async fn allow_with_confirmation(
        db: &DatabaseConnection,
        device_id: &str,
        fingerprint: &str,
        revoked: bool,
        confirmed: bool,
    ) {
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO device \
               (device_id, public_key, is_local, local_seq, revoked, confirmed) \
             VALUES (?, ?, 0, 0, ?, ?)",
            [
                Value::from(device_id),
                Value::from(fingerprint),
                Value::from(revoked),
                Value::from(confirmed),
            ],
        ))
        .await
        .unwrap();
    }

    /// Startet den Sync-Server auf einem Socket; liefert Adresse + Identität.
    pub(super) async fn start_server(
        db: DatabaseConnection,
        dir: PathBuf,
        token: Option<(String, i64)>,
    ) -> (SocketAddr, DeviceIdentity) {
        start_server_with_status(db, dir, token, Default::default()).await
    }

    async fn start_server_with_status(
        db: DatabaseConnection,
        dir: PathBuf,
        token: Option<(String, i64)>,
        status: Arc<SyncStatuses>,
    ) -> (SocketAddr, DeviceIdentity) {
        let id = identity::load_or_create(&temp_dir("id")).unwrap();
        let tls_config = tls::server_config(&id).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let state = Arc::new(ServerState {
            db,
            dir,
            fingerprint: id.fingerprint.clone(),
            pairing_token: Arc::new(Mutex::new(token)),
            app: None,
            status,
        });
        tokio::spawn(serve_tls(listener, tls_config, state));
        (addr, id)
    }

    /// Wie `start_server`, aber mit vom Test gehaltenem Token-Slot: derselbe
    /// Server (dieselbe Identität) kann so zweimal koppeln — einmal je Token.
    async fn start_server_with_token_slot(
        db: DatabaseConnection,
        dir: PathBuf,
        slot: Arc<Mutex<Option<(String, i64)>>>,
    ) -> (SocketAddr, DeviceIdentity) {
        let id = identity::load_or_create(&temp_dir("id")).unwrap();
        let tls_config = tls::server_config(&id).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let state = Arc::new(ServerState {
            db,
            dir,
            fingerprint: id.fingerprint.clone(),
            pairing_token: slot,
            app: None,
            status: Default::default(),
        });
        tokio::spawn(serve_tls(listener, tls_config, state));
        (addr, id)
    }

    /// Ein noch gültiges Kopplungs-Token.
    fn live(token: &str) -> Option<(String, i64)> {
        Some((token.to_string(), now_ms() + pairing::TOKEN_TTL_MS))
    }

    /// Anfragen älterer Versionen (ohne `platform`) bleiben gültig.
    #[test]
    fn pair_request_without_platform_parses() {
        let req: PairRequest = serde_json::from_str(
            r#"{"token":"t","deviceId":"d","fingerprint":"f","name":"Handy"}"#,
        )
        .unwrap();
        assert_eq!(req.name.as_deref(), Some("Handy"));
        assert_eq!(req.platform, None);
    }

    fn digest_request() -> DigestRequest {
        DigestRequest {
            device_id: "client-device".to_string(),
            app_version: "test".to_string(),
            migration_version: None,
            protocol_version: PROTOCOL_VERSION,
            vector: Default::default(),
            name: None,
            platform: None,
            addr: None,
        }
    }

    /// Schickt eine rohe HTTP/1.1-Anfrage über TLS und liefert den Status-Code.
    async fn raw_status(
        addr: SocketAddr,
        config: Arc<rustls::ClientConfig>,
        target: &str,
    ) -> u16 {
        let connector = tokio_rustls::TlsConnector::from(config);
        let stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let name = rustls::pki_types::ServerName::IpAddress(addr.ip().into());
        let mut tls = connector.connect(name, stream).await.unwrap();
        let request = format!(
            "GET {target} HTTP/1.1\r\nHost: iron-thread\r\nConnection: close\r\n\r\n"
        );
        tls.write_all(request.as_bytes()).await.unwrap();
        let mut buf = Vec::new();
        tls.read_to_end(&mut buf).await.unwrap();
        status_of(&buf)
    }

    /// Rohes `PUT /media/…` über TLS (mit SHA-Header) — liefert den Status.
    async fn raw_put(
        addr: SocketAddr,
        config: Arc<rustls::ClientConfig>,
        target: &str,
        sha: &str,
        body: &[u8],
    ) -> u16 {
        let connector = tokio_rustls::TlsConnector::from(config);
        let stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let name = rustls::pki_types::ServerName::IpAddress(addr.ip().into());
        let mut tls = connector.connect(name, stream).await.unwrap();
        let head = format!(
            "PUT {target} HTTP/1.1\r\nHost: iron-thread\r\n{SHA_HEADER}: {sha}\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        tls.write_all(head.as_bytes()).await.unwrap();
        tls.write_all(body).await.unwrap();
        let mut buf = Vec::new();
        tls.read_to_end(&mut buf).await.unwrap();
        status_of(&buf)
    }

    fn status_of(response: &[u8]) -> u16 {
        String::from_utf8_lossy(response)
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .expect("Status-Zeile")
    }

    /// Echte Sitzung über HTTPS (mTLS + Pinning) auf einem Socket.
    #[tokio::test]
    async fn https_session_over_socket_converges() {
        let server_db = setup().await;
        let client_db = setup().await;
        let sdir = temp_dir("server");
        let cdir = temp_dir("client");
        std::fs::create_dir_all(sdir.join("fabric")).unwrap();
        std::fs::write(sdir.join("fabric/x.jpg"), b"PHOTO").unwrap();
        apply_fabric(
            &server_db,
            FabricSave {
                id: "fab".to_string(),
                is_new: true,
                name: Some("Blau".to_string()),
                length: Some(1.0),
                width: None,
                costs: None,
                total_costs: None,
                producer: None,
                kind_of_fabric_id: None,
                date_of_purchase: None,
                hidden: false,
                new_photo: Some("fabric/x.jpg".to_string()),
                preview: None,
                projects: vec![],
            },
        )
        .await
        .unwrap();

        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        allow(&server_db, "client-device", &client_id.fingerprint, false).await;
        let (addr, server_id) = start_server(server_db, sdir, None).await;

        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();
        let report =
            run_session(&peer, &client_db, &cdir, &server_id.fingerprint)
                .await
                .unwrap();

        assert!(report.blocked.is_none(), "{:?}", report.blocked);
        assert!(
            Fabric::find_by_id("fab".to_string())
                .one(&client_db)
                .await
                .unwrap()
                .is_some(),
            "Metadaten über HTTPS übertragen"
        );
        assert_eq!(
            std::fs::read(cdir.join("fabric/x.jpg")).unwrap(),
            b"PHOTO",
            "Medium über HTTPS übertragen"
        );
    }

    #[tokio::test]
    async fn knowledge_http_download_rejects_an_oversized_declared_body() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0; 1024];
            assert_ne!(stream.read(&mut request).await.unwrap(), 0);
            stream.write_all(format!(
                "HTTP/1.1 200 OK\r\n{SHA_HEADER}: test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                MAX_MEDIA_BYTES + 1,
            ).as_bytes()).await.unwrap();
        });
        let dir = temp_dir("knowledge-limit");
        let id = identity::load_or_create(&dir).unwrap();
        let mut peer = HttpPeer::new(&id, &id.fingerprint, addr).unwrap();
        peer.base = format!("http://{addr}");
        let result = peer
            .get_media("knowledge/01234567-89ab-4cde-8f01-234567890abc.pdf")
            .await;
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("knowledge media body is too large"));
        server.await.unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn knowledge_review_sync_http_missing_then_put_and_download_refresh_both_sides(
    ) {
        use crate::dtos::knowledge::{
            save_knowledge, KnowledgeDTO, NewKnowledgeFile,
        };
        use crate::sync::autosync::{SyncRuntime, SyncState};
        let server_db = setup().await;
        let client_db = setup().await;
        let root = temp_dir("knowledge-incomplete");
        let server_dir = root.join("server");
        let client_dir = root.join("client");
        let id =
            identity::load_or_create(&root.join("client-identity")).unwrap();
        let client_device = local_device_id(&client_db).await.unwrap();
        let server_device = local_device_id(&server_db).await.unwrap();
        allow(&server_db, &client_device, &id.fingerprint, false).await;
        let path = "knowledge/01234567-89ab-4cde-8f01-234567890abc.pdf";
        let original = server_dir.join(path);
        std::fs::create_dir_all(original.parent().unwrap()).unwrap();
        let pdf = b"%PDF-1.4\nknowledge fixture\n%%EOF";
        std::fs::write(&original, pdf).unwrap();
        save_knowledge(
            &server_db,
            &server_dir,
            KnowledgeDTO {
                name: "Instructions".into(),
                new_files: vec![NewKnowledgeFile {
                    path: original.to_string_lossy().to_string(),
                    preview_path: None,
                    display_name: None,
                }],
                ..Default::default()
            },
        )
        .await
        .unwrap();
        std::fs::remove_file(&original).unwrap();

        let server_status = Arc::new(SyncStatuses::default());
        let (addr, server_id) = start_server_with_status(
            server_db,
            server_dir,
            None,
            server_status.clone(),
        )
        .await;
        let client_status = Arc::new(SyncStatuses::default());
        let rt = SyncRuntime::new(
            None,
            client_db,
            client_dir.clone(),
            id.clone(),
            client_status.clone(),
        );
        let first = rt
            .sync_now(
                &server_device,
                Some(&addr.to_string()),
                Some(&server_id.fingerprint),
            )
            .await
            .unwrap();
        assert_eq!(first.applied, 2);
        assert_eq!(first.pending_media, 1);
        assert_eq!(rt.statuses()[0].state, SyncState::Incomplete);
        assert_eq!(client_status.refresh_count(), 1);
        assert_eq!(server_status.statuses()[0].device_id, client_device);
        assert_eq!(server_status.statuses()[0].state, SyncState::Incomplete);
        assert_eq!(server_status.refresh_count(), 0);

        let peer = HttpPeer::new(&id, &server_id.fingerprint, addr).unwrap();
        peer.put_media(path, &sha256_hex(pdf), pdf).await.unwrap();
        assert_eq!(server_status.statuses()[0].state, SyncState::Ok);
        assert_eq!(server_status.statuses()[0].applied, 0);
        assert_eq!(server_status.refresh_count(), 1);
        let second = rt
            .sync_now(
                &server_device,
                Some(&addr.to_string()),
                Some(&server_id.fingerprint),
            )
            .await
            .unwrap();
        assert_eq!(
            (second.applied, second.downloaded, second.pending_media),
            (0, 1, 0)
        );
        assert_eq!(rt.statuses()[0].state, SyncState::Ok);
        assert_eq!(client_status.refresh_count(), 2);
        assert_eq!(std::fs::read(client_dir.join(path)).unwrap(), pdf);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Kopplung über HTTPS: Token wird geprüft, das TLS-Zertifikat wird gepinnt.
    #[tokio::test]
    async fn pairing_adds_the_peer_to_the_allowlist() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        let token = pairing::new_token();
        let (addr, server_id) =
            start_server(server_db.clone(), temp_dir("server"), live(&token))
                .await;

        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();
        let response = peer
            .pair(
                &token,
                "peer-device",
                &client_id.fingerprint,
                Some("Handy"),
                Some("android"),
            )
            .await
            .unwrap();
        assert!(response.error.is_none(), "{:?}", response.error);
        assert_eq!(response.fingerprint, server_id.fingerprint);
        assert_eq!(
            response.sas,
            pairing::sas(
                &server_id.fingerprint,
                &client_id.fingerprint,
                &token
            )
        );

        // Peer ist mit dem TLS-Fingerprint in der Allowlist des Servers.
        let rows = server_db
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT public_key, name, platform, confirmed, pending_since \
                 FROM device WHERE device_id = 'peer-device'",
                [],
            ))
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        let pinned: Option<String> = rows[0].try_get_by_index(0).unwrap();
        assert_eq!(pinned.as_deref(), Some(client_id.fingerprint.as_str()));
        let name: Option<String> = rows[0].try_get_by_index(1).unwrap();
        assert_eq!(name.as_deref(), Some("Handy"));
        let platform: Option<String> = rows[0].try_get_by_index(2).unwrap();
        assert_eq!(platform.as_deref(), Some("android"));
        // Noch nicht bestätigt: erst der SAS-Abgleich gibt das Gerät frei.
        let confirmed: bool = rows[0].try_get_by_index(3).unwrap();
        assert!(!confirmed, "Kopplung startet unbestätigt");
        let pending: Option<i64> = rows[0].try_get_by_index(4).unwrap();
        assert!(pending.is_some(), "pending_since gesetzt");
        // Die Antwort trägt die eigenen Labels (`app` ist im Test `None`, also
        // kein `pairing-completed`-Event).
        assert_eq!(response.device_id.len(), 36, "eigene Geräte-ID");
        assert!(response.platform.is_some(), "Plattform in der Antwort");
    }

    /// Das Kopplungs-Token ist einmalig.
    #[tokio::test]
    async fn pairing_token_is_single_use() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        let token = pairing::new_token();
        let (addr, server_id) =
            start_server(server_db, temp_dir("server"), live(&token)).await;

        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();
        let first = peer
            .pair(&token, "peer-device", &client_id.fingerprint, None, None)
            .await
            .unwrap();
        assert!(first.error.is_none(), "{:?}", first.error);

        let second = peer
            .pair(&token, "peer-device", &client_id.fingerprint, None, None)
            .await
            .unwrap();
        assert!(second.error.is_some(), "Token ist verbraucht");
    }

    /// Dasselbe Gerätepaar, aber ein neues Token → ein neuer SAS. Ohne die
    /// Token-Bindung wäre der Code hier für immer derselbe.
    #[tokio::test]
    async fn a_new_token_yields_a_new_sas_for_the_same_pair() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        // Ein Server, ein fester Token-Slot: beide Kopplungen sind dasselbe
        // Gerätepaar (gleiche Identität auf beiden Seiten).
        let slot = Arc::new(Mutex::new(None));
        let (addr, server_id) = start_server_with_token_slot(
            server_db,
            temp_dir("server"),
            slot.clone(),
        )
        .await;
        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();

        let first_token = pairing::new_token();
        *slot.lock().unwrap() = live(&first_token);
        let first = peer
            .pair(
                &first_token,
                "peer-device",
                &client_id.fingerprint,
                None,
                None,
            )
            .await
            .unwrap();
        assert!(first.error.is_none(), "{:?}", first.error);

        let second_token = pairing::new_token();
        assert_ne!(first_token, second_token);
        *slot.lock().unwrap() = live(&second_token);
        let second = peer
            .pair(
                &second_token,
                "peer-device",
                &client_id.fingerprint,
                None,
                None,
            )
            .await
            .unwrap();
        assert!(second.error.is_none(), "{:?}", second.error);

        assert_eq!(
            first.sas,
            pairing::sas(
                &server_id.fingerprint,
                &client_id.fingerprint,
                &first_token
            ),
            "SAS gehört zum ersten Token"
        );
        assert_ne!(first.sas, second.sas, "neues Token → neuer Code");
    }

    /// Ein abgelaufenes Kopplungs-Token wird abgelehnt (und verworfen).
    #[tokio::test]
    async fn expired_pairing_token_is_rejected() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        let token = pairing::new_token();
        let expired = Some((token.clone(), now_ms() - 1));
        let (addr, server_id) =
            start_server(server_db, temp_dir("server"), expired).await;

        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();
        let response = peer
            .pair(&token, "peer-device", &client_id.fingerprint, None, None)
            .await
            .unwrap();
        assert!(response.error.is_some(), "{:?}", response.error);
    }

    /// Ein abweichender Fingerprint im Body wird abgelehnt (TLS gilt).
    #[tokio::test]
    async fn pairing_rejects_body_fingerprint_mismatch() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        let token = pairing::new_token();
        let (addr, server_id) =
            start_server(server_db, temp_dir("server"), live(&token)).await;

        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();
        let response = peer
            .pair(&token, "peer-device", "fremder-fingerprint", None, None)
            .await
            .unwrap();
        assert!(response.error.is_some(), "{:?}", response.error);
    }

    /// Ohne Client-Zertifikat kommt keine Verbindung zustande.
    #[tokio::test]
    async fn requests_without_client_certificate_fail() {
        let server_db = setup().await;
        let (addr, server_id) =
            start_server(server_db, temp_dir("server"), None).await;

        let config =
            tls::client_config_without_identity(&server_id.fingerprint)
                .unwrap();
        let client = reqwest::Client::builder()
            .use_preconfigured_tls((*config).clone())
            .build()
            .unwrap();
        let result = client
            .post(format!("https://{addr}/sync/digest"))
            .header(CONTENT_TYPE, JSON)
            .body(serde_json::to_vec(&digest_request()).unwrap())
            .send()
            .await;
        assert!(result.is_err(), "Server verlangt ein Client-Zertifikat");
    }

    /// Gekoppeltes Gerät (revoked = 0) darf synchronisieren.
    #[tokio::test]
    async fn paired_client_gets_digest() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        allow(&server_db, "client-device", &client_id.fingerprint, false).await;
        let (addr, server_id) =
            start_server(server_db, temp_dir("server"), None).await;

        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();
        let response = peer.digest(digest_request()).await.unwrap();
        assert!(!response.device_id.is_empty(), "Server hat geantwortet");
    }

    /// Adresse einer Gerätezeile (oder `None`).
    async fn device_address(
        db: &DatabaseConnection,
        device_id: &str,
    ) -> Option<String> {
        let rows = db
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT address FROM device WHERE device_id = ?",
                [Value::from(device_id)],
            ))
            .await
            .unwrap();
        rows.first().and_then(|r| r.try_get_by_index(0).unwrap())
    }

    /// Der Server merkt sich die Adresse des Absenders in dessen Peer-Zeile.
    #[tokio::test]
    async fn digest_stores_the_peer_address() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        allow(&server_db, "client-device", &client_id.fingerprint, false).await;
        let (addr, server_id) =
            start_server(server_db.clone(), temp_dir("server"), None).await;

        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();
        let mut request = digest_request();
        request.addr = Some("192.168.1.42:42719".to_string());
        peer.digest(request).await.unwrap();

        assert_eq!(
            device_address(&server_db, "client-device").await.as_deref(),
            Some("192.168.1.42:42719"),
            "Adresse des Clients gespeichert"
        );
    }

    /// Eine fremde `device_id` unter eigenem (autorisiertem) Zertifikat darf
    /// keine Adresse in eine andere Peer-Zeile schreiben.
    #[tokio::test]
    async fn digest_does_not_store_an_address_for_a_foreign_device_id() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        let other_id = identity::load_or_create(&temp_dir("other-id")).unwrap();
        allow(&server_db, "client-device", &client_id.fingerprint, false).await;
        allow(&server_db, "other-device", &other_id.fingerprint, false).await;
        let (addr, server_id) =
            start_server(server_db.clone(), temp_dir("server"), None).await;

        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();
        let mut request = digest_request();
        request.device_id = "other-device".to_string();
        request.addr = Some("192.168.1.66:42719".to_string());
        peer.digest(request).await.unwrap();

        assert_eq!(
            device_address(&server_db, "other-device").await,
            None,
            "fremde Gerätezeile bleibt unverändert"
        );
        assert_eq!(
            device_address(&server_db, "client-device").await.as_deref(),
            Some("192.168.1.66:42719"),
            "die Zeile des TLS-Fingerprints bekommt die Adresse"
        );
    }

    /// Nicht gekoppeltes Gerät wird abgewiesen (403).
    #[tokio::test]
    async fn unpaired_client_is_forbidden() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        let (addr, server_id) =
            start_server(server_db, temp_dir("server"), None).await;

        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();
        let error =
            peer.digest(digest_request()).await.unwrap_err().to_string();
        assert!(error.contains("403"), "{error}");
    }

    /// Noch nicht bestätigtes Gerät wird abgewiesen (403).
    #[tokio::test]
    async fn unconfirmed_client_is_forbidden() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        allow_unconfirmed(&server_db, "client-device", &client_id.fingerprint)
            .await;
        let (addr, server_id) =
            start_server(server_db, temp_dir("server"), None).await;

        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();
        let error =
            peer.digest(digest_request()).await.unwrap_err().to_string();
        assert!(error.contains("403"), "{error}");
    }

    /// Der guardete Upsert ist kein stiller No-op: ein abweichender Pin wird als
    /// Fehler gemeldet statt als Erfolg (Race hinter dem Vorfilter).
    #[tokio::test]
    async fn guarded_upsert_reports_a_rejected_write() {
        let db = setup().await;
        db.execute_unprepared(
            "INSERT INTO device \
               (device_id, public_key, is_local, local_seq, revoked, confirmed) \
             VALUES ('peer-device', 'fremd-fp', 0, 0, 0, 1)",
        )
        .await
        .unwrap();

        let error = upsert_pending_peer(
            &db,
            "peer-device",
            "neuer-fp",
            None,
            None,
            None,
        )
        .await
        .unwrap_err();
        assert!(error.to_string().contains("Zertifikat"), "{error}");

        // Der bestehende Pin bleibt unangetastet.
        let rows = db
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT public_key FROM device WHERE device_id = 'peer-device'",
                [],
            ))
            .await
            .unwrap();
        let pinned: Option<String> = rows[0].try_get_by_index(0).unwrap();
        assert_eq!(pinned.as_deref(), Some("fremd-fp"));
    }

    /// Entkoppeltes Gerät wird abgewiesen (403).
    #[tokio::test]
    async fn revoked_client_is_forbidden() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        allow(&server_db, "client-device", &client_id.fingerprint, true).await;
        let (addr, server_id) =
            start_server(server_db, temp_dir("server"), None).await;

        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();
        let error =
            peer.digest(digest_request()).await.unwrap_err().to_string();
        assert!(error.contains("403"), "{error}");
    }

    /// Medienpfade dürfen `data_dir` nicht verlassen (404, keine Datei außen).
    #[tokio::test]
    async fn media_path_traversal_is_rejected() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        allow(&server_db, "client-device", &client_id.fingerprint, false).await;

        let base = temp_dir("media");
        let dir = base.join("data");
        std::fs::create_dir_all(&dir).unwrap();
        let (addr, server_id) = start_server(server_db, dir, None).await;

        let config =
            tls::client_config(&client_id, &server_id.fingerprint).unwrap();
        assert_eq!(
            raw_status(addr, config.clone(), "/media/%2e%2e%2fevil").await,
            404
        );
        assert_eq!(
            raw_status(addr, config, "/media/%2fetc%2fpasswd").await,
            404
        );
        assert!(!base.join("evil").exists(), "nichts außerhalb abgelegt");

        std::fs::remove_dir_all(&base).ok();
    }

    /// Identität und DB liegen im selben Verzeichnis, sind aber **keine** Medien:
    /// weder lesbar noch überschreibbar.
    #[tokio::test]
    async fn credentials_and_db_are_not_media() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        allow(&server_db, "client-device", &client_id.fingerprint, false).await;

        let base = temp_dir("guard");
        let dir = base.join("data");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("device-key.pem"), b"SECRET").unwrap();
        std::fs::write(dir.join("iron_thread.db"), b"SQLITE").unwrap();
        let (addr, server_id) =
            start_server(server_db, dir.clone(), None).await;
        let config =
            tls::client_config(&client_id, &server_id.fingerprint).unwrap();

        assert_eq!(
            raw_status(addr, config.clone(), "/media/device-key.pem").await,
            404
        );
        assert_eq!(
            raw_status(addr, config.clone(), "/media/iron_thread.db").await,
            404
        );
        assert_eq!(
            raw_put(
                addr,
                config,
                "/media/device-key.pem",
                &sha256_hex(b"PWNED"),
                b"PWNED"
            )
            .await,
            400
        );
        assert_eq!(
            std::fs::read(dir.join("device-key.pem")).unwrap(),
            b"SECRET",
            "Key unverändert"
        );

        std::fs::remove_dir_all(&base).ok();
    }

    /// Referenzierte Medien werden geliefert, aber nie überschrieben.
    #[tokio::test]
    async fn referenced_media_is_served_but_not_overwritten() {
        let server_db = setup().await;
        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        allow(&server_db, "client-device", &client_id.fingerprint, false).await;

        let base = temp_dir("referenced");
        let dir = base.join("data");
        std::fs::create_dir_all(dir.join("fabric")).unwrap();
        std::fs::write(dir.join("fabric/a.jpg"), b"PHOTO").unwrap();
        server_db
            .execute_unprepared(
                "INSERT INTO fabric (id, name) VALUES ('f', 'F')",
            )
            .await
            .unwrap();
        server_db
            .execute_unprepared(
                "INSERT INTO file (id, path, preview_path, fabric_id, is_main) \
                 VALUES ('fx', 'fabric/a.jpg', NULL, 'f', 1)",
            )
            .await
            .unwrap();

        let (addr, server_id) =
            start_server(server_db, dir.clone(), None).await;
        let peer =
            HttpPeer::new(&client_id, &server_id.fingerprint, addr).unwrap();

        let (sha, bytes) = peer
            .get_media("fabric/a.jpg")
            .await
            .unwrap()
            .expect("referenziertes Medium wird geliefert");
        assert_eq!(bytes, b"PHOTO");
        assert_eq!(sha, sha256_hex(b"PHOTO"));

        // Anderer Inhalt (mit passendem Hash) ⇒ abgelehnt, Datei unverändert.
        let err = peer
            .put_media("fabric/a.jpg", &sha256_hex(b"OTHER"), b"OTHER")
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("400"), "{err}");
        assert_eq!(std::fs::read(dir.join("fabric/a.jpg")).unwrap(), b"PHOTO");

        // Gleicher Inhalt ⇒ No-op ohne Fehler.
        peer.put_media("fabric/a.jpg", &sha, b"PHOTO")
            .await
            .unwrap();

        std::fs::remove_dir_all(&base).ok();
    }
}

/// Drei-Knoten-Sync über den **echten** Transport (HTTPS/mTLS + Pinning).
///
/// Jeder Knoten läuft als eigener `serve_tls`-Server; eine `session` synct
/// beide Richtungen, genau wie der produktive Autosync. Wiederverwendet das
/// Zwei-Knoten-Harness aus {@link tests}.
#[cfg(test)]
mod three_node {
    use super::tests::{allow, setup, start_server, temp_dir};
    use super::*;
    use crate::dtos::folder::{delete_folder, move_entry, save_folder};
    use crate::dtos::pattern::{apply_pattern, PatternSave};
    use crate::entities::prelude::{Folder, Pattern};
    use crate::sync::session::{run_session, SessionReport};
    use crate::sync::{mark_deleted, vector_of};
    use sea_orm::{EntityTrait, QueryResult};

    /// Ein eigenständiger Sync-Knoten: DB, Datenverzeichnis, Identität, Server.
    pub(super) struct Node {
        pub(super) db: DatabaseConnection,
        pub(super) dir: PathBuf,
        pub(super) id: DeviceIdentity,
        pub(super) addr: SocketAddr,
    }

    /// Frischer Knoten mit eigenem TLS-Server (in-memory DB + Migrationen).
    pub(super) async fn node() -> Node {
        let db = setup().await;
        let dir = temp_dir("node");
        let (addr, id) = start_server(db.clone(), dir.clone(), None).await;
        Node { db, dir, id, addr }
    }

    /// Trägt A in die Allowlist von B ein (A's lokale Geräte-ID = Label,
    /// A's TLS-Fingerprint = das eigentliche Credential).
    pub(super) async fn link(a: &Node, b: &Node) {
        let rows =
            a.db.query_all_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT device_id FROM device WHERE is_local = 1 LIMIT 1"
                    .to_owned(),
            ))
            .await
            .unwrap();
        let device_id: String = first(&rows);
        allow(&b.db, &device_id, &a.id.fingerprint, false).await;
    }

    /// Eine vollständige Sitzung `from` → `to` als Client (beide Richtungen)
    /// und liefert den Sitzungsbericht (angewandte Änderungen, Medien).
    pub(super) async fn session_report(
        from: &Node,
        to: &Node,
    ) -> SessionReport {
        let peer =
            HttpPeer::new(&from.id, &to.id.fingerprint, to.addr).unwrap();
        run_session(&peer, &from.db, &from.dir, &to.id.fingerprint)
            .await
            .unwrap()
    }

    /// Eine vollständige Sitzung `from` → `to` als Client (beide Richtungen).
    pub(super) async fn session(from: &Node, to: &Node) {
        let report = session_report(from, to).await;
        assert!(
            report.blocked.is_none(),
            "session blocked: {:?}",
            report.blocked
        );
    }

    /// Erster Wert der ersten Zeile (kleiner Helfer für COUNT/ID-Abfragen).
    pub(super) fn first<T: sea_orm::TryGetable>(rows: &[QueryResult]) -> T {
        rows.first().unwrap().try_get_by_index(0).unwrap()
    }

    /// Zahl der festgehaltenen Konflikte einer Knoten-DB.
    pub(super) async fn conflicts(db: &DatabaseConnection) -> i64 {
        let rows = db
            .query_all_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT COUNT(*) FROM conflict".to_owned(),
            ))
            .await
            .unwrap();
        first(&rows)
    }

    fn pattern_save(id: &str) -> PatternSave {
        PatternSave {
            id: id.to_string(),
            is_new: true,
            existed: false,
            name: Some("Muster".to_string()),
            designer: None,
            price: None,
            sizes: vec![],
            categories: vec![],
            notes: None,
            new_files: vec![],
            keep_paths: vec![],
            main_path: None,
            display_names: None,
            projects: vec![],
        }
    }

    /// A → B → C: Muster + Ordner + Zuordnung konvergieren über echten Transport.
    #[tokio::test]
    async fn three_nodes_converge_over_https() {
        let a = node().await;
        let b = node().await;
        let c = node().await;
        link(&a, &b).await;
        link(&b, &c).await;

        let folder =
            save_folder(&a.db, None, "pattern".into(), "Kinder".into(), None)
                .await
                .unwrap();
        apply_pattern(&a.db, pattern_save("pat1")).await.unwrap();
        move_entry(
            &a.db,
            "pattern".into(),
            "pat1".into(),
            Some(folder.id.clone()),
        )
        .await
        .unwrap();

        session(&a, &b).await;
        session(&b, &c).await;

        let pattern = Pattern::find_by_id("pat1".to_string())
            .one(&c.db)
            .await
            .unwrap()
            .expect("Muster auf C");
        assert_eq!(
            pattern.folder_id.as_deref(),
            Some(folder.id.as_str()),
            "Ordnerzuordnung auf C"
        );
        assert!(
            Folder::find_by_id(folder.id.clone())
                .one(&c.db)
                .await
                .unwrap()
                .is_some(),
            "Ordner auf C"
        );
        assert_eq!(conflicts(&c.db).await, 0);
    }

    /// A→B→C über echten Transport: Behält B eine Zeile lokal (belegter Ordner),
    /// darf die **abgelehnte** Grabstein-Version nicht in `row_version` wandern.
    /// Sonst reicht B das lebende Abbild samt Grabstein-Vektor an C weiter und C
    /// verwirft A's echten Grabstein als Dublette — der Ordner bliebe stehen.
    ///
    /// Abweichung von der Vorgabe: C kann den Grabstein auf P nur anwenden, wenn
    /// es **kein lebendes Kind** von P hält. Weil B beim Relay alles schickt,
    /// legt B sein lokales Kind vorher ab (wie im In-Process-Test
    /// `changes::deferred_tombstone_does_not_poison_the_relay`); B behält P.
    #[tokio::test]
    async fn relayed_live_folder_does_not_swallow_a_later_tombstone() {
        let a = node().await;
        let b = node().await;
        let c = node().await;
        link(&a, &b).await;
        link(&b, &c).await;
        link(&a, &c).await;

        // A legt Eltern-Ordner P an; B bekommt ihn (C bleibt bewusst frisch).
        let p =
            save_folder(&a.db, None, "pattern".into(), "Eltern".into(), None)
                .await
                .unwrap();
        session(&a, &b).await;

        // B hängt ein lokales Kind X unter P.
        let x = save_folder(
            &b.db,
            None,
            "pattern".into(),
            "Kind".into(),
            Some(p.id.clone()),
        )
        .await
        .unwrap();
        let b_vector_before = vector_of(&b.db, "folder", &p.id).await.unwrap();

        // A setzt den Grabstein auf den bei A leeren Ordner P.
        mark_deleted(&a.db, "folder", &p.id).await.unwrap();
        Folder::delete_by_id(p.id.clone())
            .exec(&a.db)
            .await
            .unwrap();

        // A→B: B verweigert (lokales Kind) → Konflikt, kein Vektor-Merge.
        session(&a, &b).await;
        assert!(
            Folder::find_by_id(p.id.clone())
                .one(&b.db)
                .await
                .unwrap()
                .is_some(),
            "B behält P"
        );
        assert!(
            Folder::find_by_id(x.id.clone())
                .one(&b.db)
                .await
                .unwrap()
                .is_some(),
            "B behält das lokale Kind X"
        );
        assert_eq!(conflicts(&b.db).await, 1, "Konflikt auf B");
        assert_eq!(
            vector_of(&b.db, "folder", &p.id).await.unwrap(),
            b_vector_before,
            "abgelehnter Grabstein nicht in den Zeilen-Vektor übernommen"
        );

        // B legt sein lokales Kind ab, damit C den echten Grabstein übernehmen
        // kann (siehe Doc-Kommentar). Danach trägt B P immer noch lebend.
        delete_folder(&b.db, x.id.clone()).await.unwrap();

        // B→C: B reicht sein lebendes P weiter (Vektor ohne A's Grabstein).
        session(&b, &c).await;
        assert!(
            Folder::find_by_id(p.id.clone())
                .one(&c.db)
                .await
                .unwrap()
                .is_some(),
            "C kennt P lebend (von B)"
        );

        // A→C: der echte Grabstein muss greifen.
        session(&a, &c).await;
        assert!(
            Folder::find_by_id(p.id.clone())
                .one(&c.db)
                .await
                .unwrap()
                .is_none(),
            "C wendet den echten Grabstein an"
        );
        assert!(
            Folder::find_by_id(p.id.clone())
                .one(&b.db)
                .await
                .unwrap()
                .is_some(),
            "B behält sein lokales P"
        );
    }

    /// Eltern- und Kind-Grabstein konvergieren — einmal im selben Batch und
    /// einmal in getrennten Sitzungen (Ergebnis jeweils identisch: beide weg).
    #[tokio::test]
    async fn parent_and_child_folder_delete_in_one_session_converges() {
        // Variante 1: beide Grabsteine liegen in **einer** Sitzung.
        let a = node().await;
        let b = node().await;
        link(&a, &b).await;

        let p =
            save_folder(&a.db, None, "pattern".into(), "Eltern".into(), None)
                .await
                .unwrap();
        let x = save_folder(
            &a.db,
            None,
            "pattern".into(),
            "Kind".into(),
            Some(p.id.clone()),
        )
        .await
        .unwrap();
        session(&a, &b).await;

        delete_folder(&a.db, x.id.clone()).await.unwrap();
        delete_folder(&a.db, p.id.clone()).await.unwrap();
        session(&a, &b).await;

        assert!(
            Folder::find_by_id(p.id.clone())
                .one(&b.db)
                .await
                .unwrap()
                .is_none(),
            "P weg (ein Batch)"
        );
        assert!(
            Folder::find_by_id(x.id.clone())
                .one(&b.db)
                .await
                .unwrap()
                .is_none(),
            "X weg (ein Batch)"
        );
        assert_eq!(conflicts(&b.db).await, 0);

        // Variante 2: dieselben zwei Grabsteine in getrennten Sitzungen.
        let d = node().await;
        let e = node().await;
        link(&d, &e).await;

        let p2 =
            save_folder(&d.db, None, "pattern".into(), "Eltern".into(), None)
                .await
                .unwrap();
        let x2 = save_folder(
            &d.db,
            None,
            "pattern".into(),
            "Kind".into(),
            Some(p2.id.clone()),
        )
        .await
        .unwrap();
        session(&d, &e).await;

        delete_folder(&d.db, x2.id.clone()).await.unwrap();
        session(&d, &e).await;
        assert!(
            Folder::find_by_id(x2.id.clone())
                .one(&e.db)
                .await
                .unwrap()
                .is_none(),
            "X weg (getrennt)"
        );
        assert!(
            Folder::find_by_id(p2.id.clone())
                .one(&e.db)
                .await
                .unwrap()
                .is_some(),
            "P lebt noch nach Kind-Grabstein"
        );

        delete_folder(&d.db, p2.id.clone()).await.unwrap();
        session(&d, &e).await;
        assert!(
            Folder::find_by_id(p2.id.clone())
                .one(&e.db)
                .await
                .unwrap()
                .is_none(),
            "P weg (getrennt)"
        );
        assert_eq!(conflicts(&e.db).await, 0);
    }
}

/// Drei- und Vier-Knoten-Szenarien über echten TLS-Transport, aufbauend auf dem
/// {@link three_node}-Harness. Prüft Konvergenz, Konflikt-Erhalt, Grabsteine und
/// den Medien-Abgleich der echten Engine (inkl. `knowledge`).
#[cfg(test)]
mod multi_node {
    use std::collections::{BTreeMap, HashSet};
    use std::path::Path;

    use super::three_node::{conflicts, link, node, session_report, Node};
    use super::*;
    use crate::dtos::fabric::{apply_fabric, FabricSave};
    use crate::dtos::folder::{delete_folder, move_entry, save_folder};
    use crate::dtos::knowledge::{
        attach_knowledge_files, delete_knowledge, save_knowledge, KnowledgeDTO,
        KnowledgeMetadata, NewKnowledgeFile,
    };
    use crate::dtos::pattern::{apply_pattern, PatternSave};
    use crate::dtos::person::{apply_person, PersonSave};
    use crate::dtos::project::{apply_project, ProjectSave};
    use crate::entities::file;
    use crate::entities::prelude::{
        Fabric, File, Folder, Knowledge, Pattern, Person, Project,
    };
    use crate::sync::session::SessionReport;
    use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

    /// Gültiges Minimal-PDF (Kopf + Trailer), wie im Rest der Suite.
    const PDF: &[u8] = b"%PDF-1.4\nknowledge fixture\n%%EOF";

    /// Vollständige Sitzung `from` → `to`; das Gate muss offen sein.
    async fn sync(from: &Node, to: &Node) -> SessionReport {
        let report = session_report(from, to).await;
        assert!(
            report.blocked.is_none(),
            "session blocked: {:?}",
            report.blocked
        );
        report
    }

    /// Legt eine gültige PDF-Anhangsdatei unter `dir/knowledge/<uuid>.pdf` an
    /// und liefert (absoluter Pfad, relativer Pfad).
    fn stage_pdf(dir: &Path) -> (String, String) {
        let stem = uuid::Uuid::new_v4().to_string();
        let relative = format!("knowledge/{stem}.pdf");
        let abs = dir.join(&relative);
        std::fs::create_dir_all(abs.parent().unwrap()).unwrap();
        std::fs::write(&abs, PDF).unwrap();
        (abs.to_string_lossy().into_owned(), relative)
    }

    fn attachment(abs: String) -> NewKnowledgeFile {
        NewKnowledgeFile {
            path: abs,
            preview_path: None,
            display_name: Some("Handbuch".into()),
        }
    }

    /// Anhang-Zeilen eines Wissen-Eintrags.
    async fn entry_files(
        db: &DatabaseConnection,
        entry: &str,
    ) -> Vec<file::Model> {
        File::find()
            .filter(file::Column::KnowledgeId.eq(entry))
            .all(db)
            .await
            .unwrap()
    }

    /// Kanonischer `row_meta.content_hash` einer Zeile (leer, wenn unbekannt).
    async fn meta_hash(
        db: &DatabaseConnection,
        entity: &str,
        uid: &str,
    ) -> String {
        let rows = db
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT content_hash FROM row_meta \
                 WHERE entity = ? AND row_uid = ?",
                [Value::from(entity), Value::from(uid)],
            ))
            .await
            .unwrap();
        rows.first()
            .map(|r| r.try_get_by_index::<String>(0).unwrap())
            .unwrap_or_default()
    }

    async fn has_knowledge(db: &DatabaseConnection, id: &str) -> bool {
        Knowledge::find_by_id(id.to_string())
            .one(db)
            .await
            .unwrap()
            .is_some()
    }

    async fn has_folder(db: &DatabaseConnection, id: &str) -> bool {
        Folder::find_by_id(id.to_string())
            .one(db)
            .await
            .unwrap()
            .is_some()
    }

    /// A → B → C: Wissen-Eintrag mit PDF-Anhang und Ordnerzuordnung konvergiert;
    /// Anhang-Zeile, Medium, Ordnerverknüpfung und kanonische Hashes stimmen.
    #[tokio::test]
    async fn knowledge_with_pdf_and_folder_converges_a_b_c() {
        let a = node().await;
        let b = node().await;
        let c = node().await;
        link(&a, &b).await;
        link(&b, &c).await;

        let folder = save_folder(
            &a.db,
            None,
            "knowledge".into(),
            "Handbücher".into(),
            None,
        )
        .await
        .unwrap();
        let (abs, rel) = stage_pdf(&a.dir);
        let saved = save_knowledge(
            &a.db,
            &a.dir,
            KnowledgeDTO {
                name: "Nähmaschine".into(),
                notes: Some("Anleitung".into()),
                folder_id: Some(folder.id.clone()),
                new_files: vec![attachment(abs)],
                ..Default::default()
            },
        )
        .await
        .unwrap();

        sync(&a, &b).await;
        sync(&b, &c).await;

        let entry = Knowledge::find_by_id(saved.id.clone())
            .one(&c.db)
            .await
            .unwrap()
            .expect("Eintrag auf C");
        assert_eq!(
            entry.folder_id.as_deref(),
            Some(folder.id.as_str()),
            "Ordnerzuordnung auf C"
        );
        assert!(has_folder(&c.db, &folder.id).await, "Ordner auf C");

        let files = entry_files(&c.db, &saved.id).await;
        assert_eq!(files.len(), 1, "genau eine Anhang-Zeile auf C");
        assert_eq!(
            files[0].knowledge_id.as_deref(),
            Some(saved.id.as_str()),
            "Anhang gehört zum Eintrag"
        );
        assert_eq!(files[0].path, rel, "file.path auf C");
        assert_eq!(
            std::fs::read(c.dir.join(&rel)).unwrap(),
            PDF,
            "Medium auf C"
        );

        // Identische kanonische Hashes auf allen drei Knoten.
        for (db, tag) in [(&a.db, "A"), (&b.db, "B"), (&c.db, "C")] {
            assert_eq!(
                meta_hash(db, "knowledge", &saved.id).await,
                meta_hash(&a.db, "knowledge", &saved.id).await,
                "Wissens-Hash auf {tag}"
            );
            assert_eq!(
                meta_hash(db, "file", &files[0].id).await,
                meta_hash(&a.db, "file", &files[0].id).await,
                "Anhang-Hash auf {tag}"
            );
            assert_eq!(
                meta_hash(db, "folder", &folder.id).await,
                meta_hash(&a.db, "folder", &folder.id).await,
                "Ordner-Hash auf {tag}"
            );
            assert_eq!(conflicts(db).await, 0, "kein Konflikt auf {tag}");
        }
    }

    /// Gemischte Entitäten über ein volles Mesh (A↔B, A↔C, B↔C): alle Knoten
    /// konvergieren ohne Konflikt, eine zweite Runde ist idempotent (0 neu).
    #[tokio::test]
    async fn full_mesh_mixed_entities_converge_and_are_idempotent() {
        let a = node().await;
        let b = node().await;
        let c = node().await;
        for (from, to) in [(&a, &b), (&b, &a), (&a, &c), (&c, &a)] {
            link(from, to).await;
        }
        link(&b, &c).await;
        link(&c, &b).await;

        // A: Stoff + Ordner (Zuordnung).
        let folder = save_folder(
            &a.db,
            None,
            "fabric".into(),
            "Sommerstoffe".into(),
            None,
        )
        .await
        .unwrap();
        apply_fabric(
            &a.db,
            FabricSave {
                id: "fab1".into(),
                is_new: true,
                name: Some("Leinen".into()),
                length: Some(2.0),
                width: None,
                costs: None,
                total_costs: None,
                producer: None,
                kind_of_fabric_id: None,
                date_of_purchase: None,
                hidden: false,
                new_photo: None,
                preview: None,
                projects: vec![],
            },
        )
        .await
        .unwrap();
        move_entry(
            &a.db,
            "fabric".into(),
            "fab1".into(),
            Some(folder.id.clone()),
        )
        .await
        .unwrap();

        // B: Projekt + Person.
        apply_project(
            &b.db,
            ProjectSave {
                id: "proj1".into(),
                is_new: true,
                existed: false,
                name: "Sommerkleid".into(),
                size: None,
                notes: None,
                person_id: None,
                new_photos: vec![],
                keep_photos: vec![],
                fabrics: vec![],
                patterns: vec![],
            },
        )
        .await
        .unwrap();
        apply_person(
            &b.db,
            PersonSave {
                id: "per1".into(),
                is_new: true,
                name: Some("Anna".into()),
                notes: None,
                measurements: BTreeMap::new(),
                new_photo: None,
                preview: None,
                keep_photo: false,
            },
        )
        .await
        .unwrap();

        // C: Schnittmuster + Wissen.
        apply_pattern(&c.db, pattern_save("pat1")).await.unwrap();
        let entry = save_knowledge(
            &c.db,
            &c.dir,
            KnowledgeDTO {
                name: "Tipps".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();

        let mesh = [(&a, &b), (&b, &a), (&a, &c), (&c, &a), (&b, &c), (&c, &b)];
        let mut last = usize::MAX;
        for _ in 0..4 {
            let mut applied = 0usize;
            for (from, to) in mesh {
                applied += sync(from, to).await.applied;
            }
            last = applied;
            if applied == 0 {
                break;
            }
        }
        assert_eq!(last, 0, "Mesh konvergiert und ist in der Folgerunde leer");

        for (db, tag) in [(&a.db, "A"), (&b.db, "B"), (&c.db, "C")] {
            assert!(
                Fabric::find_by_id("fab1".to_string())
                    .one(db)
                    .await
                    .unwrap()
                    .is_some(),
                "Stoff auf {tag}"
            );
            assert!(
                Project::find_by_id("proj1".to_string())
                    .one(db)
                    .await
                    .unwrap()
                    .is_some(),
                "Projekt auf {tag}"
            );
            assert!(
                Person::find_by_id("per1".to_string())
                    .one(db)
                    .await
                    .unwrap()
                    .is_some(),
                "Person auf {tag}"
            );
            assert!(
                Pattern::find_by_id("pat1".to_string())
                    .one(db)
                    .await
                    .unwrap()
                    .is_some(),
                "Muster auf {tag}"
            );
            assert!(has_knowledge(db, &entry.id).await, "Wissen auf {tag}");
            assert!(has_folder(db, &folder.id).await, "Ordner auf {tag}");
            assert_eq!(conflicts(db).await, 0, "kein Konflikt auf {tag}");
        }

        // Ordnerzuordnung des Stoffes überall gleich.
        let fabric = Fabric::find_by_id("fab1".to_string())
            .one(&c.db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(fabric.folder_id.as_deref(), Some(folder.id.as_str()));
        assert_eq!(
            meta_hash(&c.db, "fabric", "fab1").await,
            meta_hash(&a.db, "fabric", "fab1").await
        );
        assert_eq!(
            meta_hash(&c.db, "knowledge", &entry.id).await,
            meta_hash(&a.db, "knowledge", &entry.id).await
        );
    }

    /// Unabhängige Anhänge auf A und B am selben Elternteil: beide überleben
    /// A↔B, kein Verlust, kein Konflikt, Medien auf beiden Seiten.
    #[tokio::test]
    async fn concurrent_independent_attachments_merge_without_conflict() {
        let a = node().await;
        let b = node().await;
        link(&a, &b).await;
        link(&b, &a).await;

        let (abs0, _) = stage_pdf(&a.dir);
        let entry = save_knowledge(
            &a.db,
            &a.dir,
            KnowledgeDTO {
                name: "Sammlung".into(),
                new_files: vec![attachment(abs0)],
                ..Default::default()
            },
        )
        .await
        .unwrap();
        sync(&a, &b).await;
        assert_eq!(entry_files(&b.db, &entry.id).await.len(), 1);

        let (abs_a, rel_a) = stage_pdf(&a.dir);
        attach_knowledge_files(
            &a.db,
            &a.dir,
            &entry.id,
            vec![attachment(abs_a)],
        )
        .await
        .unwrap();
        let (abs_b, rel_b) = stage_pdf(&b.dir);
        attach_knowledge_files(
            &b.db,
            &b.dir,
            &entry.id,
            vec![attachment(abs_b)],
        )
        .await
        .unwrap();

        sync(&a, &b).await;
        sync(&b, &a).await;

        for (db, dir, tag) in [(&a.db, &a.dir, "A"), (&b.db, &b.dir, "B")] {
            assert!(has_knowledge(db, &entry.id).await, "Eltern auf {tag}");
            let files = entry_files(db, &entry.id).await;
            assert_eq!(files.len(), 3, "drei Anhänge auf {tag}");
            let paths: HashSet<&str> =
                files.iter().map(|f| f.path.as_str()).collect();
            assert!(paths.contains(rel_a.as_str()), "A-Anhang auf {tag}");
            assert!(paths.contains(rel_b.as_str()), "B-Anhang auf {tag}");
            for rel in [&rel_a, &rel_b] {
                assert_eq!(
                    std::fs::read(dir.join(rel)).unwrap(),
                    PDF,
                    "Medium {rel} auf {tag}"
                );
            }
            assert_eq!(conflicts(db).await, 0, "kein Konflikt auf {tag}");
        }
    }

    /// B hängt an, während A den Elternteil löscht: B hält genau einen Konflikt
    /// und den lebenden Eintrag. Reproduziert die dokumentierte #42-Grenze
    /// (Wasserzeichen) und belegt, dass sie sich nicht verschlechtert hat.
    #[tokio::test]
    async fn parent_delete_vs_child_attachment_keeps_conflict_and_documents_42()
    {
        let a = node().await;
        let b = node().await;
        let c = node().await;
        link(&a, &b).await;
        link(&b, &c).await;
        link(&a, &c).await;

        let (abs0, _) = stage_pdf(&a.dir);
        let entry = save_knowledge(
            &a.db,
            &a.dir,
            KnowledgeDTO {
                name: "Handbuch".into(),
                new_files: vec![attachment(abs0)],
                ..Default::default()
            },
        )
        .await
        .unwrap();
        sync(&a, &b).await; // B kennt den Eintrag (A1)

        // B hängt eine eigene Datei an (lebendes Kind).
        let (abs_b, rel_b) = stage_pdf(&b.dir);
        attach_knowledge_files(
            &b.db,
            &b.dir,
            &entry.id,
            vec![attachment(abs_b)],
        )
        .await
        .unwrap();

        // A löscht den Elternteil (A2) und erstellt ein unabhängiges Objekt (A3).
        delete_knowledge(&a.db, entry.id.clone()).await.unwrap();
        save_folder(&a.db, None, "fabric".into(), "Unabhängig".into(), None)
            .await
            .unwrap();

        // A→B: der Grabstein wird wegen des lebenden Kindes abgewiesen.
        sync(&a, &b).await;
        assert!(
            has_knowledge(&b.db, &entry.id).await,
            "B behält den lebenden Eintrag"
        );
        assert_eq!(conflicts(&b.db).await, 1, "genau ein erhaltener Konflikt");
        assert_eq!(
            std::fs::read(b.dir.join(&rel_b)).unwrap(),
            PDF,
            "Anhang auf B unversehrt"
        );

        // B→C reicht den lebenden Eintrag samt Anhang und A3 weiter; A→C kann den
        // älteren Grabstein (A2) hinter dem globalen A-Wasserzeichen (A3) nicht
        // mehr anwenden. Das ist die dokumentierte #42-Grenze — kein Datenverlust.
        sync(&b, &c).await;
        sync(&a, &c).await;

        assert!(!has_knowledge(&a.db, &entry.id).await, "A: Grabstein lokal");
        assert!(
            has_knowledge(&b.db, &entry.id).await,
            "B: lebend + Konflikt"
        );
        // A bekommt B's lebenden Anhang zurück, kann ihn aber nicht an den
        // gelöschten Elternteil hängen → als Konflikt festgehalten (kein Verlust).
        assert_eq!(conflicts(&a.db).await, 1, "A: fremdes Kind als Konflikt");
        assert_eq!(conflicts(&c.db).await, 0, "kein Scheinkonflikt auf C");
        assert_eq!(
            std::fs::read(c.dir.join(&rel_b)).unwrap(),
            PDF,
            "kein Medienverlust auf C"
        );
        // Bekannte Grenze: C behält den Eintrag, weil A's Grabstein (A2) durch
        // C's A3-Wasserzeichen dauerhaft übersprungen wird. Wird diese Zusicherung
        // rot, hat sich genau dieses Verhalten geändert (nicht automatisch besser).
        assert!(
            has_knowledge(&c.db, &entry.id).await,
            "C behält den Eintrag (dokumentierte #42-Wasserzeichen-Grenze)"
        );
    }

    /// Metadaten vorhanden, Medium fehlt lokal: die nächste Sitzung holt genau
    /// das fehlende Medium, danach ist alles sauber (`pendingMedia` = 0).
    #[tokio::test]
    async fn missing_media_is_completed_by_a_later_session_then_clean() {
        let a = node().await;
        let b = node().await;
        link(&a, &b).await;
        link(&b, &a).await;

        let (abs0, rel) = stage_pdf(&a.dir);
        save_knowledge(
            &a.db,
            &a.dir,
            KnowledgeDTO {
                name: "Handbuch".into(),
                new_files: vec![attachment(abs0)],
                ..Default::default()
            },
        )
        .await
        .unwrap();

        let first = sync(&a, &b).await;
        assert!(b.dir.join(&rel).is_file(), "Medium auf B");
        assert_eq!(first.pending_media, 0);

        // Metadaten bleiben, aber die Datei fehlt lokal auf B.
        std::fs::remove_file(b.dir.join(&rel)).unwrap();

        let second = sync(&b, &a).await;
        assert_eq!(second.downloaded, 1, "genau das fehlende Medium geholt");
        assert_eq!(second.pending_media, 0);
        assert_eq!(std::fs::read(b.dir.join(&rel)).unwrap(), PDF);

        let third = sync(&b, &a).await;
        assert_eq!(third.downloaded, 0);
        assert_eq!(third.applied, 0);
        assert_eq!(third.pending_media, 0);
    }

    /// Grabsteine eines Wissens-Eintrags und eines Ordners propagieren A→B→C;
    /// ein Wiederanlegen auf C (Upsert) aufersteht ohne Scheinkonflikt.
    #[tokio::test]
    async fn tombstones_propagate_and_recreation_does_not_conflict() {
        let a = node().await;
        let b = node().await;
        let c = node().await;
        link(&a, &b).await;
        link(&b, &c).await;
        link(&c, &a).await;
        link(&c, &b).await;

        let (abs0, _) = stage_pdf(&a.dir);
        let entry = save_knowledge(
            &a.db,
            &a.dir,
            KnowledgeDTO {
                name: "Alt".into(),
                new_files: vec![attachment(abs0)],
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let folder =
            save_folder(&a.db, None, "knowledge".into(), "Ordner".into(), None)
                .await
                .unwrap();

        sync(&a, &b).await;
        sync(&b, &c).await;
        assert!(has_knowledge(&c.db, &entry.id).await, "Eintrag auf C");
        assert!(has_folder(&c.db, &folder.id).await, "Ordner auf C");

        delete_knowledge(&a.db, entry.id.clone()).await.unwrap();
        delete_folder(&a.db, folder.id.clone()).await.unwrap();
        sync(&a, &b).await;
        sync(&b, &c).await;

        for (db, tag) in [(&b.db, "B"), (&c.db, "C")] {
            assert!(
                !has_knowledge(db, &entry.id).await,
                "Eintrag weg auf {tag}"
            );
            assert!(
                entry_files(db, &entry.id).await.is_empty(),
                "Anhänge weg auf {tag}"
            );
            assert!(!has_folder(db, &folder.id).await, "Ordner weg auf {tag}");
            assert_eq!(conflicts(db).await, 0, "keine Konflikte auf {tag}");
        }

        // Wiederanlegen auf C unter derselben ID (Upsert hebt den Grabstein auf).
        let resurrected = save_folder(
            &c.db,
            Some(folder.id.clone()),
            "knowledge".into(),
            "Ordner neu".into(),
            None,
        )
        .await
        .unwrap();
        assert_eq!(resurrected.id, folder.id);

        sync(&c, &a).await;
        sync(&c, &b).await;
        sync(&a, &b).await; // weitere Runde

        for (db, tag) in [(&a.db, "A"), (&b.db, "B"), (&c.db, "C")] {
            let folder_row = Folder::find_by_id(folder.id.clone())
                .one(db)
                .await
                .unwrap()
                .unwrap_or_else(|| panic!("Ordner wieder lebendig auf {tag}"));
            assert_eq!(folder_row.name, "Ordner neu");
            assert_eq!(conflicts(db).await, 0, "keine Auferstehung auf {tag}");
        }
    }

    /// Vier Knoten im Relais A→B→C→D; danach eine parallele Bearbeitung auf A
    /// und D. Die Engine löst deterministisch auf (lokal bleibt Arbeitsstand,
    /// Konflikt wird festgehalten) und bleibt in der Folgerunde stabil.
    #[tokio::test]
    async fn four_node_relay_and_concurrent_edit_resolve_deterministically() {
        let a = node().await;
        let b = node().await;
        let c = node().await;
        let d = node().await;
        link(&a, &b).await;
        link(&b, &c).await;
        link(&c, &d).await;
        link(&a, &d).await;
        link(&d, &a).await;

        let (abs0, rel) = stage_pdf(&a.dir);
        let entry = save_knowledge(
            &a.db,
            &a.dir,
            KnowledgeDTO {
                name: "Relais".into(),
                notes: Some("Start".into()),
                new_files: vec![attachment(abs0)],
                ..Default::default()
            },
        )
        .await
        .unwrap();

        sync(&a, &b).await;
        sync(&b, &c).await;
        sync(&c, &d).await;
        assert!(
            has_knowledge(&d.db, &entry.id).await,
            "Eintrag erreicht D über das Relais"
        );
        assert_eq!(
            std::fs::read(d.dir.join(&rel)).unwrap(),
            PDF,
            "Medium über das Relais auf D"
        );

        // Parallele Bearbeitung von A und D aus identischem Stand (kein Sync).
        edit_notes(&a.db, &a.dir, &entry.id, "Von A").await;
        edit_notes(&d.db, &d.dir, &entry.id, "Von D").await;

        for _ in 0..2 {
            sync(&a, &d).await;
            sync(&d, &a).await;
        }

        assert_eq!(
            notes_of(&a.db, &entry.id).await.as_deref(),
            Some("Von A"),
            "A behält lokalen Arbeitsstand"
        );
        assert_eq!(
            notes_of(&d.db, &entry.id).await.as_deref(),
            Some("Von D"),
            "D behält lokalen Arbeitsstand"
        );
        assert_eq!(conflicts(&a.db).await, 1, "ein Konflikt auf A");
        assert_eq!(conflicts(&d.db).await, 1, "ein Konflikt auf D");
    }

    async fn edit_notes(
        db: &DatabaseConnection,
        dir: &Path,
        id: &str,
        notes: &str,
    ) {
        save_knowledge(
            db,
            dir,
            KnowledgeDTO {
                id: id.to_string(),
                name: "Relais".into(),
                notes: Some(notes.to_string()),
                base_metadata: Some(KnowledgeMetadata {
                    name: "Relais".into(),
                    notes: Some("Start".into()),
                }),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    }

    async fn notes_of(db: &DatabaseConnection, id: &str) -> Option<String> {
        Knowledge::find_by_id(id.to_string())
            .one(db)
            .await
            .unwrap()
            .and_then(|k| k.notes)
    }

    fn pattern_save(id: &str) -> PatternSave {
        PatternSave {
            id: id.to_string(),
            is_new: true,
            existed: false,
            name: Some("Muster".into()),
            designer: None,
            price: None,
            sizes: vec![],
            categories: vec![],
            notes: None,
            new_files: vec![],
            keep_paths: vec![],
            main_path: None,
            display_names: None,
            projects: vec![],
        }
    }
}
