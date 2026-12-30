//! Transport: Sync-Sitzung (Option B, transportneutral).
//!
//! Zwei Schritte pro Sitzung, über eine `Peer`-Abstraktion (in-process oder
//! HTTPS): `digest` tauscht Versionen + Vektor-Sicht (inkl. Gate), `send_changes`
//! überträgt die Change-Sets in beide Richtungen. Danach werden fehlende Medien
//! in beide Richtungen abgeglichen (Hash-gesichert).
//!
//! Spezifikation: `.opencode/DESIGN-sync-optionB.md` (Transport-Abschnitt).

use std::collections::BTreeMap;
use std::path::Path;

use sea_orm::{
    ConnectionTrait, DatabaseConnection, DbBackend, Statement, Value,
};
use serde::{Deserialize, Serialize};

use crate::error::MyError;
use crate::sync::changes::{apply_changes, device_seen, to_send, Change};
use crate::sync::media::{
    is_managed_media_path, missing_media, pending_media_count,
    referenced_media, referenced_media_set, safe_media_path, store_media,
};
use crate::sync::{
    local_device_address, local_device_id, local_device_labels, sha256_hex,
};

/// Protokoll-Version; weicht sie ab, wird nicht synchronisiert.
pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DigestRequest {
    pub device_id: String,
    pub app_version: String,
    pub migration_version: Option<String>,
    pub protocol_version: u32,
    pub vector: BTreeMap<String, i64>,
    /// Anzeige-Labels des Absenders (ältere Peers senden sie nicht).
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
    /// Eigene erreichbare Adresse (`ip:port`) des Absenders, damit auch der
    /// Anzeigende später zurück synchronisieren kann.
    #[serde(default)]
    pub addr: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DigestResponse {
    pub device_id: String,
    pub app_version: String,
    pub migration_version: Option<String>,
    pub protocol_version: u32,
    pub vector: BTreeMap<String, i64>,
    pub error: Option<String>,
    /// Anzeige-Labels des Antwortenden.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
    /// Erreichbare Adresse (`ip:port`) des Antwortenden.
    #[serde(default)]
    pub addr: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangesRequest {
    pub device_id: String,
    pub protocol_version: u32,
    pub vector: BTreeMap<String, i64>,
    pub changes: Vec<Change>,
    pub media_wanted: Vec<String>,
    /// Migrationsstand des Absenders (ältere Peers senden ihn nicht).
    #[serde(default)]
    pub migration_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangesResponse {
    pub device_id: String,
    pub protocol_version: u32,
    pub changes: Vec<Change>,
    pub media_wanted: Vec<String>,
    pub error: Option<String>,
    /// Zahl der tatsächlich angewandten Änderungen (0 bei Fehler/Protokoll).
    #[serde(default)]
    pub applied: usize,
}

/// Ergebnis einer Sitzung.
#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionReport {
    /// Gesetzt, wenn abgebrochen wurde (Migrations-/Protokoll-Gate).
    pub blocked: Option<String>,
    pub sent: usize,
    pub applied: usize,
    pub downloaded: usize,
    pub uploaded: usize,
    /// Referenced media still missing locally after the transfers.
    pub pending_media: usize,
}

impl SessionReport {
    pub(crate) fn data_changed(&self) -> bool {
        self.applied > 0 || self.downloaded > 0
    }
}

/// Die Gegenstelle — in-process oder über HTTPS.
#[allow(async_fn_in_trait)]
pub trait Peer {
    async fn digest(
        &self,
        req: DigestRequest,
    ) -> Result<DigestResponse, MyError>;
    async fn send_changes(
        &self,
        req: ChangesRequest,
    ) -> Result<ChangesResponse, MyError>;
    /// Liefert `(sha256, bytes)` einer Datei, oder `None`, wenn der Peer sie nicht hat.
    async fn get_media(
        &self,
        relative: &str,
    ) -> Result<Option<(String, Vec<u8>)>, MyError>;
    async fn put_media(
        &self,
        relative: &str,
        sha256: &str,
        bytes: &[u8],
    ) -> Result<(), MyError>;
}

/// Letzte angewandte Migration (Bezugsgröße für das Gate).
pub async fn local_migration<C: ConnectionTrait>(
    db: &C,
) -> Result<Option<String>, MyError> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT version FROM seaql_migrations ORDER BY version DESC LIMIT 1"
                .to_owned(),
        ))
        .await?;
    Ok(rows
        .into_iter()
        .next()
        .map(|r| r.try_get_by_index::<String>(0))
        .transpose()?)
}

fn gate(
    local_migration: Option<&str>,
    peer_protocol: u32,
    peer_migration: Option<&str>,
) -> Option<String> {
    if peer_protocol != PROTOCOL_VERSION {
        return Some(format!(
            "Protokoll-Version passt nicht ({peer_protocol} statt {PROTOCOL_VERSION})."
        ));
    }
    if peer_migration != local_migration {
        return Some(
            "Migrationsstand passt nicht — bitte beide Geräte aktualisieren."
                .to_string(),
        );
    }
    None
}

/// Frischt Name/Plattform einer gekoppelten Peer-Zeile auf.
///
/// Rein kosmetisch (Anzeigename): ein bekannter Name bleibt erhalten, die
/// Plattform wird mit dem gemeldeten Wert aufgefrischt. Unbekannte Geräte
/// bleiben unberührt.
async fn update_peer_labels(
    db: &DatabaseConnection,
    device_id: &str,
    name: Option<&str>,
    platform: Option<&str>,
) -> Result<(), MyError> {
    if name.is_none() && platform.is_none() {
        return Ok(());
    }
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "UPDATE device SET name = COALESCE(name, ?), \
           platform = COALESCE(?, platform) \
         WHERE device_id = ? AND is_local = 0",
        [
            name.map_or(Value::String(None), Value::from),
            platform.map_or(Value::String(None), Value::from),
            Value::from(device_id),
        ],
    ))
    .await?;
    Ok(())
}

/// Server-Antwort für `digest`: Versionen + eigene Vektor-Sicht, mit Gate.
///
/// `peer_device_id` ist die per TLS/Allowlist bestätigte Identität des Anrufers
/// (nicht die selbst behauptete `req.device_id` des Bodys).
pub async fn digest_reply(
    db: &DatabaseConnection,
    req: DigestRequest,
    peer_device_id: &str,
) -> DigestResponse {
    let local = local_migration(db).await.ok().flatten();
    let error = gate(
        local.as_deref(),
        req.protocol_version,
        req.migration_version.as_deref(),
    );
    // Anzeigename/-plattform des Anrufers in seine Peer-Zeile (rein kosmetisch).
    if let Err(e) = update_peer_labels(
        db,
        peer_device_id,
        req.name.as_deref(),
        req.platform.as_deref(),
    )
    .await
    {
        log::warn!("digest: peer labels not updated: {e}");
    }
    let (name, platform) = local_device_labels(db).await.unwrap_or_default();
    DigestResponse {
        device_id: local_device_id(db).await.unwrap_or_default(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        migration_version: local,
        protocol_version: PROTOCOL_VERSION,
        vector: device_seen(db).await.unwrap_or_default(),
        error,
        name,
        platform,
        addr: local_device_address(db).await.ok().flatten(),
    }
}

/// Server-Antwort für `send_changes`: anwenden, Gegen-Change-Set und gewünschte
/// Medien zurückgeben.
pub async fn changes_reply(
    db: &DatabaseConnection,
    data_dir: &Path,
    req: ChangesRequest,
) -> ChangesResponse {
    let device_id = local_device_id(db).await.unwrap_or_default();
    let fail = |message: String| ChangesResponse {
        device_id: device_id.clone(),
        protocol_version: PROTOCOL_VERSION,
        changes: vec![],
        media_wanted: vec![],
        error: Some(message),
        applied: 0,
    };
    if req.protocol_version != PROTOCOL_VERSION {
        return fail("Protokoll-Version passt nicht.".to_string());
    }
    // Ein Peer mit anderem Schema rechnet mit anderen Feldern — nichts anwenden
    // (sonst stünde der Status fälschlich auf „ok").
    if let Some(peer) = req.migration_version.as_deref() {
        let local = local_migration(db).await.ok().flatten();
        if Some(peer) != local.as_deref() {
            return fail("Migrationsstand passt nicht".to_string());
        }
    }

    let applied = match apply_changes(db, &req.changes).await {
        Ok(applied) => applied,
        Err(e) => return fail(e.to_string()),
    };

    let changes = to_send(db, &req.vector).await.unwrap_or_default();
    let media_wanted = missing_media(
        data_dir,
        &referenced_media(db).await.unwrap_or_default(),
    )
    .unwrap_or_default();
    ChangesResponse {
        device_id,
        protocol_version: PROTOCOL_VERSION,
        changes,
        media_wanted,
        error: None,
        applied,
    }
}

/// Führt eine vollständige Sitzung als **Client** aus.
///
/// `peer_fingerprint` ist der gepinnte Fingerprint der Gegenseite: nur dessen
/// Gerätezeile wird mit Adresse/Labels aufgefrischt — nie eine Zeile, die der
/// Peer über `deviceId` im Body behauptet.
pub async fn run_session<P: Peer>(
    peer: &P,
    db: &DatabaseConnection,
    data_dir: &Path,
    peer_fingerprint: &str,
) -> Result<SessionReport, MyError> {
    let device_id = local_device_id(db).await?;
    let local_vector = device_seen(db).await?;
    let migration_version = local_migration(db).await?;
    let (name, platform) = local_device_labels(db).await?;

    let digest = peer
        .digest(DigestRequest {
            device_id: device_id.clone(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            migration_version: migration_version.clone(),
            protocol_version: PROTOCOL_VERSION,
            vector: local_vector.clone(),
            name,
            platform,
            addr: local_device_address(db).await?,
        })
        .await?;
    if let Some(msg) = digest.error {
        return Ok(SessionReport {
            blocked: Some(msg),
            ..Default::default()
        });
    }
    // Die Adresse des Servers und ggf. seine Labels in die **gepinnte** Peer-Zeile
    // (er ist per Zertifikat authentifiziert, nicht per `digest.device_id`) —
    // damit der nächste Sync nicht auf mDNS wartet.
    if digest.addr.is_some()
        || digest.name.is_some()
        || digest.platform.is_some()
    {
        if let Err(e) = db
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "UPDATE device SET address = COALESCE(?, address), \
                   name = COALESCE(name, ?), platform = COALESCE(?, platform) \
                 WHERE public_key = ? AND is_local = 0",
                [
                    digest
                        .addr
                        .as_deref()
                        .map_or(Value::String(None), Value::from),
                    digest
                        .name
                        .as_deref()
                        .map_or(Value::String(None), Value::from),
                    digest
                        .platform
                        .as_deref()
                        .map_or(Value::String(None), Value::from),
                    Value::from(peer_fingerprint),
                ],
            ))
            .await
        {
            log::warn!("digest: peer row not updated: {e}");
        }
    }

    let outgoing = to_send(db, &digest.vector).await?;
    let sent = outgoing.len();
    let media_wanted = missing_media(data_dir, &referenced_media(db).await?)?;
    let changes = peer
        .send_changes(ChangesRequest {
            device_id: device_id.clone(),
            protocol_version: PROTOCOL_VERSION,
            vector: local_vector,
            changes: outgoing,
            media_wanted,
            migration_version,
        })
        .await?;
    if let Some(msg) = changes.error {
        return Ok(SessionReport {
            blocked: Some(msg),
            sent,
            ..Default::default()
        });
    }
    let applied = apply_changes(db, &changes.changes).await?;

    // Fehlende Medien holen (nach dem Anwenden der Metadaten).
    let mut downloaded = 0;
    let missing_now = missing_media(data_dir, &referenced_media(db).await?)?;
    for path in &missing_now {
        if let Some((sha, bytes)) = peer.get_media(path).await? {
            let dir = data_dir.to_owned();
            let path = path.clone();
            tokio::task::spawn_blocking(move || {
                store_media(&dir, &path, &bytes, &sha)
            })
            .await
            .map_err(|e| {
                MyError::Validation(format!("media worker failed: {e}"))
            })??;
            downloaded += 1;
        }
    }

    // Vom Peer gewünschte Medien schicken, soweit wir sie haben — aber nur
    // verwaltete und von uns selbst referenzierte Pfade (der Peer kontrolliert
    // `media_wanted`; Key/DB dürfen nie hochgeladen werden).
    let referenced = referenced_media_set(db).await?;
    let mut uploaded = 0;
    for path in &changes.media_wanted {
        if !(is_managed_media_path(path) && referenced.contains(path)) {
            log::warn!("skip media outside the managed set: {path}");
            continue;
        }
        let Some(full) = safe_media_path(data_dir, path) else {
            log::warn!("skip unsafe media path: {path}");
            continue;
        };
        if full.is_file() {
            let bytes = std::fs::read(&full)?;
            peer.put_media(path, &sha256_hex(&bytes), &bytes).await?;
            uploaded += 1;
        }
    }

    Ok(SessionReport {
        blocked: None,
        sent,
        applied,
        downloaded,
        uploaded,
        pending_media: pending_media_count(db, data_dir).await?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::fabric::{apply_fabric, FabricSave};
    use crate::entities::prelude::Fabric;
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
            .join(format!("it-session-{tag}-{}", uuid::Uuid::new_v4()))
    }

    fn fabric_with_photo() -> FabricSave {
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
        }
    }

    /// In-process-Peer (kein Socket): die Gegenstelle ist die Server-DB + ihr Verzeichnis.
    struct LocalPeer {
        db: DatabaseConnection,
        dir: PathBuf,
    }

    impl Peer for LocalPeer {
        async fn digest(
            &self,
            req: DigestRequest,
        ) -> Result<DigestResponse, MyError> {
            let peer_id = req.device_id.clone();
            Ok(digest_reply(&self.db, req, &peer_id).await)
        }
        async fn send_changes(
            &self,
            req: ChangesRequest,
        ) -> Result<ChangesResponse, MyError> {
            Ok(changes_reply(&self.db, &self.dir, req).await)
        }
        async fn get_media(
            &self,
            relative: &str,
        ) -> Result<Option<(String, Vec<u8>)>, MyError> {
            let path = self.dir.join(relative);
            if path.is_file() {
                let bytes = std::fs::read(&path)?;
                Ok(Some((sha256_hex(&bytes), bytes)))
            } else {
                Ok(None)
            }
        }
        async fn put_media(
            &self,
            relative: &str,
            sha256: &str,
            bytes: &[u8],
        ) -> Result<(), MyError> {
            store_media(&self.dir, relative, bytes, sha256)
        }
    }

    /// Eine Sitzung überträgt Metadaten **und** das Medium.
    #[tokio::test]
    async fn session_converges_and_transfers_media() {
        let server = setup().await;
        let client = setup().await;
        let sdir = temp_dir("server");
        let cdir = temp_dir("client");
        std::fs::create_dir_all(sdir.join("fabric")).unwrap();
        std::fs::write(sdir.join("fabric/x.jpg"), b"PHOTO").unwrap();
        apply_fabric(&server, fabric_with_photo()).await.unwrap();

        let peer = LocalPeer {
            db: server,
            dir: sdir.clone(),
        };
        let report = run_session(&peer, &client, &cdir, "fp-server")
            .await
            .unwrap();

        assert!(report.blocked.is_none(), "{:?}", report.blocked);
        assert!(
            Fabric::find_by_id("fab".to_string())
                .one(&client)
                .await
                .unwrap()
                .is_some(),
            "Metadaten übertragen"
        );
        assert!(cdir.join("fabric/x.jpg").is_file(), "Medien übertragen");
        assert_eq!(std::fs::read(cdir.join("fabric/x.jpg")).unwrap(), b"PHOTO");
        assert_eq!(report.downloaded, 1);
    }

    #[tokio::test]
    async fn knowledge_review_sync_reports_media_missing_then_downloaded_without_metadata(
    ) {
        let server = setup().await;
        let client = setup().await;
        apply_fabric(&server, fabric_with_photo()).await.unwrap();
        let peer = LocalPeer {
            db: server,
            dir: temp_dir("pending-server"),
        };
        let client_dir = temp_dir("pending-client");
        let first = run_session(&peer, &client, &client_dir, "fp-server")
            .await
            .unwrap();
        assert!(first.applied > 0);
        assert_eq!(serde_json::to_value(&first).unwrap()["pendingMedia"], 1);
        std::fs::create_dir_all(peer.dir.join("fabric")).unwrap();
        std::fs::write(peer.dir.join("fabric/x.jpg"), b"PHOTO").unwrap();
        let next = run_session(&peer, &client, &client_dir, "fp-server")
            .await
            .unwrap();
        assert_eq!(next.applied, 0);
        assert_eq!(next.downloaded, 1);
        assert_eq!(serde_json::to_value(next).unwrap()["pendingMedia"], 0);
        assert_eq!(
            std::fs::read(client_dir.join("fabric/x.jpg")).unwrap(),
            b"PHOTO"
        );
        std::fs::remove_dir_all(&peer.dir).unwrap();
        std::fs::remove_dir_all(client_dir).unwrap();
    }

    /// Peer, der `media_wanted` frei bestimmt (kompromittierte Gegenstelle).
    struct WantedPeer {
        db: DatabaseConnection,
        dir: PathBuf,
        wanted: Vec<String>,
        uploaded: std::sync::Mutex<Vec<String>>,
    }

    impl Peer for WantedPeer {
        async fn digest(
            &self,
            req: DigestRequest,
        ) -> Result<DigestResponse, MyError> {
            let peer_id = req.device_id.clone();
            Ok(digest_reply(&self.db, req, &peer_id).await)
        }
        async fn send_changes(
            &self,
            req: ChangesRequest,
        ) -> Result<ChangesResponse, MyError> {
            let mut reply = changes_reply(&self.db, &self.dir, req).await;
            reply.media_wanted = self.wanted.clone();
            Ok(reply)
        }
        async fn get_media(
            &self,
            _relative: &str,
        ) -> Result<Option<(String, Vec<u8>)>, MyError> {
            Ok(None)
        }
        async fn put_media(
            &self,
            relative: &str,
            _sha256: &str,
            _bytes: &[u8],
        ) -> Result<(), MyError> {
            self.uploaded.lock().unwrap().push(relative.to_string());
            Ok(())
        }
    }

    /// Angeforderte Medien werden nur hochgeladen, wenn sie verwaltet **und**
    /// lokal referenziert sind — `device-key.pem` & Co. bleiben hier.
    #[tokio::test]
    async fn only_referenced_managed_media_is_uploaded() {
        let server = setup().await;
        let client = setup().await;
        let cdir = temp_dir("client");
        std::fs::create_dir_all(cdir.join("fabric")).unwrap();
        std::fs::write(cdir.join("fabric/x.jpg"), b"PHOTO").unwrap();
        std::fs::write(cdir.join("device-key.pem"), b"SECRET").unwrap();
        apply_fabric(&client, fabric_with_photo()).await.unwrap();

        let peer = WantedPeer {
            db: server,
            dir: temp_dir("server"),
            wanted: vec![
                "device-key.pem".to_string(),
                "iron_thread.db".to_string(),
                "fabric/x.jpg".to_string(),
            ],
            uploaded: std::sync::Mutex::new(vec![]),
        };
        let report = run_session(&peer, &client, &cdir, "fp-server")
            .await
            .unwrap();

        assert!(report.blocked.is_none(), "{:?}", report.blocked);
        assert_eq!(report.uploaded, 1);
        assert_eq!(
            *peer.uploaded.lock().unwrap(),
            vec!["fabric/x.jpg".to_string()],
            "nur das referenzierte Medium"
        );

        std::fs::remove_dir_all(&cdir).ok();
    }

    /// Ein abweichender Migrationsstand blockiert die Sitzung.
    #[tokio::test]
    async fn migration_mismatch_blocks_the_session() {
        let server = setup().await;
        let resp = digest_reply(
            &server,
            DigestRequest {
                device_id: "peer".to_string(),
                app_version: "0".to_string(),
                migration_version: Some("m0000_fake".to_string()),
                protocol_version: PROTOCOL_VERSION,
                vector: BTreeMap::new(),
                name: None,
                platform: None,
                addr: None,
            },
            "peer",
        )
        .await;
        assert!(resp.error.is_some(), "Migrationsstand-Abweichung blockiert");
    }

    /// Ein abweichender Migrationsstand im Change-Request wendet nichts an und
    /// liefert einen Fehler (der Status bleibt damit nicht fälschlich „ok").
    #[tokio::test]
    async fn changes_with_a_foreign_migration_are_not_applied() {
        let server = setup().await;
        let fields = serde_json::json!({
            "name": "Blau",
            "length": 1.0,
            "width": null,
            "costs": null,
            "totalCosts": null,
            "producer": null,
            "kindOfFabricId": null,
            "dateOfPurchase": null,
            "hidden": false,
        });
        let change = Change {
            entity: "fabric".to_string(),
            row_uid: "fa".to_string(),
            fields: Some(fields),
            vector: BTreeMap::from([("peer".to_string(), 1)]),
            content_hash: Some("h1".to_string()),
            deleted: false,
        };
        let request = |migration_version: Option<&str>| ChangesRequest {
            device_id: "peer".to_string(),
            protocol_version: PROTOCOL_VERSION,
            vector: BTreeMap::new(),
            changes: vec![change.clone()],
            media_wanted: vec![],
            migration_version: migration_version.map(str::to_string),
        };

        let resp = changes_reply(
            &server,
            &temp_dir("server"),
            request(Some("m0000_fake")),
        )
        .await;
        assert!(resp.error.is_some(), "{:?}", resp.error);
        assert_eq!(resp.applied, 0);
        assert!(
            Fabric::find_by_id("fa".to_string())
                .one(&server)
                .await
                .unwrap()
                .is_none(),
            "nichts angewandt"
        );

        // Ohne Angabe (ältere Peers) oder mit dem lokalen Stand läuft es normal.
        let local = local_migration(&server).await.unwrap();
        let resp = changes_reply(
            &server,
            &temp_dir("server"),
            request(local.as_deref()),
        )
        .await;
        assert!(resp.error.is_none(), "{:?}", resp.error);
        assert_eq!(resp.applied, 1);
    }

    /// Peers älterer Versionen senden keine Labels — der Digest bleibt gültig.
    #[test]
    fn digest_request_without_labels_parses() {
        let req: DigestRequest = serde_json::from_str(
            r#"{"deviceId":"d","appVersion":"1","migrationVersion":null,
                "protocolVersion":1,"vector":{}}"#,
        )
        .unwrap();
        assert_eq!(req.name, None);
        assert_eq!(req.platform, None);
        assert_eq!(req.addr, None, "alte Peers ohne Adresse");
    }

    /// Die Adresse überlebt die JSON-Darstellung in beide Richtungen.
    #[test]
    fn digest_addr_round_trips_through_json() {
        let req = DigestRequest {
            device_id: "d".to_string(),
            app_version: "1".to_string(),
            migration_version: None,
            protocol_version: PROTOCOL_VERSION,
            vector: BTreeMap::new(),
            name: None,
            platform: None,
            addr: Some("192.168.1.7:42719".to_string()),
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains(r#""addr":"192.168.1.7:42719""#), "{json}");
        let back: DigestRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(back.addr, req.addr);
    }

    /// Der Digest antwortet mit der eigenen Adresse aus der lokalen Zeile.
    #[tokio::test]
    async fn digest_reply_carries_the_local_address() {
        let db = setup().await;
        set_local_address(&db, "192.168.1.9:42719").await;
        let resp = digest_reply(
            &db,
            DigestRequest {
                device_id: "peer".to_string(),
                app_version: "0".to_string(),
                migration_version: None,
                protocol_version: PROTOCOL_VERSION,
                vector: BTreeMap::new(),
                name: None,
                platform: None,
                addr: Some("10.0.0.2:42719".to_string()),
            },
            "peer",
        )
        .await;
        // Ein Gate-Fehler (Migrationsstand) ändert nichts an der Adresse.
        assert_eq!(resp.addr.as_deref(), Some("192.168.1.9:42719"));
    }

    /// Beide Seiten kennen die Gegenseite bereits (gekoppelt, ohne Namen).
    async fn insert_peer(db: &DatabaseConnection, device_id: &str, fp: &str) {
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO device \
               (device_id, public_key, is_local, local_seq, revoked, confirmed) \
             VALUES (?, ?, 0, 0, 0, 1)",
            [Value::from(device_id), Value::from(fp)],
        ))
        .await
        .unwrap();
    }

    async fn set_local_labels(
        db: &DatabaseConnection,
        name: &str,
        platform: &str,
    ) {
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "UPDATE device SET name = ?, platform = ? WHERE is_local = 1",
            [Value::from(name), Value::from(platform)],
        ))
        .await
        .unwrap();
    }

    async fn set_local_address(db: &DatabaseConnection, addr: &str) {
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "UPDATE device SET address = ? WHERE is_local = 1",
            [Value::from(addr)],
        ))
        .await
        .unwrap();
    }

    async fn peer_address(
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

    async fn peer_labels(
        db: &DatabaseConnection,
        device_id: &str,
    ) -> (Option<String>, Option<String>) {
        let rows = db
            .query_all_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT name, platform FROM device WHERE device_id = ?",
                [Value::from(device_id)],
            ))
            .await
            .unwrap();
        rows.first()
            .map(|r| {
                (
                    r.try_get_by_index(0).unwrap(),
                    r.try_get_by_index(1).unwrap(),
                )
            })
            .expect("device row")
    }

    /// Der Digest-Austausch verteilt Name/Plattform auf die Peer-Zeilen — in
    /// beide Richtungen, ohne erneutes Koppeln.
    #[tokio::test]
    async fn digest_exchange_updates_peer_labels() {
        let server = setup().await;
        let client = setup().await;
        let server_id = local_device_id(&server).await.unwrap();
        let client_id = local_device_id(&client).await.unwrap();
        insert_peer(&server, &client_id, "fp-client").await;
        insert_peer(&client, &server_id, "fp-server").await;
        set_local_labels(&client, "Näh-Laptop", "linux").await;
        set_local_labels(&server, "Werkstatt-PC", "windows").await;

        let peer = LocalPeer {
            db: server.clone(),
            dir: temp_dir("server"),
        };
        let report =
            run_session(&peer, &client, &temp_dir("client"), "fp-server")
                .await
                .unwrap();
        assert!(report.blocked.is_none(), "{:?}", report.blocked);

        assert_eq!(
            peer_labels(&server, &client_id).await,
            (Some("Näh-Laptop".to_string()), Some("linux".to_string())),
            "Server kennt den Client-Namen"
        );
        assert_eq!(
            peer_labels(&client, &server_id).await,
            (
                Some("Werkstatt-PC".to_string()),
                Some("windows".to_string())
            ),
            "Client kennt den Server-Namen"
        );
    }

    /// Der Client übernimmt die Adresse des Servers aus dem Digest in dessen
    /// Peer-Zeile (die Server-Seite prüft `http::tests`).
    #[tokio::test]
    async fn session_adopts_the_server_address() {
        let server = setup().await;
        let client = setup().await;
        let server_id = local_device_id(&server).await.unwrap();
        let client_id = local_device_id(&client).await.unwrap();
        insert_peer(&server, &client_id, "fp-client").await;
        insert_peer(&client, &server_id, "fp-server").await;
        set_local_address(&server, "192.168.1.10:42719").await;
        set_local_address(&client, "192.168.1.11:42719").await;

        let peer = LocalPeer {
            db: server.clone(),
            dir: temp_dir("server"),
        };
        let report =
            run_session(&peer, &client, &temp_dir("client"), "fp-server")
                .await
                .unwrap();
        assert!(report.blocked.is_none(), "{:?}", report.blocked);

        assert_eq!(
            peer_address(&client, &server_id).await.as_deref(),
            Some("192.168.1.10:42719"),
            "Client kennt die Adresse des Servers"
        );
    }
}
