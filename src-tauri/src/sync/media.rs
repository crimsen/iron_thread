//! Sync-Engine: Medien-Abgleich (Option B, transportneutral).
//!
//! Dateien sind content-addressed über ihren UUID-Dateinamen. Nach dem
//! Metadaten-Abgleich fordert jede Seite die fehlenden Dateien an; die Bytes
//! werden über den SHA-256 geprüft und erst dann abgelegt. Hier nur die
//! Primitive — kein Transport, kein Dateisystem-Seiteneffekt außer dem Lesen.
//!
//! Spezifikation: `.opencode/DESIGN-sync-optionB.md`.

use std::collections::BTreeSet;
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

/// Alle von `file`-Zeilen referenzierten relativen Pfade (Originale + Vorschauen),
/// dedupliziert und sortiert.
pub async fn referenced_media<C: ConnectionTrait>(
    db: &C,
) -> Result<Vec<String>, MyError> {
    let rows = db
        .query_all_raw(Statement::from_string(
            DbBackend::Sqlite,
            "SELECT path, preview_path FROM file".to_owned(),
        ))
        .await?;
    let mut set: BTreeSet<String> = BTreeSet::new();
    for row in rows {
        let path: String = row.try_get_by_index(0)?;
        set.insert(path);
        let preview: Option<String> = row.try_get_by_index(1)?;
        if let Some(p) = preview {
            set.insert(p);
        }
    }
    Ok(set.into_iter().collect())
}

/// Die referenzierten Pfade, die unter `data_dir` **fehlen** — also vom Peer
/// angefordert werden müssen. Unerlaubte Pfade (aus der DB) werden verworfen.
pub fn missing_media(data_dir: &Path, referenced: &[String]) -> Vec<String> {
    referenced
        .iter()
        .filter(|rel| {
            safe_media_path(data_dir, rel).is_some_and(|p| !p.is_file())
        })
        .cloned()
        .collect()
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
/// und atomar (Temp + Rename).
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
    let path = safe_media_path(data_dir, relative).ok_or_else(|| {
        MyError::Validation(format!("unsafe media path {relative}"))
    })?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("part");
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
        assert_eq!(missing_media(&dir, &referenced).len(), 2, "beide fehlen");

        std::fs::write(dir.join("fabric/a.jpg"), b"x").unwrap();
        assert_eq!(
            missing_media(&dir, &referenced),
            vec!["fabric/a.preview.jpg".to_string()]
        );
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
