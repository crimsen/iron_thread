//! Sync-Engine: Medien-Abgleich (Option B, transportneutral).
//!
//! Dateien sind content-addressed über ihren UUID-Dateinamen. Nach dem
//! Metadaten-Abgleich fordert jede Seite die fehlenden Dateien an; die Bytes
//! werden über den SHA-256 geprüft und erst dann abgelegt. Hier nur die
//! Primitive — kein Transport, kein Dateisystem-Seiteneffekt außer dem Lesen.
//!
//! Spezifikation: `.opencode/DESIGN-sync-optionB.md`.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use sea_orm::{ConnectionTrait, DbBackend, Statement};

use crate::error::MyError;
use crate::sync::sha256_hex;

/// Prüft einen relativen Medienpfad und hängt ihn an `data_dir`.
///
/// Der Pfad kommt von der Gegenseite (URL) oder aus der DB und darf das
/// Datenverzeichnis nie verlassen: leer, absolut, `..` oder Präfixe werden
/// abgelehnt. Defense in depth: einen bereits existierenden Pfad kanonisieren
/// und gegen das kanonisierte `data_dir` prüfen (fängt Symlinks).
pub fn safe_media_path(data_dir: &Path, relative: &str) -> Option<PathBuf> {
    let rel = Path::new(relative);
    if relative.is_empty() || rel.is_absolute() {
        return None;
    }
    if !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return None;
    }
    let path = data_dir.join(rel);

    if let Ok(root) = data_dir.canonicalize() {
        let probe = if path.exists() {
            Some(path.as_path())
        } else {
            path.parent().filter(|p| p.exists())
        };
        if let Some(probe) = probe {
            match probe.canonicalize() {
                Ok(real) if real.starts_with(&root) => {}
                _ => return None,
            }
        }
    }
    Some(path)
}

/// Die einzigen Unterverzeichnisse, in denen die App Medien ablegt
/// (`saveFileToDisk`/`takePhotoToDisk`, `pattern`-PDFs, Personen-Fotos).
const MEDIA_DIRS: [&str; 5] =
    ["fabric", "project", "pattern", "person", "knowledge"];

/// Ist `relative` ein Pfad, den die App selbst als Medium verwaltet?
///
/// Nur `fabric/…`, `project/…`, `pattern/…`, `person/…` und `knowledge/…` — nie
/// `device-key.pem`, `device-cert.pem`, `device-id`, `iron_thread.db` oder
/// Ausbrüche.
pub fn is_managed_media_path(relative: &str) -> bool {
    let rel = Path::new(relative);
    if relative.is_empty() || rel.is_absolute() {
        return false;
    }
    let mut parts = rel.components();
    let Some(Component::Normal(first)) = parts.next() else {
        return false;
    };
    MEDIA_DIRS.iter().any(|d| first == std::ffi::OsStr::new(d))
        && parts.all(|c| matches!(c, Component::Normal(_)))
}

/// Alle von `file`-Zeilen referenzierten relativen Pfade (Originale + Vorschauen).
pub async fn referenced_media_set<C: ConnectionTrait>(
    db: &C,
) -> Result<HashSet<String>, MyError> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT path, preview_path FROM file".to_owned(),
        ))
        .await?;
    let mut set: HashSet<String> = HashSet::new();
    for row in rows {
        let path: String = row.try_get_by_index(0)?;
        set.insert(path);
        let preview: Option<String> = row.try_get_by_index(1)?;
        if let Some(p) = preview {
            set.insert(p);
        }
    }
    Ok(set)
}

/// Nur verwaltete **und** von der eigenen DB referenzierte Medien — fail closed.
pub async fn is_referenced_media<C: ConnectionTrait>(
    db: &C,
    relative: &str,
) -> Result<bool, MyError> {
    Ok(is_managed_media_path(relative)
        && referenced_media_set(db).await?.contains(relative))
}

/// Alle von `file`-Zeilen referenzierten relativen Pfade (Originale + Vorschauen),
/// dedupliziert und sortiert.
pub async fn referenced_media<C: ConnectionTrait>(
    db: &C,
) -> Result<Vec<String>, MyError> {
    let mut all: Vec<String> =
        referenced_media_set(db).await?.into_iter().collect();
    all.sort();
    Ok(all)
}

/// Die referenzierten Pfade, die unter `data_dir` **fehlen** — also vom Peer
/// angefordert werden müssen. Unerlaubte Pfade (aus der DB) werden verworfen.
pub fn missing_media(
    data_dir: &Path,
    referenced: &[String],
) -> Result<Vec<String>, MyError> {
    let mut missing = Vec::new();
    for relative in referenced.iter().filter(|path| is_managed_media_path(path))
    {
        let Some(path) = safe_media_path(data_dir, relative) else {
            return Err(MyError::Validation(format!(
                "unsafe media path {relative}"
            )));
        };
        match std::fs::metadata(path) {
            Ok(meta) if meta.is_file() => (),
            Ok(_) => {
                return Err(MyError::Validation(format!(
                    "non-file media path {relative}"
                )))
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                missing.push(relative.clone())
            }
            Err(err) => return Err(err.into()),
        }
    }
    Ok(missing)
}

pub async fn pending_media_count(
    db: &sea_orm::DatabaseConnection,
    dir: &Path,
) -> Result<usize, MyError> {
    Ok(missing_media(dir, &referenced_media(db).await?)?.len())
}

/// SHA-256 (hex) einer Datei.
pub fn file_hash(path: &Path) -> std::io::Result<String> {
    Ok(sha256_hex(&std::fs::read(path)?))
}

/// Prüft übertragene Bytes gegen den erwarteten SHA-256 (hex).
pub fn verify_media(bytes: &[u8], expected_hex: &str) -> bool {
    sha256_hex(bytes) == expected_hex
}

/// Legt empfangene Medienbytes ab — **erst nach** erfolgreicher Hash-Prüfung,
/// nur für verwaltete Medienpfade, atomar (Temp + Rename) und **ohne** eine
/// vorhandene Datei zu ersetzen.
pub fn store_media(
    data_dir: &Path,
    relative: &str,
    bytes: &[u8],
    expected_hex: &str,
) -> Result<(), MyError> {
    if !verify_media(bytes, expected_hex) {
        return Err(MyError::Validation(format!(
            "media hash mismatch for {relative}"
        )));
    }
    if !is_managed_media_path(relative) {
        return Err(MyError::Validation(format!(
            "unmanaged media path {relative}"
        )));
    }
    let path = safe_media_path(data_dir, relative).ok_or_else(|| {
        MyError::Validation(format!("unsafe media path {relative}"))
    })?;
    if crate::dtos::knowledge::is_knowledge_media(relative) {
        crate::dtos::knowledge::validate_media_bytes(relative, bytes)?;
    }
    if path.is_file() {
        // Nie überschreiben: gleicher Inhalt ist ein No-op, anderer ein Fehler.
        return if file_hash(&path)? == expected_hex {
            Ok(())
        } else {
            Err(MyError::Validation(format!(
                "media exists with different content {relative}"
            )))
        };
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // Eindeutiger Temp-Name im Zielverzeichnis, damit parallele Übertragungen
    // sich nicht dieselbe `.part`-Datei teilen; Rename ist atomar.
    let tmp = path.with_file_name(format!(".{}.part", uuid::Uuid::new_v4()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bekannter SHA-256-Testwert.
    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    /// Hash-Prüfung akzeptiert nur passende Bytes.
    #[test]
    fn verify_media_checks_hash() {
        assert!(verify_media(
            b"abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        ));
        assert!(!verify_media(b"abc", "deadbeef"));
    }

    #[test]
    fn knowledge_sync_rejects_mismatched_media_even_with_a_valid_hash() {
        let dir = std::env::temp_dir()
            .join(format!("knowledge-sync-media-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = "knowledge/01234567-89ab-4cde-8f01-234567890abc.pdf";
        let invalid = b"<html>not a PDF</html>";
        assert!(store_media(&dir, path, invalid, &sha256_hex(invalid)).is_err());
        assert!(!dir.join(path).exists());
        let pdf = b"%PDF-1.4\nknowledge fixture\n%%EOF";
        store_media(&dir, path, pdf, &sha256_hex(pdf)).unwrap();
        assert_eq!(std::fs::read(dir.join(path)).unwrap(), pdf);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Referenzierte Pfade werden gesammelt; fehlende werden erkannt.
    #[tokio::test]
    async fn referenced_and_missing_media() {
        use migration::MigratorTrait;
        use sea_orm::{ConnectOptions, Database};

        let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        migration::Migrator::up(&db, None).await.unwrap();
        crate::database::ensure_local_device(&db).await.unwrap();
        db.execute_unprepared(
            "INSERT INTO fabric (id, name) VALUES ('f', 'F')",
        )
        .await
        .unwrap();
        db.execute_unprepared(
            "INSERT INTO file (id, path, preview_path, fabric_id, is_main) \
             VALUES ('x', 'fabric/a.jpg', 'fabric/a.preview.jpg', 'f', 1)",
        )
        .await
        .unwrap();

        let referenced = referenced_media(&db).await.unwrap();
        assert_eq!(
            referenced,
            vec![
                "fabric/a.jpg".to_string(),
                "fabric/a.preview.jpg".to_string()
            ]
        );

        let dir = std::env::temp_dir()
            .join(format!("it-media-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("fabric")).unwrap();
        assert_eq!(
            missing_media(&dir, &referenced).unwrap().len(),
            2,
            "beide fehlen"
        );

        std::fs::write(dir.join("fabric/a.jpg"), b"x").unwrap();
        assert_eq!(
            missing_media(&dir, &referenced).unwrap(),
            vec!["fabric/a.preview.jpg".to_string()]
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Nur `fabric`/`project`/`pattern`/`person`/`knowledge` sind Medien — nie Schlüssel, ID
    /// oder DB.
    #[test]
    fn managed_media_paths_only() {
        assert!(is_managed_media_path("fabric/a.jpg"));
        assert!(is_managed_media_path("fabric/a.preview.jpg"));
        assert!(is_managed_media_path("project/p.jpg"));
        assert!(is_managed_media_path("pattern/p.pdf"));
        assert!(is_managed_media_path("person/p.jpg"));
        assert!(is_managed_media_path("knowledge/k.pdf"));
        assert!(is_managed_media_path("knowledge/k.thumb.png"));
        for bad in [
            "",
            "device-key.pem",
            "device-cert.pem",
            "device-id",
            "iron_thread.db",
            "settings.json",
            "/fabric/a.jpg",
            "../fabric/a.jpg",
            "fabric/../../device-key.pem",
            "fabric/../device-key.pem",
            "other/a.jpg",
            "fabrics/a.jpg",
            "knowledge/../device-key.pem",
        ] {
            assert!(!is_managed_media_path(bad), "{bad} ist kein Medium");
        }
    }

    /// Ablage überschreibt nie: gleicher Inhalt ist ein No-op, anderer ein
    /// Fehler; Identitätsdateien bleiben unerreichbar.
    #[test]
    fn store_media_never_overwrites() {
        let dir = std::env::temp_dir()
            .join(format!("it-store-{}", uuid::Uuid::new_v4()));
        let sha_one = sha256_hex(b"one");

        store_media(&dir, "fabric/a.jpg", b"one", &sha_one).unwrap();
        store_media(&dir, "fabric/a.jpg", b"one", &sha_one).unwrap(); // No-op
        assert!(
            store_media(&dir, "fabric/a.jpg", b"two", &sha256_hex(b"two"))
                .is_err(),
            "vorhandene Datei nicht ersetzen"
        );
        assert_eq!(std::fs::read(dir.join("fabric/a.jpg")).unwrap(), b"one");

        assert!(
            store_media(&dir, "device-key.pem", b"x", &sha256_hex(b"x"))
                .is_err(),
            "Identitätsdateien sind keine Medien"
        );
        assert!(!dir.join("device-key.pem").exists());
        let leftovers = std::fs::read_dir(dir.join("fabric"))
            .unwrap()
            .filter(|e| {
                e.as_ref().unwrap().path().extension()
                    == Some(std::ffi::OsStr::new("part"))
            })
            .count();
        assert_eq!(leftovers, 0, "keine Temp-Reste");

        std::fs::remove_dir_all(&dir).ok();
    }

    /// Medienpfade dürfen das Datenverzeichnis nicht verlassen.
    #[test]
    fn safe_media_path_rejects_escapes() {
        let base = std::env::temp_dir()
            .join(format!("it-safe-{}", uuid::Uuid::new_v4()));
        let dir = base.join("data");
        std::fs::create_dir_all(&dir).unwrap();

        assert_eq!(
            safe_media_path(&dir, "fabric/a.jpg"),
            Some(dir.join("fabric/a.jpg"))
        );
        assert!(safe_media_path(&dir, "").is_none(), "leer");
        assert!(safe_media_path(&dir, "/etc/passwd").is_none(), "absolut");
        assert!(safe_media_path(&dir, "../evil").is_none(), "..");
        assert!(
            safe_media_path(&dir, "fabric/../../evil").is_none(),
            ".. in der Mitte"
        );
        assert!(
            store_media(&dir, "../evil", b"abc", &sha256_hex(b"abc")).is_err(),
            "Ablage lehnt unerlaubte Pfade ab"
        );
        assert!(!base.join("evil").exists());

        std::fs::remove_dir_all(&base).ok();
    }
}
