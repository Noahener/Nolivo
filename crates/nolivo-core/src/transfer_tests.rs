//! Export, import and attachments, on synthetic data only.

use crate::{Cost, ImportSummary, ItemInput, RelationKind, Vault};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const PASSWORD: &str = "correct horse 1";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nsynthetic-image-bytes";

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("nolivo-transfer-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn open(dir: &Path) -> Vault {
    let cost = Cost {
        memory_kib: 8,
        passes: 1,
        lanes: 1,
    };
    let mut v = Vault::with_cost(dir, cost);
    let recovery = v.setup_begin().unwrap();
    let last = recovery.rsplit('-').next().unwrap().to_string();
    v.setup_confirm(PASSWORD, &last).unwrap();
    v
}

fn entry(title: &str, kind: &str) -> ItemInput {
    ItemInput {
        title: title.into(),
        body: format!("body of {title} مكتبة\n\n## عنوان\n- [x] done  \n```\n  code\n```\n"),
        item_type: Some(kind.into()),
        tags: vec!["travel".into()],
        ..Default::default()
    }
}

/// Two entries, a note, a trashed entry, a relation, feedback and a file.
fn filled(dir: &Path) -> Vault {
    let mut v = open(dir);
    let db = v.db().unwrap();
    let a = db.create(&entry("first", "journal")).unwrap();
    let b = db.create(&entry("second", "journal")).unwrap();
    db.create(&entry("a note", "note")).unwrap();
    let gone = db.create(&entry("gone", "journal")).unwrap();
    db.delete(&gone.id).unwrap();
    db.link(&a.id, &b.id, RelationKind::Continues).unwrap();
    db.hide_suggestion(&b.id, None).unwrap();
    db.attach(&a.id, "../..\\photo.png", PNG).unwrap();
    v
}

/// Everything an export says about an archive, in a stable order.
fn content(v: &mut Vault) -> serde_json::Value {
    let mut records = v.db().unwrap().records().unwrap();
    records.items.sort_by(|a, b| a.id.cmp(&b.id));
    let mut value = serde_json::to_value(&records).unwrap();
    for r in value["relations"].as_array_mut().unwrap() {
        r.as_object_mut().unwrap().remove("id");
    }
    value
}

fn code<T>(result: crate::Result<T>) -> &'static str {
    match result {
        Ok(_) => "ok",
        Err(e) => e.code(),
    }
}

fn first_file(v: &mut Vault) -> (String, Vec<u8>) {
    let db = v.db().unwrap();
    let item = db
        .list()
        .unwrap()
        .into_iter()
        .find(|i| i.title == "first")
        .unwrap();
    let a = db.attachments(&item.id).unwrap().remove(0);
    (a.name, db.attachment_data(&a.id).unwrap())
}

#[test]
fn attachments_are_stored_checked_and_leave_with_their_entry() {
    let dir = Folder::new();
    let mut v = filled(&dir.0);
    assert_eq!(first_file(&mut v), ("photo.png".into(), PNG.to_vec()));
    for file in fs::read_dir(&dir.0)
        .unwrap()
        .flatten()
        .filter(|f| f.path().is_file())
    {
        let bytes = fs::read(file.path()).unwrap();
        assert!(!bytes.windows(15).any(|w| w == b"synthetic-image"));
    }
    let db = v.db().unwrap();
    let a = db
        .list()
        .unwrap()
        .into_iter()
        .find(|i| i.title == "first")
        .unwrap();
    let file = db.attachments(&a.id).unwrap().remove(0);
    assert_eq!(file.media_type, "image/png");
    assert_eq!(
        code(db.attach(&a.id, "big", &vec![0; crate::MAX_ATTACHMENT_BYTES + 1])),
        "attachment_too_large"
    );
    assert_eq!(code(db.attach("missing", "x", b"x")), "not_found");

    // Altered bytes are reported, not returned, and block a backup.
    db.conn
        .execute("UPDATE attachment_data SET data = x'00'", [])
        .unwrap();
    assert_eq!(code(db.attachment_data(&file.id)), "attachment_damaged");
    let out = Folder::new();
    assert_eq!(code(v.backup(&out.0.join("b"))), "backup_failed");

    let db = v.db().unwrap();
    db.delete(&a.id).unwrap();
    db.purge(&a.id).unwrap();
    let left: i64 = db
        .conn
        .query_row("SELECT count(*) FROM attachment_data", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn a_package_round_trips_into_a_clean_archive() {
    let dir = Folder::new();
    let mut v = filled(&dir.0);
    let out = Folder::new();
    let package = out.0.join("export.zip");
    assert_eq!(v.export_package(&package).unwrap(), 4);
    assert_eq!(code(v.export_package(&package)), "backup_exists");
    assert_eq!(
        fs::read_dir(&out.0).unwrap().count(),
        1,
        "no temporary file left"
    );

    let fresh = Folder::new();
    let mut other = open(&fresh.0);
    let (token, preview) = other.stage_import(&package, None).unwrap();
    assert_eq!(
        (preview.new, preview.attachments, preview.relations),
        (4, 1, 1)
    );
    assert!(
        other.db().unwrap().list().unwrap().is_empty(),
        "a preview changes nothing"
    );
    other.import(&token, false).unwrap();
    assert_eq!(content(&mut other), content(&mut v));
    assert_eq!(first_file(&mut other).1, PNG);
    assert_eq!(other.db().unwrap().search("مكتبه").unwrap().len(), 3);

    // Again: nothing is added twice.
    let (token, again) = other.stage_import(&package, None).unwrap();
    assert_eq!(
        again,
        ImportSummary {
            identical: 4,
            ..Default::default()
        }
    );
    other.import(&token, true).unwrap();
    assert_eq!(content(&mut other), content(&mut v));
}

#[test]
fn a_conflict_never_overwrites() {
    let dir = Folder::new();
    let mut v = filled(&dir.0);
    let out = Folder::new();
    let package = out.0.join("export.zip");
    v.export_package(&package).unwrap();

    let db = v.db().unwrap();
    let a = db
        .list()
        .unwrap()
        .into_iter()
        .find(|i| i.title == "first")
        .unwrap();
    let mut changed = entry("first", "journal");
    changed.body = "edited since".into();
    db.update(&a.id, &changed).unwrap();

    let (token, preview) = v.stage_import(&package, None).unwrap();
    assert_eq!((preview.conflicts, preview.identical), (1, 3));
    v.import(&token, false).unwrap();
    assert_eq!(v.db().unwrap().list().unwrap().len(), 3);

    let (token, _) = v.stage_import(&package, None).unwrap();
    v.import(&token, true).unwrap();
    let db = v.db().unwrap();
    assert_eq!(db.list().unwrap().len(), 4);
    assert_eq!(
        db.list()
            .unwrap()
            .iter()
            .filter(|i| i.body == "edited since")
            .count(),
        1
    );
    // The second time, the kept copy is recognised.
    let (_, preview) = v.stage_import(&package, None).unwrap();
    assert_eq!(
        (preview.duplicates, preview.conflicts, preview.new),
        (1, 0, 0)
    );
}

#[test]
fn a_backup_can_be_merged_as_an_encrypted_package() {
    let dir = Folder::new();
    let mut v = filled(&dir.0);
    let out = Folder::new();
    let backup = out.0.join("b.nolivo-backup");
    v.backup(&backup).unwrap();

    let other_dir = Folder::new();
    let mut other = open(&other_dir.0);
    other.db().unwrap().create(&entry("mine", "note")).unwrap();
    assert_eq!(
        code(other.stage_import(&backup, None)),
        "backup_needs_password"
    );
    let (token, preview) = other.stage_import(&backup, Some(PASSWORD)).unwrap();
    assert_eq!((preview.new, preview.attachments), (4, 1));
    other.import(&token, false).unwrap();
    assert_eq!(other.db().unwrap().list().unwrap().len(), 4);
    assert_eq!(first_file(&mut other).1, PNG);
    other.lock();
    assert_eq!(
        fs::read_dir(other_dir.0.join("restore-staging"))
            .map(|d| d.count())
            .unwrap_or(0),
        0
    );
}

#[test]
fn a_backup_and_restore_keep_attachments() {
    let dir = Folder::new();
    let mut v = filled(&dir.0);
    let out = Folder::new();
    let backup = out.0.join("b.nolivo-backup");
    assert_eq!(v.backup(&backup).unwrap().attachments, 1);
    let fresh = Folder::new();
    let mut other = Vault::new(&fresh.0);
    let (token, info, _) = other.stage_restore(&backup, Some(PASSWORD)).unwrap();
    assert_eq!(info.attachments, 1);
    other.restore(&token).unwrap();
    assert_eq!(content(&mut other), content(&mut v));
}

#[test]
fn an_older_archive_is_kept_before_the_schema_upgrade() {
    let dir = Folder::new();
    let mut v = filled(&dir.0);
    // Put the archive back to schema 1.
    let db = v.db().unwrap();
    db.conn
        .execute_batch(
            "DROP TABLE item_activity;
             ALTER TABLE resurfacing_feedback DROP COLUMN kind;
             ALTER TABLE resurfacing_feedback DROP COLUMN decided_at;
             ALTER TABLE resurfacing_feedback DROP COLUMN times;
             DROP TABLE library_meta; DROP TABLE web_resources; DROP TABLE web_captures;
             DROP TABLE attachment_data; DROP TABLE attachments; PRAGMA user_version = 1;",
        )
        .unwrap();
    v.lock();
    v.unlock(PASSWORD).unwrap();
    assert_eq!(v.db().unwrap().list().unwrap().len(), 3);
    let kept: Vec<_> = fs::read_dir(dir.0.join("safety-backups"))
        .unwrap()
        .flatten()
        .map(|f| f.path())
        .collect();
    assert_eq!(kept.len(), 1);
    // The copy made before the upgrade restores like any backup.
    let (token, ..) = v.stage_restore(&kept[0], None).unwrap();
    v.restore(&token).unwrap();
    assert_eq!(v.db().unwrap().list().unwrap().len(), 3);
}

fn zip_of(path: &Path, files: &[(&str, &[u8])]) {
    let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for (name, bytes) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn malformed_packages_are_rejected_whole() {
    let dir = Folder::new();
    let mut v = filled(&dir.0);
    let out = Folder::new();
    let good_records = serde_json::to_value(v.db().unwrap().records().unwrap()).unwrap();

    let fresh = Folder::new();
    let mut other = open(&fresh.0);
    let path = out.0.join("bad.zip");
    let mut check = |records: &serde_json::Value, extra: &[(&str, &[u8])], expected: &str| {
        let bytes = serde_json::to_vec(records).unwrap();
        let mut files: Vec<(&str, &[u8])> = vec![("nolivo.json", &bytes)];
        files.extend_from_slice(extra);
        zip_of(&path, &files);
        assert_eq!(code(other.stage_import(&path, None)), expected, "{records}");
        assert!(other.db().unwrap().list().unwrap().is_empty());
    };
    let id = good_records["attachments"][0]["id"].as_str().unwrap();
    let member = format!("attachments/{id}");
    let file: [(&str, &[u8]); 1] = [(&member, PNG)];

    for (pointer, value) in [
        ("/format", serde_json::json!("other")),
        ("/items/0/id", serde_json::json!("../../etc")),
        ("/items/0/type", serde_json::json!("wiki")),
        ("/items/0/created_at", serde_json::json!(-1)),
        ("/items/1/id", good_records["items"][0]["id"].clone()),
        ("/relations/0/target", serde_json::json!("nowhere")),
        ("/attachments/0/size", serde_json::json!(1u64 << 40)),
    ] {
        let mut records = good_records.clone();
        *records.pointer_mut(pointer).unwrap() = value;
        check(&records, &file, "import_invalid");
    }
    let mut newer = good_records.clone();
    newer["version"] = 99.into();
    check(&newer, &file, "newer_format");
    // The file is missing, shorter, longer or different.
    check(&good_records, &[], "import_invalid");
    for bytes in [&PNG[..10], b"\x89PNG\r\n\x1a\nsynthetic-image-bytez"] {
        check(&good_records, &[(&member, bytes)], "import_invalid");
    }
    fs::write(&path, b"PK not really").unwrap();
    assert_eq!(code(other.stage_import(&path, None)), "import_invalid");
}

#[test]
fn a_failed_import_leaves_the_archive_as_it_was() {
    let dir = Folder::new();
    let mut v = filled(&dir.0);
    let out = Folder::new();
    let package = out.0.join("export.zip");
    v.export_package(&package).unwrap();
    let fresh = Folder::new();
    let mut other = open(&fresh.0);
    let (token, _) = other.stage_import(&package, None).unwrap();
    // Fails at the last step, after entries were written inside the transaction.
    other
        .db()
        .unwrap()
        .conn
        .execute_batch(
            "CREATE TEMP TRIGGER fail BEFORE INSERT ON resurfacing_feedback
             BEGIN SELECT RAISE(ABORT, 'synthetic'); END;",
        )
        .unwrap();
    assert_eq!(code(other.import(&token, false)), "database");
    assert!(other.db().unwrap().list().unwrap().is_empty());
}
