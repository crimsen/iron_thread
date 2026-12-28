//! Transport: TLS-Konfigurationen (Option B).
//!
//! - `server_config`: präsentiert das eigene, selbstsignierte Geräte-Zertifikat.
//! - `client_config`: akzeptiert **nur** das beim Koppeln gepinnte Zertifikat
//!   (Abgleich über den SHA-256-Fingerprint). Kein Web-PKI, kein CA.
//!
//! Anbieter ist ausschließlich `ring` (wie im restlichen Projekt).

use std::sync::Arc;

use rustls::client::danger::{
    HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, Error as TlsError, SignatureScheme};

use crate::error::MyError;
use crate::sync::identity::DeviceIdentity;
use crate::sync::sha256_hex;

/// Prüft das Server-Zertifikat gegen den gepinnten Fingerprint (und verifiziert
/// die Handshake-Signatur regulär).
#[derive(Debug)]
struct PinnedVerifier {
    fingerprint: String,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ServerCertVerifier for PinnedVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        if sha256_hex(end_entity.as_ref()) == self.fingerprint {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(TlsError::General("pinned certificate mismatch".into()))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

// Bewusst ring-only (kein aws-lc-rs): der Ring-Provider gilt als „deprecated",
// weil er keine Post-Quanten-Verfahren anbietet. Für den gepinnten LAN-Kanal
// verzichten wir darauf, um keine zweite Krypto-Bibliothek (aws-lc-rs) mitzu-
// ziehen.
#[allow(deprecated)]
fn ring_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Server-Konfiguration mit dem eigenen Geräte-Zertifikat.
pub fn server_config(
    identity: &DeviceIdentity,
) -> Result<Arc<rustls::ServerConfig>, MyError> {
    let certs: Vec<CertificateDer<'static>> =
        rustls_pemfile::certs(&mut identity.cert_pem.as_bytes())
            .collect::<Result<_, _>>()
            .map_err(|e| MyError::Validation(format!("cert parse: {e}")))?;
    let key = rustls_pemfile::private_key(&mut identity.key_pem.as_bytes())
        .map_err(|e| MyError::Validation(format!("key parse: {e}")))?
        .ok_or_else(|| MyError::Validation("no private key".into()))?;

    let config = rustls::ServerConfig::builder_with_provider(ring_provider())
        .with_safe_default_protocol_versions()
        .map_err(validation)?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(validation)?;
    Ok(Arc::new(config))
}

/// Client-Konfiguration, die **nur** das gepinnte Zertifikat akzeptiert.
pub fn client_config(
    pinned_fingerprint: &str,
) -> Result<Arc<rustls::ClientConfig>, MyError> {
    let provider = ring_provider();
    let verifier = Arc::new(PinnedVerifier {
        fingerprint: pinned_fingerprint.to_string(),
        provider: provider.clone(),
    });
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(validation)?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

fn validation(e: rustls::Error) -> MyError {
    MyError::Validation(format!("tls config: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    fn temp_identity(tag: &str) -> DeviceIdentity {
        let dir = std::env::temp_dir()
            .join(format!("it-tls-{tag}-{}", uuid::Uuid::new_v4()));
        crate::sync::identity::load_or_create(&dir).unwrap()
    }

    /// Startet einen TLS-Echo-Server und liefert die Adresse.
    async fn echo_server(config: Arc<rustls::ServerConfig>) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(config);
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    if let Ok(mut tls) = acceptor.accept(stream).await {
                        let mut buf = [0u8; 4];
                        if tls.read_exact(&mut buf).await.is_ok()
                            && &buf == b"ping"
                        {
                            let _ = tls.write_all(b"pong").await;
                        }
                    }
                });
            }
        });
        addr
    }

    /// Verschlüsselte Runde mit korrektem Pinning.
    #[tokio::test]
    async fn tls_round_trip_with_correct_pinning() {
        let server_id = temp_identity("server");
        let addr = echo_server(server_config(&server_id).unwrap()).await;

        let connector = tokio_rustls::TlsConnector::from(
            client_config(&server_id.fingerprint).unwrap(),
        );
        let stream = TcpStream::connect(addr).await.unwrap();
        let name = ServerName::IpAddress(addr.ip().into());
        let mut tls = connector.connect(name, stream).await.unwrap();
        tls.write_all(b"ping").await.unwrap();
        let mut buf = [0u8; 4];
        tls.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"pong");
    }

    /// Ein falscher (nicht gepinnter) Fingerprint wird abgelehnt.
    #[tokio::test]
    async fn wrong_pinned_fingerprint_is_rejected() {
        let server_id = temp_identity("server");
        let other = temp_identity("other");
        let addr = echo_server(server_config(&server_id).unwrap()).await;

        let connector = tokio_rustls::TlsConnector::from(
            client_config(&other.fingerprint).unwrap(),
        );
        let stream = TcpStream::connect(addr).await.unwrap();
        let name = ServerName::IpAddress(addr.ip().into());
        assert!(
            connector.connect(name, stream).await.is_err(),
            "nicht gepinntes Zertifikat wird abgelehnt"
        );
    }
}
