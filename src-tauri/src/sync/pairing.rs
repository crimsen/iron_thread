//! Kopplung (QR + SAS), Option B.
//!
//! Einmaliger Ablauf: Gerät A zeigt einen QR (`ironthread://pair?...`) mit
//! Adresse, Geräte-ID, Fingerprint und Einmal-Token. Gerät B verbindet sich
//! TLS-gepinnt auf A's Fingerprint, schickt das Token und seine eigene Identität;
//! beide speichern die Gegenstelle in `device` (Allowlist). Beide zeigen einen
//! kurzen **SAS** (aus beiden Fingerprints) zum Abgleich.

use crate::error::MyError;
use crate::sync::sha256_hex;

/// Inhalt des Kopplungs-QR.
#[derive(Debug, Clone, PartialEq)]
pub struct PairPayload {
    pub device_id: String,
    pub fingerprint: String,
    pub token: String,
    /// Bevorzugte Adresse — von Scannern älterer Versionen genutzt (und dort
    /// die einzige).
    pub addr: String,
    /// Weitere Adresskandidaten (ohne `addr`), bevorzugte zuerst. Ältere
    /// Scanner ignorieren dieses Feld; neue probieren es erst, wenn `addr`
    /// nicht erreichbar ist (z. B. mehrfach vernetzte Hosts).
    pub addrs: Vec<String>,
    /// Anzeige-Labels des Anzeigenden (fehlen in Codes älterer Versionen).
    pub name: Option<String>,
    pub platform: Option<String>,
}

pub const SCHEME: &str = "ironthread";

/// Baut die QR-Zeichenfolge (Query-String korrekt prozent-kodiert).
pub fn build_payload(p: &PairPayload) -> String {
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    query.append_pair("v", "1");
    query.append_pair("did", &p.device_id);
    query.append_pair("fp", &p.fingerprint);
    query.append_pair("tok", &p.token);
    query.append_pair("addr", &p.addr);
    if !p.addrs.is_empty() {
        query.append_pair("addrs", &p.addrs.join(","));
    }
    if let Some(name) = &p.name {
        query.append_pair("name", name);
    }
    if let Some(platform) = &p.platform {
        query.append_pair("platform", platform);
    }
    format!("{SCHEME}://pair?{}", query.finish())
}

/// Liest eine QR-Zeichenfolge.
pub fn parse_payload(text: &str) -> Result<PairPayload, MyError> {
    let rest =
        text.trim()
            .strip_prefix("ironthread://pair?")
            .ok_or_else(|| {
                MyError::Validation("kein Iron-Thread-Kopplungscode".into())
            })?;
    let missing =
        |what: &str| MyError::Validation(format!("Pairing-Code ohne {what}"));
    let mut device_id = None;
    let mut fingerprint = None;
    let mut token = None;
    let mut addr = None;
    let mut addrs = Vec::new();
    let mut name = None;
    let mut platform = None;
    for (key, value) in url::form_urlencoded::parse(rest.as_bytes()) {
        let decode = || value.to_string();
        match key.as_ref() {
            "did" => device_id = Some(decode()),
            "fp" => fingerprint = Some(decode()),
            "tok" => token = Some(decode()),
            "addr" => addr = Some(decode()),
            "addrs" => {
                addrs = decode()
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
            }
            "name" => name = Some(decode()),
            "platform" => platform = Some(decode()),
            _ => {}
        }
    }
    Ok(PairPayload {
        device_id: device_id.ok_or_else(|| missing("did"))?,
        fingerprint: fingerprint.ok_or_else(|| missing("fp"))?,
        token: token.ok_or_else(|| missing("tok"))?,
        addr: addr.ok_or_else(|| missing("addr"))?,
        addrs,
        name,
        platform,
    })
}

/// Erkennt einen `ironthread://pair?...`-Deep-Link und liefert ihn unverändert
/// zurück (das Frontend bestätigt die Kopplung).
///
/// Genutzt im Run-Loop (`RunEvent::Opened`), um einen per Kamera-App gescannten
/// QR von einer „open with"-PDF zu unterscheiden.
pub fn code_from_url(url: &tauri::Url) -> Option<String> {
    if !url.scheme().eq_ignore_ascii_case(SCHEME) {
        return None;
    }
    if url.host_str() != Some("pair") && !url.path().contains("pair") {
        return None;
    }
    Some(url.to_string())
}

/// Neues Einmal-Token (128 Bit, hex).
pub fn new_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

/// Gültigkeitsfenster eines angezeigten Kopplungs-Tokens.
pub const TOKEN_TTL_MS: i64 = 5 * 60 * 1000;

/// Obergrenze für Adresskandidaten aus einem (fremden) Kopplungs-Code.
const MAX_PAIR_CANDIDATES: usize = 8;

/// Gemeinsames Zeitbudget eines Kopplungsversuchs — nicht je Kandidat.
const PAIR_ATTEMPT_BUDGET: std::time::Duration =
    std::time::Duration::from_secs(20);

/// Kurzer SAS (6 Ziffern) aus beiden Fingerprints **und** dem Einmal-Token —
/// beide Seiten rechnen denselben. Das Token bindet den Code an diese eine
/// Kopplung; ohne es wäre der Code für ein Gerätepaar für immer derselbe.
pub fn sas(fingerprint_a: &str, fingerprint_b: &str, token: &str) -> String {
    let (a, b) = if fingerprint_a <= fingerprint_b {
        (fingerprint_a, fingerprint_b)
    } else {
        (fingerprint_b, fingerprint_a)
    };
    let hash = sha256_hex(format!("{a}{b}{token}").as_bytes());
    let value = u32::from_str_radix(&hash[..8], 16).unwrap_or(0) % 1_000_000;
    format!("{value:06}")
}

/// VPN-/Tunnel-Interfaces: deren Adresse ist im WLAN nicht erreichbar.
fn is_vpn_interface(name: &str) -> bool {
    ["utun", "tun", "tap", "ipsec", "ppp", "awdl", "llw"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// Sortiert Kandidaten: `en*`/`wlan*`/`eth*` zuerst, Rest danach; nur
/// brauchbares IPv4 (ohne Loopback/Link-Local/VPN) kommt durch.
fn rank_lan_ips(
    candidates: impl IntoIterator<Item = (String, std::net::IpAddr)>,
) -> Vec<std::net::IpAddr> {
    let mut preferred = Vec::new();
    let mut fallback = Vec::new();
    for (name, ip) in candidates {
        let std::net::IpAddr::V4(v4) = ip else {
            continue;
        };
        if v4.is_loopback() || v4.is_link_local() || is_vpn_interface(&name) {
            continue;
        }
        let lower = name.to_lowercase();
        if lower.starts_with("en")
            || lower.starts_with("wlan")
            || lower.starts_with("eth")
        {
            preferred.push(ip);
        } else {
            fallback.push(ip);
        }
    }
    preferred.extend(fallback);
    preferred
}

/// Wählt die LAN-Adresse aus `(ifname, addr)`-Paaren.
///
/// Nur IPv4, ohne Loopback und Link-Local; VPN/Tunnel werden übersprungen.
/// `en*`/`wlan*`/`eth*` gewinnen, sonst der erste brauchbare Vorschlag.
pub fn select_lan_ip(
    candidates: impl IntoIterator<Item = (String, std::net::IpAddr)>,
) -> Option<std::net::IpAddr> {
    rank_lan_ips(candidates).into_iter().next()
}

/// Alle brauchbaren LAN-Adressen in Bevorzugungsreihenfolge (`select_lan_ip`
/// liefert jeweils die erste). Mehrere Interfaces (z. B. WLAN + Bridge) ergeben
/// so mehrere Kandidaten statt nur einer.
pub fn lan_ip_candidates() -> Vec<std::net::IpAddr> {
    rank_lan_ips(
        if_addrs::get_if_addrs()
            .unwrap_or_default()
            .into_iter()
            .map(|i| (i.name, i.addr.ip())),
    )
}

/// Beste bekannte LAN-Adresse (bevorzugt das WLAN-Interface, nicht VPN).
pub fn lan_ip() -> Option<String> {
    let interfaces = if_addrs::get_if_addrs().unwrap_or_default();
    if !interfaces.is_empty() {
        return select_lan_ip(
            interfaces.into_iter().map(|i| (i.name, i.addr.ip())),
        )
        .map(|ip| ip.to_string());
    }
    // Fallback ohne Interface-Enumeration: UDP-Trick (es werden keine Pakete gesendet).
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    socket.local_addr().ok().map(|a| a.ip().to_string())
}

/// Probiert Adresskandidaten der Reihe nach und liefert das erste Ergebnis samt
/// der tatsächlich benutzten Adresse.
///
/// Nur ein fehlgeschlagener Verbindungsaufbau (`Offline`) fällt durch — ein
/// echter Protokoll- oder TLS-Fehler bricht sofort ab. Alle Kandidaten zusammen
/// haben ein gemeinsames Zeitbudget, damit die Kopplung nicht je Adresse die
/// volle Wartezeit verbraucht.
pub async fn try_addrs<T, F, Fut>(
    addrs: &[String],
    connect: F,
) -> Result<(T, String), MyError>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = Result<T, MyError>>,
{
    let attempt = async {
        let mut last = None;
        for addr in addrs {
            match connect(addr.clone()).await {
                Ok(value) => return Ok((value, addr.clone())),
                Err(e @ MyError::Offline(_)) => last = Some(e),
                Err(e) => return Err(e),
            }
        }
        Err(last.unwrap_or_else(|| {
            MyError::Validation("Pairing-Code ohne Adresse".into())
        }))
    };
    match tokio::time::timeout(PAIR_ATTEMPT_BUDGET, attempt).await {
        Ok(result) => result,
        Err(_) => Err(MyError::Offline(
            "Kopplung: Zeitbudget für alle Adressen überschritten".into(),
        )),
    }
}

/// Bereinigt Adresskandidaten aus einem Kopplungs-Code: Syntaxfehler und Port 0
/// fallen raus, ebenso Duplikate; die Zahl ist gedeckelt. Die eigene Adresse
/// fällt ebenfalls raus — außer es bleibt sonst nichts übrig, denn zwei
/// Installationen auf derselben Maschine koppeln sich über deren LAN-Adresse.
/// Die Reihenfolge bleibt in jedem Fall erhalten.
pub fn sanitize_candidates(
    candidates: impl IntoIterator<Item = String>,
) -> Vec<String> {
    let own = local_ips();
    let mut seen: Vec<std::net::SocketAddr> = Vec::new();
    let mut result = Vec::new();
    let mut own_fallback = Vec::new();
    for candidate in candidates.into_iter().take(MAX_PAIR_CANDIDATES * 4) {
        let Ok(sock) = candidate.parse::<std::net::SocketAddr>() else {
            continue;
        };
        if sock.port() == 0 || seen.contains(&sock) {
            continue;
        }
        seen.push(sock);
        if own.contains(&sock.ip().to_canonical()) {
            own_fallback.push(candidate);
        } else if result.len() < MAX_PAIR_CANDIDATES {
            result.push(candidate);
        }
    }
    if result.is_empty() {
        own_fallback.truncate(MAX_PAIR_CANDIDATES);
        return own_fallback;
    }
    result
}

/// Alle lokalen IPs (jedes Interface plus Loopback) für den Selbst-Filter.
fn local_ips() -> Vec<std::net::IpAddr> {
    let mut ips: Vec<std::net::IpAddr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .map(|i| i.addr.ip().to_canonical())
        .collect();
    ips.push(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
    ips
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_round_trip() {
        let p = PairPayload {
            device_id: "did-1".to_string(),
            fingerprint: "abc123".to_string(),
            token: "tok-1".to_string(),
            addr: "192.168.1.5:40000".to_string(),
            addrs: Vec::new(),
            name: None,
            platform: None,
        };
        assert_eq!(parse_payload(&build_payload(&p)).unwrap(), p);
    }

    /// Zusätzliche Adressen überleben Formatierung + Parsen; `addr` bleibt das
    /// erste Feld, damit ältere Scanner weiter funktionieren.
    #[test]
    fn payload_round_trip_with_alternate_addrs() {
        let p = PairPayload {
            device_id: "did-1".to_string(),
            fingerprint: "abc123".to_string(),
            token: "tok-1".to_string(),
            addr: "192.168.5.231:42719".to_string(),
            addrs: vec![
                "192.168.124.1:42719".to_string(),
                "10.0.0.7:42719".to_string(),
            ],
            name: None,
            platform: None,
        };
        let code = build_payload(&p);
        let parsed = parse_payload(&code).unwrap();
        assert_eq!(parsed, p);
        assert_eq!(parsed.addrs.len(), 2);
        assert_eq!(parsed.addrs[0], "192.168.124.1:42719");
    }

    /// Kein Kandidat: das Feld entfällt (der Code bleibt schlank).
    #[test]
    fn build_payload_omits_empty_addrs() {
        let p = PairPayload {
            device_id: "did-1".to_string(),
            fingerprint: "abc123".to_string(),
            token: "tok-1".to_string(),
            addr: "192.168.1.5:40000".to_string(),
            addrs: Vec::new(),
            name: None,
            platform: None,
        };
        assert!(!build_payload(&p).contains("addrs="));
    }

    #[tokio::test]
    async fn try_addrs_falls_through_unreachable_candidates() {
        let addrs = vec!["10.0.0.1:1".to_string(), "10.0.0.2:2".to_string()];
        let (value, used) = try_addrs(&addrs, |addr| async move {
            if addr == "10.0.0.1:1" {
                Err(MyError::Offline("refused".into()))
            } else {
                Ok(addr.to_string())
            }
        })
        .await
        .unwrap();
        assert_eq!(value, "10.0.0.2:2");
        assert_eq!(used, "10.0.0.2:2");
    }

    /// Erst wenn alle Kandidaten unerreichbar sind, kommt der Fehler zurück;
    /// ein echter Protokollfehler bricht dagegen sofort ab.
    #[tokio::test]
    async fn try_addrs_reports_failure_only_after_all_candidates() {
        let err = try_addrs(
            &["10.0.0.1:1".to_string(), "10.0.0.2:2".to_string()],
            |_| async { Err::<(), _>(MyError::Offline("refused".into())) },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, MyError::Offline(_)));

        let err = try_addrs(&["10.0.0.1:1".to_string()], |_| async {
            Err::<(), _>(MyError::Validation("bad token".into()))
        })
        .await
        .unwrap_err();
        assert!(matches!(err, MyError::Validation(_)));

        // Ein Protokollfehler bricht sofort ab: der zweite Kandidat bleibt unberührt.
        let tried = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = tried.clone();
        let err = try_addrs(
            &["10.0.0.1:1".to_string(), "10.0.0.2:2".to_string()],
            move |_| {
                let counter = counter.clone();
                async move {
                    counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Err::<(), _>(MyError::Validation("bad token".into()))
                }
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, MyError::Validation(_)));
        assert_eq!(
            tried.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "nur der erste Kandidat wird probiert"
        );
    }

    /// Kandidaten werden bereinigt: Syntaxfehler, Port 0, Duplikate und eigene
    /// Adressen fallen raus; Reihenfolge und Deckel bleiben.
    #[test]
    fn sanitize_candidates_drops_unusable_entries() {
        let sanitized = sanitize_candidates(
            [
                "kaputt",
                "192.168.124.9:0",
                "127.0.0.1:42719",
                "192.168.124.9:42719",
                "192.168.124.9:42719",
                "192.168.124.10:42719",
                "192.168.124.11:42719",
                "192.168.124.12:42719",
                "192.168.124.13:42719",
                "192.168.124.14:42719",
                "192.168.124.15:42719",
                "192.168.124.16:42719",
            ]
            .map(str::to_string),
        );

        assert_eq!(sanitized[0], "192.168.124.9:42719", "erster brauchbarer");
        assert_eq!(sanitized.len(), 8, "gedeckelt");
        assert_eq!(
            sanitized
                .iter()
                .filter(|c| *c == "192.168.124.9:42719")
                .count(),
            1,
            "Duplikat gefiltert"
        );
        assert!(
            !sanitized.iter().any(|c| c.ends_with(":0")),
            "Port 0 gefiltert"
        );
        assert!(
            !sanitized.contains(&"127.0.0.1:42719".to_string()),
            "eigene Adresse gefiltert"
        );
    }

    /// Enthält der Code nur die eigene Adresse, bleibt sie als Notnagel erhalten
    /// (zwei Installationen auf einer Maschine koppeln sich so).
    #[test]
    fn sanitize_candidates_keeps_the_own_address_as_a_last_resort() {
        assert_eq!(
            sanitize_candidates(["127.0.0.1:42719".to_string()]),
            vec!["127.0.0.1:42719".to_string()]
        );
    }

    /// Sonderzeichen im Namen überleben die Kodierung (`&`, `=`, Leerzeichen).
    #[test]
    fn payload_round_trip_encodes_special_characters() {
        let p = PairPayload {
            device_id: "did-1".to_string(),
            fingerprint: "abc123".to_string(),
            token: "tok-1".to_string(),
            addr: "192.168.1.5:40000".to_string(),
            addrs: Vec::new(),
            name: Some("Tim's Näh & Strick = 2".to_string()),
            platform: Some("linux".to_string()),
        };
        let code = build_payload(&p);
        assert!(!code.contains("Näh &"), "roh kodiert: {code}");
        assert_eq!(parse_payload(&code).unwrap(), p);
    }

    /// Alte Codes ohne `name`/`platform` bleiben lesbar.
    #[test]
    fn parse_legacy_payload_without_labels() {
        let payload = parse_payload(
            "ironthread://pair?v=1&did=did-1&fp=abc123&tok=tok-1\
             &addr=192.168.1.5:40000",
        )
        .unwrap();
        assert_eq!(payload.name, None);
        assert_eq!(payload.platform, None);
        assert!(payload.addrs.is_empty());
    }

    #[test]
    fn parse_rejects_foreign_input() {
        assert!(parse_payload("https://example.com").is_err());
        assert!(parse_payload("ironthread://pair?did=1").is_err());
    }

    #[test]
    fn code_from_url_accepts_pairing_link() {
        let code = "ironthread://pair?v=1&did=did-1&fp=abc123&tok=tok-1&addr=192.168.1.5:40000";
        let url = tauri::Url::parse(code).unwrap();
        assert_eq!(code_from_url(&url).as_deref(), Some(code));
    }

    #[test]
    fn code_from_url_rejects_other_urls() {
        for raw in [
            "https://example.com/pair",
            "ironthread://other",
            "file:///tmp/pattern.pdf",
        ] {
            let url = tauri::Url::parse(raw).unwrap();
            assert!(code_from_url(&url).is_none(), "{raw}");
        }
    }

    #[test]
    fn sas_is_symmetric_and_numeric() {
        let a = sas("aaa", "bbb", "tok-1");
        assert_eq!(a, sas("bbb", "aaa", "tok-1"));
        assert_eq!(a.len(), 6);
        assert!(a.chars().all(|c| c.is_ascii_digit()));
    }

    /// Das Einmal-Token geht in die Ableitung ein — feste Vektoren statt
    /// Zufallstoken: `sha256(min‖max‖token)`, erste 8 Hexzeichen, mod 1_000_000.
    /// (Zwei zufällige Token können dieselben sechs Ziffern ergeben.)
    #[test]
    fn sas_is_bound_to_the_pairing_token() {
        assert_eq!(sas("aaa", "bbb", "tok-1"), "044326");
        assert_eq!(sas("aaa", "bbb", "tok-2"), "055909");
        // Ohne Token kommt genau der alte, gerätefeste Wert heraus.
        assert_eq!(sas("aaa", "bbb", ""), "945641");
        assert_eq!(
            sas("bbb", "aaa", "tok-1"),
            "044326",
            "Reihenfolge irrelevant"
        );
    }

    fn ip(value: &str) -> std::net::IpAddr {
        value.parse().unwrap()
    }

    fn candidates(pairs: &[(&str, &str)]) -> Vec<(String, std::net::IpAddr)> {
        pairs.iter().map(|(n, a)| (n.to_string(), ip(a))).collect()
    }

    #[test]
    fn select_lan_ip_prefers_wifi_and_skips_vpn() {
        let found = select_lan_ip(candidates(&[
            ("utun3", "10.6.0.3"),
            ("awdl0", "169.254.10.1"),
            ("lo0", "127.0.0.1"),
            ("en1", "fe80::1"),
            ("en0", "192.168.1.42"),
        ]));
        assert_eq!(found, Some(ip("192.168.1.42")));
    }

    #[test]
    fn select_lan_ip_falls_back_to_first_remaining() {
        let found = select_lan_ip(candidates(&[
            ("utun0", "10.6.0.3"),
            ("rmnet_data0", "10.0.2.15"),
            ("wlan9", "10.0.3.15"),
        ]));
        assert_eq!(found, Some(ip("10.0.3.15")));
    }

    #[test]
    fn select_lan_ip_rejects_unusable_candidates() {
        let found = select_lan_ip(candidates(&[
            ("lo", "127.0.0.1"),
            ("eth0", "169.254.5.6"),
            ("ppp0", "192.168.9.9"),
        ]));
        assert_eq!(found, None);
    }
}
