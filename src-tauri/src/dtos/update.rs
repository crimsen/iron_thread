//! "Newer version available" hint for non-Windows platforms.
//!
//! Only Windows has the signature-verified in-app updater. Everywhere else
//! (Linux/macOS desktop, Android, iOS) the app fetches the same static manifest
//! the updater uses and only shows a hint with a fixed download link — no
//! download, no install, no signature. The link is a constant in the frontend,
//! never read from the manifest (a remote-controlled URL would be a phishing
//! vector).

use std::time::Duration;

use serde::Serialize;

/// The static manifest GitHub Pages serves (identical to the updater endpoint).
pub const MANIFEST_URL: &str =
    "https://crimsen.github.io/iron_thread/updates/windows/latest.json";
/// Upper bound for the whole request. The hint is a nicety, never worth waiting.
const TIMEOUT: Duration = Duration::from_secs(8);

/// A newer release than the running build. `notes` is plain text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpdateHint {
    pub version: String,
    pub notes: Option<String>,
}

/// Top-level fields of the manifest we care about (`platforms`/`pub_date` ignored).
#[derive(serde::Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    notes: Option<String>,
}

/// Parse `(numeric parts, optional pre-release)` out of `1.3.0`, `v1.3.0`,
/// `1.3.0-beta.1` or `1.3.0+build`. Non-numeric segments count as `0`.
fn parse_version(version: &str) -> (Vec<u64>, Option<String>) {
    let version = version.trim().trim_start_matches('v');
    let (core, pre) = match version.split_once('-') {
        Some((core, pre)) => {
            (core, Some(pre.split('+').next().unwrap_or(pre).to_string()))
        }
        None => (version.split('+').next().unwrap_or(version), None),
    };
    let numbers = core
        .split('.')
        .map(|part| part.trim().parse::<u64>().unwrap_or(0))
        .collect();
    (numbers, pre)
}

/// Whether `candidate` is strictly newer than `current`. Missing numeric parts
/// count as `0`; a release outranks a pre-release of the same numbers.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (candidate_numbers, candidate_pre) = parse_version(candidate);
    let (current_numbers, current_pre) = parse_version(current);
    let len = candidate_numbers.len().max(current_numbers.len());
    for index in 0..len {
        let candidate_part = candidate_numbers.get(index).copied().unwrap_or(0);
        let current_part = current_numbers.get(index).copied().unwrap_or(0);
        if candidate_part != current_part {
            return candidate_part > current_part;
        }
    }
    match (candidate_pre, current_pre) {
        (None, None) => false,
        (None, Some(_)) => true,
        (Some(_), None) => false,
        (Some(candidate), Some(current)) => candidate > current,
    }
}

/// Read the manifest body into a hint, or `None` on unparsable JSON / empty version.
pub fn parse_manifest(bytes: &[u8]) -> Option<UpdateHint> {
    let manifest: Manifest = serde_json::from_slice(bytes).ok()?;
    if manifest.version.trim().is_empty() {
        return None;
    }
    Some(UpdateHint {
        version: manifest.version,
        notes: manifest.notes,
    })
}

/// The manifest body as a hint, but only when it is strictly newer than `current`.
pub fn hint_from_manifest(bytes: &[u8], current: &str) -> Option<UpdateHint> {
    let hint = parse_manifest(bytes)?;
    is_newer(&hint.version, current).then_some(hint)
}

/// Fetch `url` and return the newer version, or `None` on any failure (offline,
/// bad status, bad JSON, not newer). Never panics, never blocks startup.
///
/// `url` is a parameter so the fetch path has a test seam; callers pass
/// [`MANIFEST_URL`]. The program-wide rustls provider installed in `run()` covers
/// `reqwest`'s `rustls-no-provider` build on mobile.
pub async fn fetch_hint(url: &str, current: &str) -> Option<UpdateHint> {
    let client = reqwest::Client::builder()
        .connect_timeout(TIMEOUT)
        .timeout(TIMEOUT)
        .user_agent(concat!("IronThread/", env!("CARGO_PKG_VERSION")))
        .build()
        .ok()?;
    let body = client
        .get(url)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .bytes()
        .await
        .ok()?;
    hint_from_manifest(&body, current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_equal_and_older_versions() {
        assert!(is_newer("1.3.0", "1.2.0"));
        assert!(is_newer("1.2.1", "1.2.0"));
        assert!(is_newer("2.0.0", "1.9.9"));
        assert!(is_newer("1.2.0.1", "1.2"));
        assert!(!is_newer("1.2.0", "1.2.0"));
        assert!(!is_newer("1.2.0", "1.3.0"));
        assert!(!is_newer("1.2", "1.2.0"));
    }

    #[test]
    fn a_prerelease_is_lower_than_its_release() {
        assert!(!is_newer("1.3.0-beta", "1.3.0"));
        assert!(is_newer("1.3.0", "1.3.0-beta"));
        assert!(!is_newer("1.3.0-beta", "1.3.0-rc"));
        // A newer pre-release still outranks an older numeric release.
        assert!(is_newer("1.3.0-beta", "1.2.0"));
    }

    #[test]
    fn tolerates_a_leading_v_and_build_metadata() {
        assert!(is_newer("v1.3.0", "1.2.0"));
        assert!(is_newer("1.3.0+build.5", "1.2.0"));
        assert!(!is_newer("1.2.0+build.5", "1.2.0"));
    }

    #[test]
    fn parses_version_and_notes_from_the_manifest() {
        let hint = parse_manifest(
            br#"{"version":"1.3.0","notes":"Fehler behoben","pub_date":"2026-01-01T00:00:00Z","platforms":{}}"#,
        )
        .unwrap();
        assert_eq!(hint.version, "1.3.0");
        assert_eq!(hint.notes.as_deref(), Some("Fehler behoben"));

        // Notes are optional.
        let without = parse_manifest(br#"{"version":"1.3.0"}"#).unwrap();
        assert_eq!(without.version, "1.3.0");
        assert_eq!(without.notes, None);

        // Missing/empty version or broken JSON → no hint.
        assert!(parse_manifest(br#"{"notes":"x"}"#).is_none());
        assert!(parse_manifest(br#"{"version":"  "}"#).is_none());
        assert!(parse_manifest(b"not json").is_none());
    }

    #[test]
    fn hint_is_only_returned_for_a_newer_manifest() {
        let manifest = br#"{"version":"1.3.0","notes":"neu"}"#;
        assert!(hint_from_manifest(manifest, "1.2.0").is_some());
        assert!(hint_from_manifest(manifest, "1.3.0").is_none());
        assert!(hint_from_manifest(manifest, "1.4.0").is_none());
    }

    /// `run()` installs the process-wide rustls provider; a test client needs it too.
    fn ensure_tls_provider() {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }

    /// One-shot HTTP server on an ephemeral port replying with `body`.
    fn serve_once(body: &'static str) -> String {
        use std::io::{Read, Write};

        let listener =
            std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 1024];
                let _ = stream.read(&mut request);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body.as_bytes());
                let _ = stream.flush();
            }
        });
        format!("http://{addr}/latest.json")
    }

    #[tokio::test]
    async fn fetches_and_returns_a_newer_hint_only() {
        ensure_tls_provider();
        let url = serve_once(r#"{"version":"1.3.0","notes":"neu"}"#);
        let hint = fetch_hint(&url, "1.2.0").await.unwrap();
        assert_eq!(hint.version, "1.3.0");
        assert_eq!(hint.notes.as_deref(), Some("neu"));
    }

    /// Offline / unreachable server must be silent (`None`), never an error.
    #[tokio::test]
    async fn a_failed_fetch_is_silent() {
        ensure_tls_provider();
        let hint = fetch_hint("http://127.0.0.1:1/latest.json", "1.0.0").await;
        assert!(hint.is_none());
    }
}
