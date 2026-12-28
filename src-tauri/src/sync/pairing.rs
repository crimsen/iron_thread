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
    pub addr: String,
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
    let mut name = None;
    let mut platform = None;
    for (key, value) in url::form_urlencoded::parse(rest.as_bytes()) {
        let decode = || value.to_string();
        match key.as_ref() {
            "did" => device_id = Some(decode()),
            "fp" => fingerprint = Some(decode()),
            "tok" => token = Some(decode()),
            "addr" => addr = Some(decode()),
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

/// Kurzer SAS (6 Ziffern) aus beiden Fingerprints — beide Seiten rechnen denselben.
pub fn sas(fingerprint_a: &str, fingerprint_b: &str) -> String {
    let (a, b) = if fingerprint_a <= fingerprint_b {
        (fingerprint_a, fingerprint_b)
    } else {
        (fingerprint_b, fingerprint_a)
    };
    let hash = sha256_hex(format!("{a}{b}").as_bytes());
    let value = u32::from_str_radix(&hash[..8], 16).unwrap_or(0) % 1_000_000;
    format!("{value:06}")
}

/// VPN-/Tunnel-Interfaces: deren Adresse ist im WLAN nicht erreichbar.
fn is_vpn_interface(name: &str) -> bool {
    ["utun", "tun", "tap", "ipsec", "ppp", "awdl", "llw"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// Wählt die LAN-Adresse aus `(ifname, addr)`-Paaren.
///
/// Nur IPv4, ohne Loopback und Link-Local; VPN/Tunnel werden übersprungen.
/// `en*`/`wlan*`/`eth*` gewinnen, sonst der erste brauchbare Vorschlag.
pub fn select_lan_ip(
    candidates: impl IntoIterator<Item = (String, std::net::IpAddr)>,
) -> Option<std::net::IpAddr> {
    let mut fallback = None;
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
            return Some(ip);
        }
        fallback.get_or_insert(ip);
    }
    fallback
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
            name: None,
            platform: None,
        };
        assert_eq!(parse_payload(&build_payload(&p)).unwrap(), p);
    }

    /// Sonderzeichen im Namen überleben die Kodierung (`&`, `=`, Leerzeichen).
    #[test]
    fn payload_round_trip_encodes_special_characters() {
        let p = PairPayload {
            device_id: "did-1".to_string(),
            fingerprint: "abc123".to_string(),
            token: "tok-1".to_string(),
            addr: "192.168.1.5:40000".to_string(),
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
        let a = sas("aaa", "bbb");
        assert_eq!(a, sas("bbb", "aaa"));
        assert_eq!(a.len(), 6);
        assert!(a.chars().all(|c| c.is_ascii_digit()));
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
