//! Transport: HTTPS über TLS (Option B).
//!
//! Server: `axum`-Routen über `tokio-rustls`/`hyper-util` (`/sync/digest`,
//! `/sync/changes`, `/pair`, `/media/{*path}`). Client: `reqwest` mit dem
//! gepinnten TLS-Config. Setzt die transportneutrale Sitzung aus {@link session}
//! um; `pair_handler` nimmt eine Gegenstelle in die Allowlist auf.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::body::Bytes;
use axum::extract::{Path as UrlPath, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as AutoBuilder;
use hyper_util::service::TowerToHyperService;
use sea_orm::{
    ConnectionTrait, DatabaseConnection, DbBackend, Statement, Value,
};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

use crate::error::MyError;
use crate::sync::media::store_media;
use crate::sync::session::{
    changes_reply, digest_reply, ChangesRequest, ChangesResponse,
    DigestRequest, DigestResponse, Peer,
};
use crate::sync::{local_device_id, pairing, sha256_hex, tls};

const SHA_HEADER: &str = "x-media-sha256";
const CONTENT_TYPE: &str = "content-type";
const JSON: &str = "application/json";

/// Gemeinsamer Server-Zustand (Sync + Kopplung).
pub struct ServerState {
    pub db: DatabaseConnection,
    pub dir: PathBuf,
    /// Eigener Fingerprint (für die SAS beim Koppeln).
    pub fingerprint: String,
    /// Einmal-Token des aktuell laufenden Kopplungs-Vorgangs.
    pub pairing_token: Arc<Mutex<Option<String>>>,
}

/// Serviert die Sync-API über TLS, bis der Prozess endet.
pub async fn serve_tls(
    listener: TcpListener,
    tls: Arc<rustls::ServerConfig>,
    state: Arc<ServerState>,
) -> Result<(), MyError> {
    let app = Router::new()
        .route("/sync/digest", post(digest_handler))
        .route("/sync/changes", post(changes_handler))
        .route("/pair", post(pair_handler))
        .route("/media/{*path}", get(get_media).put(put_media))
        .with_state(state);

    let acceptor = TlsAcceptor::from(tls);
    loop {
        let (stream, _peer) = listener.accept().await?;
        let acceptor = acceptor.clone();
        let app = app.clone();
        tokio::spawn(async move {
            match acceptor.accept(stream).await {
                Ok(tls_stream) => {
                    let io = TokioIo::new(tls_stream);
                    let svc = TowerToHyperService::new(app);
                    let _ = AutoBuilder::new(TokioExecutor::new())
                        .serve_connection_with_upgrades(io, svc)
                        .await;
                }
                Err(e) => log::warn!("tls accept failed: {e}"),
            }
        });
    }
}

async fn digest_handler(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<DigestRequest>,
) -> Json<DigestResponse> {
    Json(digest_reply(&state.db, req).await)
}

async fn changes_handler(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<ChangesRequest>,
) -> Json<ChangesResponse> {
    Json(changes_reply(&state.db, &state.dir, req).await)
}

/// Body einer Kopplungs-Anfrage (vom scannenden Gerät).
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairRequest {
    pub token: String,
    pub device_id: String,
    pub fingerprint: String,
    pub name: Option<String>,
}

/// Antwort auf eine Kopplungs-Anfrage (Identity des Anzeigenden + SAS).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairResponse {
    pub device_id: String,
    pub fingerprint: String,
    pub sas: String,
    pub error: Option<String>,
}

impl PairResponse {
    fn error(state: &ServerState, message: String) -> Self {
        Self {
            device_id: String::new(),
            fingerprint: state.fingerprint.clone(),
            sas: String::new(),
            error: Some(message),
        }
    }
}

async fn pair_handler(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<PairRequest>,
) -> Json<PairResponse> {
    let valid = {
        let guard = state.pairing_token.lock().unwrap();
        guard.as_deref() == Some(req.token.as_str())
    };
    if !valid {
        return Json(PairResponse::error(
            &state,
            "ungültiges oder abgelaufenes Token".into(),
        ));
    }

    // Gegenstelle in die Allowlist aufnehmen (Upsert).
    let name_value = match &req.name {
        Some(n) => Value::from(n.as_str()),
        None => Value::String(None),
    };
    let result = state
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO device \
               (device_id, name, public_key, is_local, local_seq, revoked) \
             VALUES (?, ?, ?, 0, 0, 0) \
             ON CONFLICT(device_id) DO UPDATE SET \
               name = excluded.name, public_key = excluded.public_key",
            [
                Value::from(req.device_id.as_str()),
                name_value,
                Value::from(req.fingerprint.as_str()),
            ],
        ))
        .await;
    if let Err(e) = result {
        return Json(PairResponse::error(&state, format!("device: {e}")));
    }

    // Token ist einmalig.
    *state.pairing_token.lock().unwrap() = None;

    let our_id = local_device_id(&state.db).await.unwrap_or_default();
    Json(PairResponse {
        device_id: our_id,
        fingerprint: state.fingerprint.clone(),
        sas: pairing::sas(&state.fingerprint, &req.fingerprint),
        error: None,
    })
}

async fn get_media(
    State(state): State<Arc<ServerState>>,
    UrlPath(path): UrlPath<String>,
) -> Result<(HeaderMap, Vec<u8>), StatusCode> {
    let full = state.dir.join(&path);
    if !full.is_file() {
        return Err(StatusCode::NOT_FOUND);
    }
    let bytes =
        std::fs::read(&full).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let value = HeaderValue::from_str(&sha256_hex(&bytes))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut headers = HeaderMap::new();
    headers.insert(SHA_HEADER, value);
    Ok((headers, bytes))
}

async fn put_media(
    State(state): State<Arc<ServerState>>,
    UrlPath(path): UrlPath<String>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let Some(sha) = headers.get(SHA_HEADER).and_then(|v| v.to_str().ok())
    else {
        return StatusCode::BAD_REQUEST;
    };
    match store_media(&state.dir, &path, &body, sha) {
        Ok(()) => StatusCode::NO_CONTENT,
        Err(e) => {
            log::warn!("put_media rejected: {e}");
            StatusCode::BAD_REQUEST
        }
    }
}

/// Ein Peer über HTTPS, der nur das gepinnte Zertifikat akzeptiert.
pub struct HttpPeer {
    client: reqwest::Client,
    base: String,
}

impl HttpPeer {
    pub fn new(
        pinned_fingerprint: &str,
        addr: SocketAddr,
    ) -> Result<Self, MyError> {
        let config = tls::client_config(pinned_fingerprint)?;
        let client = reqwest::Client::builder()
            .use_preconfigured_tls((*config).clone())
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
    ) -> Result<PairResponse, MyError> {
        let body = serde_json::to_vec(&serde_json::json!({
            "token": token,
            "deviceId": device_id,
            "fingerprint": fingerprint,
            "name": name,
        }))
        .map_err(|e| MyError::Validation(e.to_string()))?;
        let resp = self
            .client
            .post(format!("{}/pair", self.base))
            .header(CONTENT_TYPE, JSON)
            .body(body)
            .send()
            .await
            .map_err(|e| MyError::Validation(format!("http: {e}")))?;
        decode(resp).await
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
            .map_err(|e| MyError::Validation(format!("http: {e}")))?;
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
            .map_err(|e| MyError::Validation(format!("http: {e}")))?;
        decode(resp).await
    }

    async fn get_media(
        &self,
        relative: &str,
    ) -> Result<Option<(String, Vec<u8>)>, MyError> {
        let resp = self
            .client
            .get(format!("{}/media/{relative}", self.base))
            .send()
            .await
            .map_err(|e| MyError::Validation(format!("http: {e}")))?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let sha = resp
            .headers()
            .get(SHA_HEADER)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| MyError::Validation(format!("http body: {e}")))?;
        Ok(sha.map(|sha| (sha, bytes.to_vec())))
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
            .map_err(|e| MyError::Validation(format!("http: {e}")))?;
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
    use crate::sync::session::run_session;
    use migration::MigratorTrait;
    use sea_orm::{ConnectOptions, Database, EntityTrait};
    use std::path::PathBuf;

    async fn setup() -> DatabaseConnection {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        migration::Migrator::up(&db, None).await.unwrap();
        crate::database::ensure_local_device(&db).await.unwrap();
        db
    }

    fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("it-http-{tag}-{}", uuid::Uuid::new_v4()))
    }

    fn server_state(
        db: DatabaseConnection,
        dir: PathBuf,
        fingerprint: String,
    ) -> Arc<ServerState> {
        Arc::new(ServerState {
            db,
            dir,
            fingerprint,
            pairing_token: Arc::new(Mutex::new(None)),
        })
    }

    /// Echte Sitzung über HTTPS (TLS + Pinning) auf einem Socket.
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

        let server_id = identity::load_or_create(&temp_dir("id")).unwrap();
        let tls_config = tls::server_config(&server_id).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let state = server_state(
            server_db,
            sdir.clone(),
            server_id.fingerprint.clone(),
        );
        tokio::spawn(serve_tls(listener, tls_config, state));

        let peer = HttpPeer::new(&server_id.fingerprint, addr).unwrap();
        let report = run_session(&peer, &client_db, &cdir).await.unwrap();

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

    /// Kopplung über HTTPS: Token wird geprüft, die Gegenstelle landet in `device`.
    #[tokio::test]
    async fn pairing_adds_the_peer_to_the_allowlist() {
        let server_db = setup().await;
        let server_id = identity::load_or_create(&temp_dir("id")).unwrap();
        let tls_config = tls::server_config(&server_id).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let token = pairing::new_token();
        let state = server_state(
            server_db.clone(),
            temp_dir("server"),
            server_id.fingerprint.clone(),
        );
        *state.pairing_token.lock().unwrap() = Some(token.clone());
        tokio::spawn(serve_tls(listener, tls_config, state));

        let peer = HttpPeer::new(&server_id.fingerprint, addr).unwrap();
        let response = peer
            .pair(&token, "peer-device", "peer-fingerprint", Some("Handy"))
            .await
            .unwrap();
        assert!(response.error.is_none(), "{:?}", response.error);
        assert_eq!(response.fingerprint, server_id.fingerprint);
        assert_eq!(
            response.sas,
            pairing::sas(&server_id.fingerprint, "peer-fingerprint")
        );

        // Peer ist in der Allowlist des Servers.
        let rows = server_db
            .query_all_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT name FROM device WHERE device_id = 'peer-device'"
                    .to_owned(),
            ))
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
    }
}
