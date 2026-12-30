//! Automatischer Sync: eine Schleife, die alle gekoppelten Geräte nacheinander
//! abarbeitet und dabei einen Status pro Gerät veröffentlicht.
//!
//! Wann läuft die Schleife? Bei jedem `trigger_all()` (App wieder im
//! Vordergrund, Kopplung abgeschlossen, manueller Sync) und sonst alle 45 s.
//! Es läuft immer nur **eine** Sitzung gleichzeitig — manuell und automatisch
//! teilen sich denselben `session_lock`.
//!
//! Bewusst kein Digest-Vorabcheck und kein Commit-Hook: das Intervall plus die
//! Trigger reichen für v1, und ein angewendeter Peer-Change löst keinen neuen
//! Lauf aus (kein Feedback-Loop).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::sync_commands::DiscoveryState;
use crate::error::MyError;
use crate::sync::discovery::{self, Discovery};
use crate::sync::http::HttpPeer;
use crate::sync::identity::DeviceIdentity;
use crate::sync::now_ms;
use crate::sync::session::{self, SessionReport};

/// Abstand zwischen zwei automatischen Läufen (zzgl. Jitter).
const REFRESH: Duration = Duration::from_secs(45);
/// Erster Backoff nach einem Fehlschlag; verdoppelt sich bis `BACKOFF_MAX_MS`.
const BACKOFF_START_MS: i64 = 5_000;
const BACKOFF_MAX_MS: i64 = 300_000;

const NO_ADDRESS: &str = "keine Adresse bekannt — Gerät im Netzwerk suchen";

/// Zustand eines Geräts im Auto-Sync (Serde-Namen sind der Frontend-Vertrag).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SyncState {
    Idle,
    Running,
    Ok,
    Incomplete,
    Offline,
    Blocked,
    Error,
}

/// Letzter bekannter Sync-Zustand eines Geräts (Event `sync-status`).
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSyncStatus {
    pub device_id: String,
    pub state: SyncState,
    pub last_synced_at: Option<i64>,
    pub applied: i64,
    pub sent: i64,
    pub message: Option<String>,
}

impl DeviceSyncStatus {
    fn new(device_id: &str, state: SyncState, message: Option<String>) -> Self {
        Self {
            device_id: device_id.to_string(),
            state,
            last_synced_at: None,
            applied: 0,
            sent: 0,
            message,
        }
    }

    pub(crate) fn for_media(
        device_id: &str,
        applied: usize,
        sent: usize,
        pending: Result<usize, MyError>,
    ) -> Self {
        let (state, last_synced_at, message) = match pending {
            Ok(0) => (SyncState::Ok, Some(now_ms()), None),
            Ok(_) => (SyncState::Incomplete, None, None),
            Err(error) => (SyncState::Error, None, Some(error.to_string())),
        };
        Self {
            applied: applied as i64,
            sent: sent as i64,
            last_synced_at,
            ..Self::new(device_id, state, message)
        }
    }
}

/// One cache for outgoing and TLS-authenticated incoming sync updates.
#[derive(Default)]
pub(crate) struct SyncStatuses {
    entries: Mutex<HashMap<String, DeviceSyncStatus>>,
    #[cfg(test)]
    refreshes: std::sync::atomic::AtomicUsize,
}

impl SyncStatuses {
    pub(crate) fn publish(
        &self,
        app: Option<&AppHandle>,
        mut status: DeviceSyncStatus,
    ) {
        {
            let mut entries = self.entries.lock().unwrap();
            if status.last_synced_at.is_none() {
                status.last_synced_at = entries
                    .get(&status.device_id)
                    .and_then(|previous| previous.last_synced_at);
            }
            entries.insert(status.device_id.clone(), status.clone());
        }
        if let Some(app) = app {
            if let Err(e) = app.emit("sync-status", &status) {
                log::warn!("emit sync-status failed: {e}");
            }
        }
    }

    pub(crate) fn statuses(&self) -> Vec<DeviceSyncStatus> {
        self.entries.lock().unwrap().values().cloned().collect()
    }

    pub(crate) fn data_changed(&self, app: Option<&AppHandle>) {
        #[cfg(test)]
        self.refreshes
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let Some(app) = app {
            let _ = app.emit("data-changed", ());
        }
    }

    #[cfg(test)]
    pub(crate) fn refresh_count(&self) -> usize {
        self.refreshes.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// Backoff-Zustand eines Geräts: Anzahl Fehlschläge + frühester neuer Versuch.
#[derive(Default)]
struct Backoff {
    count: u32,
    until: i64,
}

/// Koordinator für den automatischen Sync.
pub struct SyncRuntime {
    /// `None` in Tests (ohne Tauri-App gibt es keine Events und keine Discovery).
    app: Option<AppHandle>,
    db: DatabaseConnection,
    dir: PathBuf,
    identity: DeviceIdentity,
    trigger: tokio::sync::Notify,
    status: Arc<SyncStatuses>,
    /// Global genau eine Sitzung gleichzeitig.
    session_lock: tokio::sync::Mutex<()>,
    failures: Mutex<HashMap<String, Backoff>>,
    #[cfg(test)]
    transitions: Mutex<Vec<SyncState>>,
}

impl SyncRuntime {
    pub(crate) fn new(
        app: Option<AppHandle>,
        db: DatabaseConnection,
        dir: PathBuf,
        identity: DeviceIdentity,
        status: Arc<SyncStatuses>,
    ) -> Arc<Self> {
        Arc::new(Self {
            app,
            db,
            dir,
            identity,
            trigger: tokio::sync::Notify::new(),
            status,
            session_lock: tokio::sync::Mutex::new(()),
            failures: Mutex::new(HashMap::new()),
            #[cfg(test)]
            transitions: Mutex::new(Vec::new()),
        })
    }

    /// Startet die Schleife und liefert die Runtime zum Verwalten.
    pub fn spawn(
        app: AppHandle,
        db: DatabaseConnection,
        dir: PathBuf,
        identity: DeviceIdentity,
        status: Arc<SyncStatuses>,
    ) -> Arc<Self> {
        let runtime = Self::new(Some(app), db, dir, identity, status);
        let loop_runtime = runtime.clone();
        tauri::async_runtime::spawn(async move {
            loop_runtime.run_loop().await;
        });
        runtime
    }

    /// Ein Durchlauf jetzt (Event vom Frontend/OS).
    pub fn trigger_all(&self) {
        self.trigger.notify_one();
    }

    /// Alle bekannten Status (Command `sync_status`).
    pub fn statuses(&self) -> Vec<DeviceSyncStatus> {
        self.status.statuses()
    }

    async fn run_loop(self: Arc<Self>) {
        loop {
            tokio::select! {
                _ = self.trigger.notified() => {}
                _ = tokio::time::sleep(
                    REFRESH + Duration::from_millis(jitter(9_000)),
                ) => {}
            }
            self.tick().await;
        }
    }

    /// Ein Durchlauf: Adressen auffrischen, dann jedes gekoppelte Gerät
    /// sequenziell versuchen.
    pub(crate) async fn tick(&self) {
        self.refresh_addresses().await;
        for device in self.paired_devices().await {
            if self.backing_off(&device.device_id) {
                continue;
            }
            let _ = self
                .sync_now(
                    &device.device_id,
                    device.address.as_deref(),
                    device.public_key.as_deref(),
                )
                .await;
        }
    }

    /// Eine Sitzung gegen ein Gerät, mit Status/Event und Backoff.
    ///
    /// Ohne Adresse (nur per QR gekoppelt, noch nicht im Netz gesehen) wird
    /// `offline` gemeldet und nichts versucht.
    pub async fn sync_now(
        &self,
        device_id: &str,
        addr: Option<&str>,
        fingerprint: Option<&str>,
    ) -> Result<SessionReport, MyError> {
        let (Some(addr), Some(fingerprint)) = (addr, fingerprint) else {
            self.publish(DeviceSyncStatus::new(
                device_id,
                SyncState::Offline,
                Some(NO_ADDRESS.to_string()),
            ));
            return Err(MyError::Validation(NO_ADDRESS.to_string()));
        };

        let _guard = self.session_lock.lock().await;
        self.publish(DeviceSyncStatus::new(
            device_id,
            SyncState::Running,
            None,
        ));
        let result = self.connect_and_sync(addr, fingerprint).await;

        // Übernommene Peer-Änderungen (oder geladene Medien) → UI lädt Stores neu.
        if result.as_ref().is_ok_and(SessionReport::data_changed) {
            self.status.data_changed(self.app.as_ref());
        }

        let status = match &result {
            Ok(report) => match &report.blocked {
                Some(msg) => DeviceSyncStatus::new(
                    device_id,
                    SyncState::Blocked,
                    Some(msg.clone()),
                ),
                None => DeviceSyncStatus::for_media(
                    device_id,
                    report.applied,
                    report.sent,
                    Ok(report.pending_media),
                ),
            },
            // Nicht erreichbar ist kein Fehler der Sitzung: `offline`.
            Err(MyError::Offline(_)) => {
                DeviceSyncStatus::new(device_id, SyncState::Offline, None)
            }
            Err(e) => DeviceSyncStatus::new(
                device_id,
                SyncState::Error,
                Some(e.to_string()),
            ),
        };
        match status.state {
            // Verbindung stand, nur Migration/Protokoll passt nicht → kein Backoff.
            SyncState::Ok | SyncState::Incomplete | SyncState::Blocked => {
                self.clear_backoff(device_id)
            }
            // Nicht erreichbar und Fehler: nicht im Sekundentakt hämmern.
            SyncState::Offline | SyncState::Error => {
                self.note_failure(device_id)
            }
            _ => {}
        }
        log::info!(
            "sync {device_id}: {:?} applied={} sent={} msg={:?}",
            status.state,
            status.applied,
            status.sent,
            status.message
        );
        self.publish(status);
        result
    }

    async fn connect_and_sync(
        &self,
        addr: &str,
        fingerprint: &str,
    ) -> Result<SessionReport, MyError> {
        let sock: std::net::SocketAddr = addr
            .parse()
            .map_err(|_| MyError::Validation(format!("bad address {addr}")))?;
        let peer = HttpPeer::new(&self.identity, fingerprint, sock)?;
        session::run_session(&peer, &self.db, &self.dir, fingerprint).await
    }

    /// Auffrischen der gespeicherten Adressen aus der laufenden mDNS-Discovery.
    async fn refresh_addresses(&self) {
        let Some(app) = &self.app else {
            return;
        };
        // Momentaufnahme unter dem Lock, danach ohne Lock weiterarbeiten.
        let found = {
            let state = app.state::<DiscoveryState>();
            let guard = state.0.lock().unwrap();
            guard.as_ref().map(Discovery::peers).unwrap_or_default()
        };
        if found.is_empty() {
            return;
        }
        if let Err(e) = discovery::match_peers(&self.db, found).await {
            log::warn!("sync address refresh failed: {e}");
        }
    }

    /// Gekoppelte Geräte, die nicht widerrufen sind (mit Adresse, falls bekannt).
    async fn paired_devices(&self) -> Vec<PairedDevice> {
        let rows = match self
            .db
            .query_all_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT device_id, address, public_key FROM device \
                 WHERE is_local = 0 AND revoked = 0 AND confirmed = 1"
                    .to_owned(),
            ))
            .await
        {
            Ok(rows) => rows,
            Err(e) => {
                log::warn!("sync device list failed: {e}");
                return Vec::new();
            }
        };
        rows.into_iter()
            .filter_map(|row| {
                Some(PairedDevice {
                    device_id: row.try_get_by_index(0).ok()?,
                    address: row.try_get_by_index(1).ok()?,
                    public_key: row.try_get_by_index(2).ok()?,
                })
            })
            .collect()
    }

    /// Status setzen und als Event veröffentlichen.
    fn publish(&self, status: DeviceSyncStatus) {
        #[cfg(test)]
        self.transitions.lock().unwrap().push(status.state);
        self.status.publish(self.app.as_ref(), status);
    }

    fn backing_off(&self, device_id: &str) -> bool {
        self.failures
            .lock()
            .unwrap()
            .get(device_id)
            .is_some_and(|b| b.until > now_ms())
    }

    fn note_failure(&self, device_id: &str) {
        let mut failures = self.failures.lock().unwrap();
        let backoff = failures.entry(device_id.to_string()).or_default();
        backoff.count = backoff.count.saturating_add(1);
        let shift = (backoff.count - 1).min(6);
        let base = (BACKOFF_START_MS << shift).min(BACKOFF_MAX_MS);
        backoff.until = now_ms() + base + jitter(1_000) as i64;
    }

    fn clear_backoff(&self, device_id: &str) {
        self.failures.lock().unwrap().remove(device_id);
    }

    #[cfg(test)]
    fn transitions(&self) -> Vec<SyncState> {
        self.transitions.lock().unwrap().clone()
    }
}

struct PairedDevice {
    device_id: String,
    address: Option<String>,
    public_key: Option<String>,
}

/// 0..`max_ms` aus der Systemzeit — reicht für Streuung, spart einen RNG.
fn jitter(max_ms: u64) -> u64 {
    if max_ms == 0 {
        return 0;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    u64::from(nanos) % max_ms
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::fabric::{apply_fabric, FabricSave};
    use crate::entities::prelude::Fabric;
    use crate::sync::http::{serve_tls, ServerState};
    use crate::sync::{identity, tls};
    use migration::MigratorTrait;
    use sea_orm::{ConnectOptions, Database, EntityTrait, Value};
    use std::net::SocketAddr;

    async fn setup_db() -> DatabaseConnection {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        migration::Migrator::up(&db, None).await.unwrap();
        crate::database::ensure_local_device(&db).await.unwrap();
        db
    }

    fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("it-autosync-{tag}-{}", uuid::Uuid::new_v4()))
    }

    fn fabric(id: &str, name: &str) -> FabricSave {
        FabricSave {
            id: id.to_string(),
            is_new: true,
            name: Some(name.to_string()),
            length: Some(1.0),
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
        }
    }

    async fn start_server(
        db: DatabaseConnection,
        dir: PathBuf,
        id: DeviceIdentity,
    ) -> SocketAddr {
        let tls_config = tls::server_config(&id).unwrap();
        let listener =
            tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let state = Arc::new(ServerState {
            db,
            dir,
            fingerprint: id.fingerprint.clone(),
            pairing_token: Arc::new(Mutex::new(None)),
            app: None,
            status: Default::default(),
        });
        tokio::spawn(serve_tls(listener, tls_config, state));
        addr
    }

    /// Gekoppeltes Gerät in der Allowlist (wie nach `pair_accept`).
    async fn pair(
        db: &DatabaseConnection,
        device_id: &str,
        fingerprint: &str,
        addr: Option<SocketAddr>,
    ) {
        let sql = match addr {
            Some(addr) => (
                "INSERT INTO device (device_id, public_key, address, is_local, \
                   local_seq, revoked, confirmed) VALUES (?, ?, ?, 0, 0, 0, 1)"
                    .to_owned(),
                vec![Value::from(addr.to_string())],
            ),
            None => (
                "INSERT INTO device (device_id, public_key, address, is_local, \
                   local_seq, revoked, confirmed) VALUES (?, ?, NULL, 0, 0, 0, 1)"
                    .to_owned(),
                vec![],
            ),
        };
        let mut values = vec![Value::from(device_id), Value::from(fingerprint)];
        values.extend(sql.1);
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            sql.0,
            values,
        ))
        .await
        .unwrap();
    }

    async fn has_fabric(db: &DatabaseConnection, id: &str) -> bool {
        Fabric::find_by_id(id.to_string())
            .one(db)
            .await
            .unwrap()
            .is_some()
    }

    /// Zwei Runtimes synchronisieren über HTTPS und konvergieren.
    #[tokio::test]
    async fn two_runtimes_converge_over_https() {
        let db_a = setup_db().await;
        let db_b = setup_db().await;
        let dir_a = temp_dir("a");
        let dir_b = temp_dir("b");
        apply_fabric(&db_a, fabric("fab-a", "Blau")).await.unwrap();
        apply_fabric(&db_b, fabric("fab-b", "Rot")).await.unwrap();

        let id_a = identity::load_or_create(&temp_dir("id-a")).unwrap();
        let id_b = identity::load_or_create(&temp_dir("id-b")).unwrap();
        let addr_a =
            start_server(db_a.clone(), dir_a.clone(), id_a.clone()).await;
        let addr_b =
            start_server(db_b.clone(), dir_b.clone(), id_b.clone()).await;
        pair(&db_a, "device-b", &id_b.fingerprint, Some(addr_b)).await;
        pair(&db_b, "device-a", &id_a.fingerprint, Some(addr_a)).await;

        let rt_a = SyncRuntime::new(
            None,
            db_a.clone(),
            dir_a,
            id_a,
            Default::default(),
        );
        let rt_b = SyncRuntime::new(
            None,
            db_b.clone(),
            dir_b,
            id_b,
            Default::default(),
        );
        rt_a.tick().await;
        rt_b.tick().await;

        assert!(
            has_fabric(&db_a, "fab-a").await
                && has_fabric(&db_a, "fab-b").await
        );
        assert!(
            has_fabric(&db_b, "fab-a").await
                && has_fabric(&db_b, "fab-b").await
        );
        assert_eq!(
            rt_a.transitions(),
            vec![SyncState::Running, SyncState::Ok],
            "Status-Übergang running → ok"
        );
        let status = rt_a.statuses().pop().unwrap();
        assert_eq!(status.state, SyncState::Ok);
        assert!(status.applied > 0, "{status:?}");
        assert!(status.last_synced_at.is_some());
        assert!(status.message.is_none());
    }

    /// Ein unerreichbares und ein adressloses Gerät blockieren die Schleife nicht.
    #[tokio::test]
    async fn offline_peers_do_not_block_and_back_off() {
        let db = setup_db().await;
        let id = identity::load_or_create(&temp_dir("id")).unwrap();
        // Port 1: nichts lauscht, die Verbindung scheitert sofort.
        pair(
            &db,
            "unreachable",
            &id.fingerprint,
            Some("127.0.0.1:1".parse().unwrap()),
        )
        .await;
        pair(&db, "ghost", "ghost-fingerprint", None).await;

        let rt = SyncRuntime::new(
            None,
            db.clone(),
            temp_dir("dir"),
            id,
            Default::default(),
        );
        rt.tick().await;

        let statuses = rt.statuses();
        let unreachable = statuses
            .iter()
            .find(|s| s.device_id == "unreachable")
            .unwrap();
        assert_eq!(unreachable.state, SyncState::Offline, "{unreachable:?}");
        let ghost = statuses.iter().find(|s| s.device_id == "ghost").unwrap();
        assert_eq!(ghost.state, SyncState::Offline);
        assert!(rt.backing_off("unreachable"));
        assert!(!rt.backing_off("ghost"), "ohne Adresse kein Backoff nötig");

        // Zweiter Lauf: das unerreichbare Gerät wird wegen des Backoffs
        // übersprungen, das adresslose erneut als offline gemeldet.
        let before = rt.transitions();
        rt.tick().await;
        let after = rt.transitions();
        assert_eq!(
            after.iter().filter(|s| **s == SyncState::Running).count(),
            before.iter().filter(|s| **s == SyncState::Running).count(),
            "Backoff verhindert die sofortige Wiederholung"
        );
    }

    /// Nur Erreichbarkeit ist `offline`; ein echter Fehler bleibt `error`.
    #[tokio::test]
    async fn protocol_errors_still_report_error() {
        let db = setup_db().await;
        let id = identity::load_or_create(&temp_dir("id")).unwrap();
        let rt =
            SyncRuntime::new(None, db, temp_dir("dir"), id, Default::default());

        // Kaputte Adresse: Fehler vor dem ersten Request, keine Verbindung.
        let err = rt
            .sync_now("broken", Some("not-an-address"), Some("fingerprint"))
            .await
            .unwrap_err();
        assert!(matches!(err, MyError::Validation(_)), "{err}");

        let status = rt.statuses().pop().unwrap();
        assert_eq!(status.state, SyncState::Error, "{status:?}");
        assert!(status.message.is_some(), "{status:?}");
        assert!(rt.backing_off("broken"));
    }

    /// Ein abweichender Migrationsstand landet als `blocked` im Status.
    #[tokio::test]
    async fn migration_mismatch_reports_blocked() {
        let db_client = setup_db().await;
        let db_server = setup_db().await;
        // Client gibt einen neueren Migrationsstand an, als der Server hat
        // (`local_migration` nimmt die höchste Version alphabetisch).
        db_client
            .execute_raw(Statement::from_string(
                DbBackend::Sqlite,
                "INSERT INTO seaql_migrations (version, applied_at) \
                 VALUES ('z9999_fake', 0)"
                    .to_owned(),
            ))
            .await
            .unwrap();

        let client_id =
            identity::load_or_create(&temp_dir("client-id")).unwrap();
        let dir = temp_dir("client");
        let server_id =
            identity::load_or_create(&temp_dir("server-id")).unwrap();
        // Client in der Allowlist des Servers (wie nach der Kopplung).
        pair(&db_server, "client-device", &client_id.fingerprint, None).await;
        let addr =
            start_server(db_server, temp_dir("server"), server_id.clone())
                .await;
        pair(
            &db_client,
            "server-device",
            &server_id.fingerprint,
            Some(addr),
        )
        .await;

        let rt = SyncRuntime::new(
            None,
            db_client,
            dir,
            client_id,
            Default::default(),
        );
        rt.tick().await;

        let status = rt.statuses().pop().unwrap();
        assert_eq!(status.state, SyncState::Blocked, "{status:?}");
        assert!(status.message.is_some());
        assert!(!rt.backing_off("server-device"), "kein Backoff bei blocked");
    }
}
