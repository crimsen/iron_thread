//! mDNS-Discovery (Option B, #31).
//!
//! Kündigt den eigenen Sync-Dienst im LAN an (`_ironthread._tcp`) und findet
//! andere Geräte. Der Dienst führt nur **ID** und **Fingerprint** im TXT-Record
//! (keine Geheimnisse); die Adresse kommt aus den aufgelösten A/AAAA-Records.
//! Discovery ersetzt weder TLS-Pinning noch Authentifizierung — sie liefert nur
//! die Adresse zu einem bereits bekannten Fingerprint.

use std::collections::{BTreeMap, HashMap};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::thread;

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use sea_orm::{ConnectionTrait, DbBackend, Statement, Value};

use crate::error::MyError;

/// DNS-SD-Diensttyp der App.
pub const SERVICE_TYPE: &str = "_ironthread._tcp.local.";
const TXT_ID: &str = "id";
const TXT_FP: &str = "fp";

/// Ein im LAN gefundener Peer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredPeer {
    pub device_id: String,
    pub fingerprint: Option<String>,
    /// `ip:port` (IPv6 in Klammern) — direkt für `sync_device` verwendbar.
    pub addr: String,
    pub fullname: String,
}

/// Ein gefundener Peer mit Kopplungs-Info.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerMatch {
    pub peer: DiscoveredPeer,
    /// Name des gekoppelten Geräts, falls bekannt.
    pub name: Option<String>,
    pub paired: bool,
}

/// Wählt eine Adresse: IPv4 (nicht-loopback) bevorzugt, Loopback nur als
/// letzter Ausweg, sonst IPv6.
pub fn pick_ip(addrs: impl IntoIterator<Item = IpAddr>) -> Option<IpAddr> {
    let (mut v4, mut v4_loop, mut v6, mut v6_loop) = (None, None, None, None);
    for ip in addrs {
        match ip {
            IpAddr::V4(_) if ip.is_loopback() => {
                v4_loop.get_or_insert(ip);
            }
            IpAddr::V4(_) => {
                v4.get_or_insert(ip);
            }
            IpAddr::V6(_) if ip.is_loopback() => {
                v6_loop.get_or_insert(ip);
            }
            IpAddr::V6(_) => {
                v6.get_or_insert(ip);
            }
        }
    }
    v4.or(v6).or(v4_loop).or(v6_loop)
}

/// Baut das Peer-Modell aus den aufgelösten Teilen (`None`, wenn ID oder
/// Adresse fehlt).
pub fn peer_from_parts(
    device_id: Option<&str>,
    fingerprint: Option<&str>,
    addrs: impl IntoIterator<Item = IpAddr>,
    port: u16,
    fullname: &str,
) -> Option<DiscoveredPeer> {
    let ip = pick_ip(addrs)?;
    Some(DiscoveredPeer {
        device_id: device_id?.to_string(),
        fingerprint: fingerprint.map(str::to_string),
        addr: SocketAddr::new(ip, port).to_string(),
        fullname: fullname.to_string(),
    })
}

fn peer_from(service: &mdns_sd::ResolvedService) -> Option<DiscoveredPeer> {
    peer_from_parts(
        service.get_property_val_str(TXT_ID),
        service.get_property_val_str(TXT_FP),
        service.get_addresses().iter().map(|s| s.to_ip_addr()),
        service.get_port(),
        service.get_fullname(),
    )
}

/// Gleicht gefundene Peers mit den gekoppelten Geräten ab und frischt deren
/// Adresse in der `device`-Tabelle auf, wenn sie sich geändert hat.
pub async fn match_peers<C: ConnectionTrait>(
    db: &C,
    peers: Vec<DiscoveredPeer>,
) -> Result<Vec<PeerMatch>, MyError> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT device_id, name, address FROM device \
             WHERE is_local = 0 AND revoked = 0 AND confirmed = 1"
                .to_owned(),
        ))
        .await?;
    let mut known: HashMap<String, (Option<String>, Option<String>)> =
        HashMap::new();
    for row in rows {
        known.insert(
            row.try_get_by_index(0)?,
            (row.try_get_by_index(1)?, row.try_get_by_index(2)?),
        );
    }

    let mut out = Vec::with_capacity(peers.len());
    for peer in peers {
        let entry = known.get(&peer.device_id);
        if let Some((_, address)) = entry {
            if address.as_deref() != Some(peer.addr.as_str()) {
                db.execute_raw(Statement::from_sql_and_values(
                    DbBackend::Sqlite,
                    "UPDATE device SET address = ? WHERE device_id = ?",
                    [
                        Value::from(peer.addr.as_str()),
                        Value::from(peer.device_id.as_str()),
                    ],
                ))
                .await?;
            }
        }
        out.push(PeerMatch {
            name: entry.and_then(|(name, _)| name.clone()),
            paired: entry.is_some(),
            peer,
        });
    }
    Ok(out)
}

/// Hält den mDNS-Daemon: eigener Dienst registriert, Browse-Thread läuft und
/// füllt den Peer-Cache.
pub struct Discovery {
    daemon: ServiceDaemon,
    own_fullname: String,
    peers: Arc<Mutex<BTreeMap<String, DiscoveredPeer>>>,
}

impl Discovery {
    /// Registriert den eigenen Dienst und beginnt zu browsen.
    pub fn start(
        device_id: &str,
        fingerprint: &str,
        port: u16,
    ) -> Result<Self, MyError> {
        let daemon = ServiceDaemon::new().map_err(discovery_err)?;
        let host = format!("{device_id}.local.");
        let ip = crate::sync::pairing::lan_ip().unwrap_or_default();
        let props = HashMap::from([
            (TXT_ID.to_string(), device_id.to_string()),
            (TXT_FP.to_string(), fingerprint.to_string()),
        ]);
        let info = ServiceInfo::new(
            SERVICE_TYPE,
            device_id,
            &host,
            ip.as_str(),
            port,
            props,
        )
        .map_err(discovery_err)?;
        let own_fullname = info.get_fullname().to_string();
        daemon.register(info).map_err(discovery_err)?;

        let receiver = daemon.browse(SERVICE_TYPE).map_err(discovery_err)?;
        let peers = Arc::new(Mutex::new(BTreeMap::new()));
        let peers_bg = Arc::clone(&peers);
        let own = own_fullname.clone();
        thread::spawn(move || {
            while let Ok(event) = receiver.recv() {
                match event {
                    ServiceEvent::ServiceResolved(service) => {
                        if !service.is_valid() || service.get_fullname() == own
                        {
                            continue;
                        }
                        if let Some(peer) = peer_from(&service) {
                            peers_bg
                                .lock()
                                .unwrap()
                                .insert(peer.device_id.clone(), peer);
                        }
                    }
                    ServiceEvent::ServiceRemoved(_ty, fullname) => {
                        peers_bg
                            .lock()
                            .unwrap()
                            .retain(|_, p| p.fullname != fullname);
                    }
                    _ => {}
                }
            }
        });

        Ok(Self {
            daemon,
            own_fullname,
            peers,
        })
    }

    /// Momentaufnahme der aktuell bekannten Peers.
    pub fn peers(&self) -> Vec<DiscoveredPeer> {
        self.peers.lock().unwrap().values().cloned().collect()
    }

    /// Meldet den eigenen Dienst ab und stoppt den Daemon.
    pub fn stop(&self) {
        let _ = self.daemon.unregister(&self.own_fullname);
        let _ = self.daemon.stop_browse(SERVICE_TYPE);
        let _ = self.daemon.shutdown();
    }
}

fn discovery_err(e: mdns_sd::Error) -> MyError {
    MyError::Validation(format!("discovery: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use migration::MigratorTrait;
    use sea_orm::{ConnectOptions, Database, DatabaseConnection};

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn peer(device_id: &str, addr: &str) -> DiscoveredPeer {
        DiscoveredPeer {
            device_id: device_id.to_string(),
            fingerprint: Some("fp".to_string()),
            addr: addr.to_string(),
            fullname: format!("{device_id}.{SERVICE_TYPE}"),
        }
    }

    async fn setup() -> DatabaseConnection {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        migration::Migrator::up(&db, None).await.unwrap();
        crate::database::ensure_local_device(&db).await.unwrap();
        db
    }

    #[test]
    fn pick_ip_prefers_non_loopback_ipv4() {
        assert_eq!(
            pick_ip([ip("127.0.0.1"), ip("192.168.1.5")]),
            Some(ip("192.168.1.5"))
        );
        assert_eq!(
            pick_ip([ip("192.168.1.5"), ip("127.0.0.1")]),
            Some(ip("192.168.1.5"))
        );
    }

    #[test]
    fn pick_ip_falls_back_to_loopback_then_ipv6() {
        assert_eq!(
            pick_ip([ip("127.0.0.1"), ip("::1")]),
            Some(ip("127.0.0.1"))
        );
        assert_eq!(pick_ip([ip("::1")]), Some(ip("::1")));
    }

    #[test]
    fn peer_from_parts_requires_id_and_address() {
        assert!(peer_from_parts(None, Some("fp"), [ip("1.2.3.4")], 1, "x")
            .is_none());
        assert!(peer_from_parts(Some("d"), Some("fp"), [], 1, "x").is_none());
        let p = peer_from_parts(Some("d"), None, [ip("fe80::2")], 8080, "x")
            .unwrap();
        assert_eq!(p.addr, "[fe80::2]:8080");
        assert_eq!(p.fingerprint, None);
    }

    /// Adresse eines gekoppelten Geräts wird aufgefrischt, Fremde bleiben fremd.
    #[tokio::test]
    async fn match_peers_refreshes_address_of_paired_device() {
        let db = setup().await;
        db.execute_unprepared(
            "INSERT INTO device (device_id, name, is_local, local_seq, revoked, confirmed) \
             VALUES ('peer', 'Handy', 0, 0, 0, 1)",
        )
        .await
        .unwrap();

        let matches = match_peers(
            &db,
            vec![
                peer("peer", "10.0.0.9:12000"),
                peer("stranger", "10.0.0.5:1"),
            ],
        )
        .await
        .unwrap();

        let paired =
            matches.iter().find(|m| m.peer.device_id == "peer").unwrap();
        assert!(paired.paired);
        assert_eq!(paired.name.as_deref(), Some("Handy"));
        let stranger = matches
            .iter()
            .find(|m| m.peer.device_id == "stranger")
            .unwrap();
        assert!(!stranger.paired);

        let rows = db
            .query_all_raw(Statement::from_string(
                DbBackend::Sqlite,
                "SELECT address FROM device WHERE device_id = 'peer'"
                    .to_owned(),
            ))
            .await
            .unwrap();
        let addr: Option<String> = rows[0].try_get_by_index(0).unwrap();
        assert_eq!(addr.as_deref(), Some("10.0.0.9:12000"));
    }
}
