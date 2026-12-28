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
}

pub const SCHEME: &str = "ironthread";

/// Baut die QR-Zeichenfolge.
pub fn build_payload(p: &PairPayload) -> String {
    format!(
        "{SCHEME}://pair?v=1&did={}&fp={}&tok={}&addr={}",
        p.device_id, p.fingerprint, p.token, p.addr
    )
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
    for field in rest.split('&') {
        let (key, value) = field.split_once('=').unwrap_or((field, ""));
        match key {
            "did" => device_id = Some(value.to_string()),
            "fp" => fingerprint = Some(value.to_string()),
            "tok" => token = Some(value.to_string()),
            "addr" => addr = Some(value.to_string()),
            _ => {}
        }
    }
    Ok(PairPayload {
        device_id: device_id.ok_or_else(|| missing("did"))?,
        fingerprint: fingerprint.ok_or_else(|| missing("fp"))?,
        token: token.ok_or_else(|| missing("tok"))?,
        addr: addr.ok_or_else(|| missing("addr"))?,
    })
}

/// Neues Einmal-Token (128 Bit, hex).
pub fn new_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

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

/// Beste bekannte LAN-Adresse (UDP-Trick — es werden keine Pakete gesendet).
pub fn lan_ip() -> Option<String> {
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
        };
        assert_eq!(parse_payload(&build_payload(&p)).unwrap(), p);
    }

    #[test]
    fn parse_rejects_foreign_input() {
        assert!(parse_payload("https://example.com").is_err());
        assert!(parse_payload("ironthread://pair?did=1").is_err());
    }

    #[test]
    fn sas_is_symmetric_and_numeric() {
        let a = sas("aaa", "bbb");
        assert_eq!(a, sas("bbb", "aaa"));
        assert_eq!(a.len(), 6);
        assert!(a.chars().all(|c| c.is_ascii_digit()));
    }
}
