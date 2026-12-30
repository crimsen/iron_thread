use super::*;
use crate::dtos::folder::{delete_folder, move_entry, save_folder};
use migration::MigratorTrait;
use sea_orm::{ConnectOptions, Database};

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let dir =
            std::env::temp_dir().join(format!("knowledge-test-{}", new_uuid()));
        fs::create_dir_all(dir.join(DIR)).unwrap();
        fs::create_dir_all(dir.join("pattern")).unwrap();
        Self(dir)
    }

    fn file(&self, parent: &str, ext: &str) -> PathBuf {
        self.0.join(parent).join(format!("{}.{}", new_uuid(), ext))
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

async fn setup() -> DbConn {
    let mut opt = ConnectOptions::new("sqlite::memory:".to_owned());
    opt.max_connections(1);
    let db = Database::connect(opt).await.unwrap();
    migration::Migrator::up(&db, None).await.unwrap();
    crate::database::ensure_local_device(&db).await.unwrap();
    db
}

fn input(name: &str) -> KnowledgeDTO {
    KnowledgeDTO {
        name: name.into(),
        ..Default::default()
    }
}

fn baseline(entry: &KnowledgeDTO) -> Option<KnowledgeMetadata> {
    Some(KnowledgeMetadata {
        name: entry.name.clone(),
        notes: entry.notes.clone(),
    })
}

fn attachment(path: &Path) -> NewKnowledgeFile {
    NewKnowledgeFile {
        path: path.to_string_lossy().into_owned(),
        preview_path: None,
        display_name: Some(" Vorlage ".into()),
    }
}

fn write_image(path: &Path) {
    image::RgbImage::from_pixel(32, 24, image::Rgb([20, 33, 75]))
        .save(path)
        .unwrap();
}

const PDF: &[u8] = b"%PDF-1.4\nknowledge fixture\n%%EOF";

#[tokio::test]
async fn knowledge_review_stale_attachment_save_preserves_current_metadata() {
    let db = setup().await;
    let dir = TestDir::new();
    let entry = save_knowledge(&db, &dir.0, input("Original"))
        .await
        .unwrap();
    let payload = |name, notes, new_files| {
        serde_json::from_value(serde_json::json!({
            "id": entry.id, "name": name, "notes": notes, "newFiles": new_files,
            "baseMetadata": { "name": "Original", "notes": null },
        }))
        .unwrap()
    };
    use crate::sync::changes::{apply_changes, device_seen, to_send};
    let remote = setup().await;
    apply_changes(
        &remote,
        &to_send(&db, &device_seen(&remote).await.unwrap())
            .await
            .unwrap(),
    )
    .await
    .unwrap();
    save_knowledge(
        &remote,
        &dir.0,
        payload("Updated", Some("<p>Updated</p>"), vec![]),
    )
    .await
    .unwrap();
    apply_changes(
        &db,
        &to_send(&remote, &device_seen(&db).await.unwrap())
            .await
            .unwrap(),
    )
    .await
    .unwrap();
    let pdf = dir.file(DIR, "pdf");
    fs::write(&pdf, PDF).unwrap();
    let saved = save_knowledge(
        &db,
        &dir.0,
        payload("Original", None, vec![serde_json::json!({"path": pdf})]),
    )
    .await
    .unwrap();
    assert_eq!(saved.name, "Updated");
    assert_eq!(saved.notes.as_deref(), Some("<p>Updated</p>"));
    assert_eq!(saved.files.len(), 1);
}

#[tokio::test]
async fn knowledge_review_independent_metadata_edits_merge_and_conflicts_do_not_touch_files(
) {
    let db = setup().await;
    let dir = TestDir::new();
    let original = dir.file(DIR, "pdf");
    fs::write(&original, PDF).unwrap();
    let opened = save_knowledge(
        &db,
        &dir.0,
        KnowledgeDTO {
            new_files: vec![attachment(&original)],
            ..input("Original")
        },
    )
    .await
    .unwrap();
    let edit = |title: &str, notes: Option<&str>| KnowledgeDTO {
        id: opened.id.clone(),
        name: title.into(),
        notes: notes.map(str::to_owned),
        base_metadata: baseline(&opened),
        ..Default::default()
    };
    save_knowledge(&db, &dir.0, edit("Current", None))
        .await
        .unwrap();
    let merged = save_knowledge(
        &db,
        &dir.0,
        edit(" Original ", Some(" <p>Independent</p> ")),
    )
    .await
    .unwrap();
    assert_eq!(merged.name, "Current");
    assert_eq!(merged.notes.as_deref(), Some(" <p>Independent</p> "));
    assert!(save_knowledge(&db, &dir.0, edit("Current", None))
        .await
        .is_ok());

    let staged = dir.file("pattern", "pdf");
    fs::write(&staged, PDF).unwrap();
    let result = save_knowledge(
        &db,
        &dir.0,
        KnowledgeDTO {
            deleted_file_ids: vec![opened.files[0].id.clone()],
            new_files: vec![attachment(&staged)],
            ..edit("Conflicting title", None)
        },
    )
    .await
    .unwrap_err();
    assert_eq!(
        result.to_string(),
        "validation error: knowledge_metadata_conflict"
    );
    let result = save_knowledge(
        &db,
        &dir.0,
        KnowledgeDTO {
            base_metadata: None,
            ..edit("Missing baseline", None)
        },
    )
    .await
    .unwrap_err();
    assert_eq!(
        result.to_string(),
        "validation error: knowledge_metadata_base_required"
    );
    let entries = get_knowledge(&db, &dir.0).await.unwrap();
    assert_eq!(entries[0].name, "Current");
    assert_eq!(entries[0].files[0].id, opened.files[0].id);
    assert_eq!(fs::read_dir(dir.0.join(DIR)).unwrap().count(), 1);
    assert_eq!(fs::read(original).unwrap(), PDF);
}

#[tokio::test]
async fn knowledge_os_attachment_only_preserves_current_metadata() {
    let db = setup().await;
    let dir = TestDir::new();
    let stale = save_knowledge(&db, &dir.0, input("Cached")).await.unwrap();
    let folder = save_folder(&db, None, DIR.into(), "New folder".into(), None)
        .await
        .unwrap();
    move_entry(&db, DIR.into(), stale.id.clone(), Some(folder.id.clone()))
        .await
        .unwrap();
    save_knowledge(
        &db,
        &dir.0,
        KnowledgeDTO {
            id: stale.id.clone(),
            base_metadata: baseline(&stale),
            notes: Some("<p>Newer notes</p>".into()),
            ..input("Newer title")
        },
    )
    .await
    .unwrap();
    let staged = dir.file("pattern", "pdf");
    fs::write(&staged, PDF).unwrap();
    let attached = attach_knowledge_files(
        &db,
        &dir.0,
        &stale.id,
        vec![attachment(&staged)],
    )
    .await
    .unwrap();
    assert_eq!(attached.name, "Newer title");
    assert_eq!(attached.notes.as_deref(), Some("<p>Newer notes</p>"));
    assert_eq!(attached.folder_id, Some(folder.id));
    assert_eq!(attached.files.len(), 1);
}

#[tokio::test]
async fn knowledge_notes_only_crud_and_folder_move() {
    let db = setup().await;
    let dir = TestDir::new();
    assert!(save_knowledge(&db, &dir.0, input("  ")).await.is_err());
    let other = save_folder(&db, None, "pattern".into(), "Wrong".into(), None)
        .await
        .unwrap();
    assert!(save_knowledge(
        &db,
        &dir.0,
        KnowledgeDTO {
            folder_id: Some(other.id),
            ..input("Entry")
        }
    )
    .await
    .is_err());

    // Missing mutation arrays deserialize as empty; HTML is stored unchanged.
    let notes = "<p>A note, without a document.</p>";
    let data = serde_json::from_value(serde_json::json!({
        "id": "", "name": "  Sewing notes  ", "notes": notes,
        "folderId": null, "files": []
    }))
    .unwrap();
    let saved = save_knowledge(&db, &dir.0, data).await.unwrap();
    assert_eq!(
        uuid::Uuid::parse_str(&saved.id).unwrap().get_version_num(),
        7
    );
    assert_eq!(saved.name, "Sewing notes");
    assert_eq!(saved.notes.as_deref(), Some(notes));
    assert!(saved.files.is_empty());

    let folder = save_folder(&db, None, DIR.into(), "References".into(), None)
        .await
        .unwrap();
    move_entry(&db, DIR.into(), saved.id.clone(), Some(folder.id.clone()))
        .await
        .unwrap();
    let updated = save_knowledge(
        &db,
        &dir.0,
        KnowledgeDTO {
            id: saved.id.clone(),
            base_metadata: baseline(&saved),
            ..input("Notes")
        },
    )
    .await
    .unwrap();
    assert_eq!(updated.folder_id.as_deref(), Some(folder.id.as_str()));
    assert_eq!(updated.notes, None);
    assert!(delete_folder(&db, folder.id.clone()).await.is_err());
    let mut entries = get_knowledge(&db, &dir.0).await.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries.pop().unwrap().name, "Notes");
    assert_eq!(
        delete_knowledge(&db, saved.id.clone()).await.unwrap(),
        saved.id
    );
    assert!(get_knowledge(&db, &dir.0).await.unwrap().is_empty());
    delete_folder(&db, folder.id).await.unwrap();
}

#[tokio::test]
async fn knowledge_mixed_attachments_preserve_originals_and_require_explicit_owned_mutations(
) {
    let db = setup().await;
    let dir = TestDir::new();
    let pdf = dir.file(DIR, "pdf");
    let thumb = pdf.with_extension("thumb.png");
    let png = dir.file(DIR, "png");
    let jpg = dir.file(DIR, "jpg");
    fs::write(&pdf, PDF).unwrap();
    for path in [&thumb, &png, &jpg] {
        write_image(path);
    }
    let mut pdf_input = attachment(&pdf);
    pdf_input.preview_path = Some(thumb.to_string_lossy().into_owned());
    let originals = [&pdf, &png, &jpg].map(|path| fs::read(path).unwrap());
    let saved = save_knowledge(
        &db,
        &dir.0,
        KnowledgeDTO {
            new_files: vec![pdf_input, attachment(&png), attachment(&jpg)],
            ..input("Materials")
        },
    )
    .await
    .unwrap();
    assert_eq!(saved.files.len(), 3);
    for (path, original) in [&pdf, &png, &jpg].into_iter().zip(originals) {
        assert_eq!(fs::read(path).unwrap(), original);
        let file = saved
            .files
            .iter()
            .find(|f| Path::new(&f.path) == path)
            .unwrap();
        assert_eq!(file.display_name.as_deref(), Some("Vorlage"));
        let preview = Path::new(file.preview_path.as_deref().unwrap());
        assert!(preview.is_absolute() && preview.is_file());
        assert_eq!(
            preview,
            if path == &pdf {
                thumb.clone()
            } else {
                path.with_extension("preview.jpg")
            }
        );
    }
    let foreign = save_knowledge(&db, &dir.0, input("Second")).await.unwrap();
    let renamed_id = saved.files[0].id.clone();
    let deleted_id = saved.files[1].id.clone();
    for mutation in [
        KnowledgeDTO {
            deleted_file_ids: vec![deleted_id.clone()],
            ..input("Foreign delete")
        },
        KnowledgeDTO {
            renamed_files: vec![RenamedKnowledgeFile {
                id: renamed_id.clone(),
                display_name: "Foreign rename".into(),
            }],
            ..input("Foreign rename")
        },
    ] {
        assert!(save_knowledge(
            &db,
            &dir.0,
            KnowledgeDTO {
                id: foreign.id.clone(),
                base_metadata: baseline(&foreign),
                ..mutation
            }
        )
        .await
        .is_err());
    }
    let changed = save_knowledge(
        &db,
        &dir.0,
        KnowledgeDTO {
            id: saved.id.clone(),
            base_metadata: baseline(&saved),
            deleted_file_ids: vec![deleted_id.clone()],
            renamed_files: vec![RenamedKnowledgeFile {
                id: renamed_id.clone(),
                display_name: "Updated".into(),
            }],
            // Deliberately omit the read projection.
            ..input("Materials")
        },
    )
    .await
    .unwrap();
    assert_eq!(changed.files.len(), 2);
    assert!(changed.files.iter().all(|f| f.id != deleted_id));
    assert_eq!(
        changed
            .files
            .iter()
            .find(|f| f.id == renamed_id)
            .unwrap()
            .display_name
            .as_deref(),
        Some("Updated")
    );
    let deleted_path = &saved.files[1].path;
    assert!(
        Path::new(deleted_path).is_file(),
        "deletion defers reclaiming originals"
    );
    let db_files = files_for(&db, &saved.id).await.unwrap();
    assert!(db_files
        .iter()
        .all(|f| !f.is_main && f.path.starts_with("knowledge/")));
    delete_knowledge(&db, saved.id.clone()).await.unwrap();
    assert!(files_for(&db, &saved.id).await.unwrap().is_empty());
}

#[tokio::test]
async fn knowledge_stages_pattern_pdf_by_copy_and_validates_references_and_content(
) {
    let db = setup().await;
    let dir = TestDir::new();
    let staged = dir.file("pattern", "pdf");
    let thumb = staged.with_extension("thumb.png");
    fs::write(&staged, PDF).unwrap();
    write_image(&thumb);
    let mut staged_input = attachment(&staged);
    staged_input.preview_path = Some(thumb.to_string_lossy().into_owned());

    let saved = save_knowledge(
        &db,
        &dir.0,
        KnowledgeDTO {
            new_files: vec![staged_input],
            ..input("Imported")
        },
    )
    .await
    .unwrap();
    let saved_file = &saved.files[0];
    assert_eq!(fs::read(&staged).unwrap(), PDF);
    assert_eq!(fs::read(&saved_file.path).unwrap(), PDF);
    assert_eq!(
        fs::read(saved_file.preview_path.as_ref().unwrap()).unwrap(),
        fs::read(&thumb).unwrap()
    );
    assert!(Path::new(&saved_file.path).starts_with(dir.0.join(DIR)));

    let relative =
        format!("pattern/{}", staged.file_name().unwrap().to_string_lossy());
    File::insert(file::ActiveModel {
        id: Set(new_uuid()),
        path: Set(relative),
        ..Default::default()
    })
    .exec(&db)
    .await
    .unwrap();

    let bad_format = dir.file(DIR, "jpg");
    fs::write(&bad_format, PDF).unwrap();
    let oversized = dir.file(DIR, "pdf");
    DiskFile::create(&oversized)
        .unwrap()
        .set_len(MAX_PDF_BYTES + 1)
        .unwrap();
    let arbitrary = dir.0.join(DIR).join("not-generated.pdf");
    fs::write(&arbitrary, PDF).unwrap();
    let wrong_preview = NewKnowledgeFile {
        preview_path: Some(thumb.to_string_lossy().into_owned()),
        ..attachment(&dir.file(DIR, "pdf"))
    };
    for candidate in [
        attachment(&staged),
        attachment(&bad_format),
        attachment(&oversized),
        attachment(&arbitrary),
        wrong_preview,
    ] {
        assert!(save_knowledge(
            &db,
            &dir.0,
            KnowledgeDTO {
                id: saved.id.clone(),
                base_metadata: baseline(&saved),
                new_files: vec![candidate],
                ..input("Should not replace title")
            }
        )
        .await
        .is_err());
    }
    let persisted = get_knowledge(&db, &dir.0).await.unwrap();
    assert_eq!(persisted[0].name, "Imported");
    assert_eq!(persisted[0].files.len(), 1);
}
