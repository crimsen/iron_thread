//! Import a pattern PDF from a user-provided public URL.
//!
//! The download runs in Rust (never as base64 over IPC) and streams straight to
//! `$APPDATA/pattern/<uuid>.pdf`, the same directory the frontend writes picked
//! PDFs to. The frontend then renders the thumbnail with the existing helper.
//!
//! Deliberate scope (issue #10): only public links. Login-protected URLs are a
//! separate task and are not handled here.
//!
//! Deliberate limitation: the URL is typed by the user themselves in a local,
//! offline app, so no public-IP/DNS enforcement is done (a LAN URL stays usable).
//! Revisit if URLs ever arrive from an untrusted source.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tauri::{AppHandle, Manager, Url};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

/// Hard cap for a downloaded PDF. Bounds both disk use and the download duration.
pub const MAX_PDF_BYTES: u64 = 50 * 1024 * 1024;
/// The `%PDF-` header may start after a small offset (PDF spec allows it).
const PDF_HEADER_SEARCH_BYTES: usize = 1024;
/// Bytes at the end of the file scanned for the `%%EOF` trailer.
const PDF_TRAILER_SEARCH_BYTES: usize = 2048;
/// Redirects followed at most this many times (each target is re-checked by reqwest).
const MAX_REDIRECTS: usize = 5;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(120);

/// Stable error codes. The frontend maps them to localized, plain-language text;
/// never surface these strings or the URL to the user.
pub const INVALID_URL: &str = "invalid_url";
pub const DOWNLOAD_FAILED: &str = "download_failed";
pub const NOT_PDF: &str = "not_pdf";
pub const TOO_LARGE: &str = "too_large";
pub const SAVE_FAILED: &str = "save_failed";

/// Only plain web links are fetched.
pub fn is_supported_scheme(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

/// Signature/sanity check: a `%PDF-` header near the start and a `%%EOF` trailer
/// near the end. This is NOT a full parse — a truncated file could still pass.
/// shortcut: header+trailer check only; use a PDF parser if stronger validation is needed.
pub fn looks_like_pdf(head: &[u8], tail: &[u8]) -> bool {
    let head = &head[..head.len().min(PDF_HEADER_SEARCH_BYTES)];
    head.windows(5).any(|w| w == b"%PDF-")
        && tail.windows(5).any(|w| w == b"%%EOF")
}

/// Validate a PDF file by its size and head/tail signature.
///
/// Pure seam for the local-file path (the download path keeps its own streaming
/// check). `TooLarge` for an empty or oversized file, `NotPdf` for a bad signature.
pub fn validate_pdf(len: u64, head: &[u8], tail: &[u8]) -> Result<(), String> {
    if len == 0 {
        return Err(NOT_PDF.to_string());
    }
    if len > MAX_PDF_BYTES {
        return Err(TOO_LARGE.to_string());
    }
    if !looks_like_pdf(head, tail) {
        return Err(NOT_PDF.to_string());
    }
    Ok(())
}

/// Directory that holds pattern PDFs (`$APPDATA/pattern`).
fn pattern_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("pattern"))
        .map_err(|_| SAVE_FAILED.to_string())
}

/// Download the PDF behind `url` and store it as `$APPDATA/pattern/<uuid>.pdf`.
/// Returns the absolute path. On any failure nothing is left behind.
pub async fn import_from_url(
    app: &AppHandle,
    url: &str,
) -> Result<String, String> {
    let parsed = Url::parse(url).map_err(|_| INVALID_URL.to_string())?;
    if !is_supported_scheme(&parsed) {
        return Err(INVALID_URL.to_string());
    }

    let dir = pattern_dir(app)?;
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|_| SAVE_FAILED.to_string())?;

    // Same directory as the final file, so the success path is a cheap rename.
    let temp = dir.join(format!(".import-{}.tmp", uuid::Uuid::new_v4()));
    if let Err(code) = download_to(&parsed, &temp, MAX_PDF_BYTES).await {
        let _ = tokio::fs::remove_file(&temp).await;
        return Err(code);
    }

    let final_path = dir.join(format!("{}.pdf", uuid::Uuid::new_v4()));
    if tokio::fs::rename(&temp, &final_path).await.is_err() {
        let _ = tokio::fs::remove_file(&temp).await;
        return Err(SAVE_FAILED.to_string());
    }
    Ok(final_path.to_string_lossy().into_owned())
}

/// Stream the response body into `target`, enforcing the size cap and the PDF check.
/// `max_bytes` is a parameter (not the constant directly) so the cap has a test seam.
async fn download_to(
    url: &Url,
    target: &Path,
    max_bytes: u64,
) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::limited(MAX_REDIRECTS))
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(TOTAL_TIMEOUT)
        .user_agent(concat!("IronThread/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| DOWNLOAD_FAILED.to_string())?;

    let mut response = client
        .get(url.clone())
        .send()
        .await
        .map_err(|_| DOWNLOAD_FAILED.to_string())?;

    if !response.status().is_success() {
        return Err(DOWNLOAD_FAILED.to_string());
    }
    if let Some(length) = response.content_length() {
        if length > max_bytes {
            return Err(TOO_LARGE.to_string());
        }
    }
    // An explicit HTML response is a login/error page, not a PDF.
    let is_html = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.to_ascii_lowercase().contains("text/html"));
    if is_html {
        return Err(NOT_PDF.to_string());
    }

    let mut file = tokio::fs::File::create(target)
        .await
        .map_err(|_| SAVE_FAILED.to_string())?;
    let mut total: u64 = 0;
    let mut head: Vec<u8> = Vec::with_capacity(PDF_HEADER_SEARCH_BYTES);

    loop {
        let chunk = response
            .chunk()
            .await
            .map_err(|_| DOWNLOAD_FAILED.to_string())?;
        let Some(chunk) = chunk else { break };
        total += chunk.len() as u64;
        if total > max_bytes {
            return Err(TOO_LARGE.to_string());
        }
        if head.len() < PDF_HEADER_SEARCH_BYTES {
            let take = (PDF_HEADER_SEARCH_BYTES - head.len()).min(chunk.len());
            head.extend_from_slice(&chunk[..take]);
        }
        file.write_all(&chunk)
            .await
            .map_err(|_| SAVE_FAILED.to_string())?;
    }
    file.flush().await.map_err(|_| SAVE_FAILED.to_string())?;
    drop(file);

    let tail = read_tail(target, PDF_TRAILER_SEARCH_BYTES)
        .await
        .map_err(|_| SAVE_FAILED.to_string())?;
    validate_pdf(total, &head, &tail)?;
    Ok(())
}

/// Read the last `max` bytes of a file.
async fn read_tail(path: &Path, max: usize) -> std::io::Result<Vec<u8>> {
    let mut file = tokio::fs::File::open(path).await?;
    let length = file.metadata().await?.len();
    file.seek(std::io::SeekFrom::Start(length.saturating_sub(max as u64)))
        .await?;
    let mut buffer = Vec::new();
    file.read_to_end(&mut buffer).await?;
    Ok(buffer)
}

/// Read the first `max` bytes of a file.
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
async fn read_head(path: &Path, max: usize) -> std::io::Result<Vec<u8>> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut buffer = vec![0u8; max];
    let read = file.read(&mut buffer).await?;
    buffer.truncate(read);
    Ok(buffer)
}

/// Store a PDF handed over by the OS (`file://` URL) as `$APPDATA/pattern/<uuid>.pdf`
/// and return its absolute path. On any failure nothing is left behind.
///
/// The source is **copied**, not moved: on desktop the URL can point at the user's own
/// file, and the startup orphan cleanup deletes staged files — moving (and then
/// cancelling) would destroy the user's original.
///
/// Only reached on macOS/iOS/Android, where the OS emits `RunEvent::Opened`.
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
pub async fn store_local_pdf(
    app: &AppHandle,
    source: &Path,
) -> Result<String, String> {
    let meta = tokio::fs::metadata(source)
        .await
        .map_err(|_| NOT_PDF.to_string())?;
    if !meta.is_file() {
        return Err(NOT_PDF.to_string());
    }
    let head = read_head(source, PDF_HEADER_SEARCH_BYTES)
        .await
        .map_err(|_| SAVE_FAILED.to_string())?;
    let tail = read_tail(source, PDF_TRAILER_SEARCH_BYTES)
        .await
        .map_err(|_| SAVE_FAILED.to_string())?;
    validate_pdf(meta.len(), &head, &tail)?;

    let dir = pattern_dir(app)?;
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|_| SAVE_FAILED.to_string())?;
    let final_path = dir.join(format!("{}.pdf", uuid::Uuid::new_v4()));
    tokio::fs::copy(source, &final_path)
        .await
        .map_err(|_| SAVE_FAILED.to_string())?;
    Ok(final_path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(value: &str) -> Url {
        Url::parse(value).expect("test url")
    }

    #[test]
    fn accepts_http_and_https_only() {
        assert!(is_supported_scheme(&url("https://example.com/a.pdf")));
        assert!(is_supported_scheme(&url("http://example.com/a.pdf")));
        assert!(!is_supported_scheme(&url("file:///etc/passwd")));
        assert!(!is_supported_scheme(&url("ftp://example.com/a.pdf")));
        assert!(!is_supported_scheme(&url("javascript:alert(1)")));
    }

    #[test]
    fn detects_pdf_header_and_trailer() {
        let pdf: &[u8] = b"%PDF-1.7\n...body...\n%%EOF\n";
        assert!(looks_like_pdf(pdf, pdf));
    }

    #[test]
    fn rejects_html_and_truncated_files() {
        let html: &[u8] = b"<!DOCTYPE html><html>...";
        assert!(!looks_like_pdf(html, html));

        let no_trailer: &[u8] = b"%PDF-1.7\n...body...";
        assert!(!looks_like_pdf(no_trailer, no_trailer));

        let no_header: &[u8] = b"random bytes\n%%EOF\n";
        assert!(!looks_like_pdf(no_header, no_header));
        assert!(!looks_like_pdf(b"", b""));
    }

    #[test]
    fn validate_pdf_checks_size_and_signature() {
        let pdf: &[u8] = b"%PDF-1.7\nbody\n%%EOF\n";
        assert_eq!(validate_pdf(pdf.len() as u64, pdf, pdf), Ok(()));
        // Empty and oversized files are rejected before the signature check.
        assert_eq!(validate_pdf(0, pdf, pdf), Err(NOT_PDF.to_string()));
        assert_eq!(
            validate_pdf(MAX_PDF_BYTES + 1, pdf, pdf),
            Err(TOO_LARGE.to_string())
        );
        // A wrong signature is rejected.
        assert_eq!(
            validate_pdf(pdf.len() as u64, b"nope", b"nope"),
            Err(NOT_PDF.to_string())
        );
    }

    /// `run()` installs the process-wide rustls provider; the test client needs it too.
    fn ensure_tls_provider() {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }

    /// Spawn a one-shot HTTP server on an ephemeral port that replies with `body`.
    fn serve_once(body: Vec<u8>, content_type: &str) -> String {
        use std::io::{Read, Write};

        let listener =
            std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let content_type = content_type.to_string();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 1024];
                let _ = stream.read(&mut request);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
                let _ = stream.flush();
            }
        });
        format!("http://{addr}/a.pdf")
    }

    /// Download via the real code path into a throwaway file and return the bytes.
    async fn fetch(
        link: &str,
        max_bytes: u64,
    ) -> (Result<(), String>, Vec<u8>) {
        let target = std::env::temp_dir().join(format!(
            "iron-thread-import-test-{}.tmp",
            uuid::Uuid::new_v4()
        ));
        let parsed = url(link);
        let result = download_to(&parsed, &target, max_bytes).await;
        let bytes = tokio::fs::read(&target).await.unwrap_or_default();
        let _ = tokio::fs::remove_file(&target).await;
        (result, bytes)
    }

    #[tokio::test]
    async fn downloads_and_keeps_a_pdf() {
        ensure_tls_provider();
        let body = b"%PDF-1.7\n1 0 obj\nendobj\n%%EOF\n".to_vec();
        let (result, bytes) =
            fetch(&serve_once(body.clone(), "application/pdf"), MAX_PDF_BYTES)
                .await;
        assert_eq!(result, Ok(()));
        assert_eq!(bytes, body);
    }

    #[tokio::test]
    async fn rejects_html_oversize_and_non_pdf_bodies() {
        ensure_tls_provider();
        let (html, _) = fetch(
            &serve_once(b"<!DOCTYPE html>".to_vec(), "text/html"),
            MAX_PDF_BYTES,
        )
        .await;
        assert_eq!(html, Err(NOT_PDF.to_string()));

        let (oversize, _) =
            fetch(&serve_once(b"%PDF-1.7".to_vec(), "application/pdf"), 4)
                .await;
        assert_eq!(oversize, Err(TOO_LARGE.to_string()));

        let (empty, _) =
            fetch(&serve_once(Vec::new(), "application/pdf"), MAX_PDF_BYTES)
                .await;
        assert_eq!(empty, Err(NOT_PDF.to_string()));

        let (no_trailer, _) = fetch(
            &serve_once(b"%PDF-1.7 body".to_vec(), "application/pdf"),
            MAX_PDF_BYTES,
        )
        .await;
        assert_eq!(no_trailer, Err(NOT_PDF.to_string()));
    }
}
