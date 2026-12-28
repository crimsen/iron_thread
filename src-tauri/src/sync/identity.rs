//! Geräte-Identität (Transport, Option B).
//!
//! Beim ersten Start wird einmalig ein selbstsigniertes Zertifikat samt
//! Schlüssel im App-Datenverzeichnis erzeugt. Die **Geräte-ID** ist der
//! SHA-256 des Zertifikats (hex) — sie identifiziert das Gerät stabil und wird
//! beim Koppeln gepinnt (kein CA nötig).
//!
//! Spezifikation: `.opencode/DESIGN-sync-optionB.md` (Transport-Abschnitt).

use std::path::Path;

use crate::error::MyError;
use crate::sync::sha256_hex;

/// Die eigene, dauerhafte Geräte-Identität.
#[derive(Clone, Debug)]
pub struct DeviceIdentity {
    pub cert_pem: String,
    pub key_pem: String,
    /// SHA-256 (hex) über das Zertifikat — die Geräte-ID.
    pub fingerprint: String,
}

const CERT_FILE: &str = "device-cert.pem";
const KEY_FILE: &str = "device-key.pem";
const ID_FILE: &str = "device-id";

/// Lädt die Identität aus `dir` oder erzeugt sie einmalig.
pub fn load_or_create(dir: &Path) -> Result<DeviceIdentity, MyError> {
    let cert_path = dir.join(CERT_FILE);
    let key_path = dir.join(KEY_FILE);
    let id_path = dir.join(ID_FILE);

    if cert_path.is_file() && key_path.is_file() && id_path.is_file() {
        return Ok(DeviceIdentity {
            cert_pem: std::fs::read_to_string(&cert_path)?,
            key_pem: std::fs::read_to_string(&key_path)?,
            fingerprint: std::fs::read_to_string(&id_path)?.trim().to_string(),
        });
    }

    let identity = generate()?;
    std::fs::create_dir_all(dir)?;
    std::fs::write(&cert_path, &identity.cert_pem)?;
    write_private(&key_path, &identity.key_pem)?;
    std::fs::write(&id_path, &identity.fingerprint)?;
    Ok(identity)
}

/// Erzeugt ein neues, selbstsigniertes Geräte-Zertifikat (ECDSA/SHA-256).
fn generate() -> Result<DeviceIdentity, MyError> {
    let key_pair = rcgen::KeyPair::generate().map_err(gen_err)?;
    let mut params =
        rcgen::CertificateParams::new(Vec::new()).map_err(gen_err)?;
    params
        .distinguished_name
        .push(rcgen::DnType::CommonName, "Iron Thread Device");
    let cert = params.self_signed(&key_pair).map_err(gen_err)?;
    let cert_pem = cert.pem();
    let fingerprint = sha256_hex(cert.der().as_ref());
    Ok(DeviceIdentity {
        cert_pem,
        key_pem: key_pair.serialize_pem(),
        fingerprint,
    })
}

/// Schreibt eine Datei mit restriktiven Rechten (Schlüssel).
fn write_private(path: &Path, contents: &str) -> Result<(), MyError> {
    std::fs::write(path, contents)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(
            path,
            std::fs::Permissions::from_mode(0o600),
        );
    }
    Ok(())
}

fn gen_err(e: rcgen::Error) -> MyError {
    MyError::Validation(format!("cert generation failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("it-id-{}", uuid::Uuid::new_v4()))
    }

    /// Erzeugt eine stabile Geräte-ID und lädt dieselbe danach wieder.
    #[test]
    fn creates_stable_fingerprint_and_reloads() {
        let dir = temp_dir();
        let first = load_or_create(&dir).unwrap();
        assert_eq!(first.fingerprint.len(), 64, "SHA-256 hex");
        assert!(first.fingerprint.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(first.cert_pem.contains("BEGIN CERTIFICATE"));
        assert!(first.key_pem.contains("PRIVATE KEY"));

        let again = load_or_create(&dir).unwrap();
        assert_eq!(
            first.fingerprint, again.fingerprint,
            "stabil über Neustarts"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Zwei Geräte haben unterschiedliche Identitäten.
    #[test]
    fn different_devices_have_different_ids() {
        let a = load_or_create(&temp_dir()).unwrap();
        let b = load_or_create(&temp_dir()).unwrap();
        assert_ne!(a.fingerprint, b.fingerprint);
    }
}
