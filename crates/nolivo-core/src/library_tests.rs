//! The library and the book reader, on synthetic data only.

use crate::{Cost, Db, ItemInput, MAX_LIBRARY_BYTES, RelationKind, Vault};
use std::fs;
use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

const PASSWORD: &str = "correct horse 1";
const PDF: &[u8] = b"%PDF-1.4 synthetic, not a real document";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nsynthetic-image-bytes";

pub(crate) struct Folder(pub(crate) PathBuf);

impl Folder {
    pub(crate) fn new() -> Self {
        let path = std::env::temp_dir().join(format!("nolivo-library-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn open(folder: &Folder) -> Vault {
    let cost = Cost {
        memory_kib: 8,
        passes: 1,
        lanes: 1,
    };
    let mut vault = Vault::with_cost(&folder.0, cost);
    let recovery = vault.setup_begin().unwrap();
    let last = recovery.rsplit('-').next().unwrap().to_string();
    vault.setup_confirm(PASSWORD, &last).unwrap();
    vault
}

fn add(db: &mut Db, name: &str, data: &[u8]) -> (crate::Item, bool) {
    db.add_library_file(
        &mut Cursor::new(data),
        name,
        "",
        &AtomicBool::new(false),
        &mut |_, _| {},
    )
    .unwrap()
}

fn read(db: &Db, id: &str) -> Vec<u8> {
    let mut out = Vec::new();
    db.copy_attachment(id, &mut out, &AtomicBool::new(false), &mut |_| {})
        .unwrap();
    out
}

fn count(db: &Db, table: &str) -> i64 {
    db.conn
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

/// More than a chunk, so that it is streamed in pieces.
fn large() -> Vec<u8> {
    (0..700_000u32).map(|n| (n % 251) as u8).collect()
}

#[test]
fn files_are_recognised_stored_and_found() {
    let mut db = Db::open_in_memory().unwrap();
    let big = large();
    let mut seen = Vec::new();
    let (item, duplicate) = db
        .add_library_file(
            &mut Cursor::new(&big),
            "../تقرير annual.pdf",
            "",
            &AtomicBool::new(false),
            &mut |done, total| seen.push((done, total)),
        )
        .unwrap();
    assert!(!duplicate);
    assert_eq!(item.item_type, "library");
    assert_eq!(item.title, "تقرير annual");
    let entry = db.library_entry(&item.id).unwrap();
    // The content decides, not the name.
    assert_eq!(entry.format, "other");
    assert_eq!(entry.name, "تقرير annual.pdf");
    let file = entry.attachment_id.unwrap();
    assert_eq!(read(&db, &file), big);
    assert!(seen.len() > 1 && seen.last() == Some(&(big.len() as u64, big.len() as u64)));
    assert!(db.verify_attachment(&file).unwrap());
    assert_eq!(db.search("تقرير").unwrap().len(), 1);
    assert_eq!(db.search("annual.pdf").unwrap().len(), 1);

    for (name, data, format) in [
        ("a.pdf", PDF, "pdf"),
        ("b.bin", PNG, "image"),
        ("c.mp3", b"ID3\x04synthetic".as_slice(), "audio"),
        ("d.mp4", b"\0\0\0\x18ftypisom-synthetic".as_slice(), "video"),
        ("e.txt", "نص".as_bytes(), "text"),
        ("empty.dat", b"".as_slice(), "other"),
    ] {
        let (item, _) = add(&mut db, name, data);
        assert_eq!(db.library_entry(&item.id).unwrap().format, format, "{name}");
    }
    assert_eq!(db.library().unwrap().len(), 7);
}

#[test]
fn the_same_content_is_not_added_twice() {
    let mut db = Db::open_in_memory().unwrap();
    let (first, _) = add(&mut db, "one.pdf", PDF);
    let (second, duplicate) = add(&mut db, "renamed.pdf", PDF);
    assert!(duplicate);
    assert_eq!(second.id, first.id);
    assert_eq!(count(&db, "attachments"), 1);
}

#[test]
fn a_cancelled_or_failing_import_leaves_nothing() {
    let mut db = Db::open_in_memory().unwrap();
    let big = large();
    let cancel = AtomicBool::new(false);
    let mut calls = 0;
    let result = db.add_library_file(&mut Cursor::new(&big), "x.bin", "", &cancel, &mut |_, _| {
        calls += 1;
        cancel.store(true, Ordering::Relaxed);
    });
    assert_eq!(result.unwrap_err().code(), "cancelled");
    assert_eq!(calls, 1);

    /// Changes between the first and the second reading.
    struct Changing(Cursor<Vec<u8>>, u32);
    impl Read for Changing {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            self.0.read(buffer)
        }
    }
    impl Seek for Changing {
        fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
            self.1 += 1;
            if self.1 == 2 {
                self.0.get_mut().push(1);
            }
            self.0.seek(to)
        }
    }
    let result = db.add_library_file(
        &mut Changing(Cursor::new(vec![7; 100]), 0),
        "y.bin",
        "",
        &AtomicBool::new(false),
        &mut |_, _| {},
    );
    assert_eq!(result.unwrap_err().code(), "file_changed");
    for table in [
        "items",
        "attachments",
        "attachment_data",
        "library_meta",
        "items_fts",
    ] {
        assert_eq!(count(&db, table), 0, "{table}");
    }
}

#[test]
fn damage_is_seen_and_the_file_is_not_given_out() {
    let mut db = Db::open_in_memory().unwrap();
    let (item, _) = add(&mut db, "a.pdf", PDF);
    let file = db.library_entry(&item.id).unwrap().attachment_id.unwrap();
    db.conn
        .execute(
            "UPDATE attachment_data SET data = zeroblob(length(data))",
            [],
        )
        .unwrap();
    assert!(!db.verify_attachment(&file).unwrap());
    let result = db.copy_attachment(&file, &mut Vec::new(), &AtomicBool::new(false), &mut |_| {});
    assert_eq!(result.unwrap_err().code(), "attachment_damaged");
}

#[test]
fn the_entry_owns_its_file_and_deletion_removes_both() {
    let mut db = Db::open_in_memory().unwrap();
    let (item, _) = add(&mut db, "a.pdf", &large());
    let file = db.library_entry(&item.id).unwrap().attachment_id.unwrap();
    db.attach(&item.id, "extra.png", PNG).unwrap();
    assert_eq!(db.remove_attachment(&file).unwrap_err().code(), "main_file");
    let use_before = db.storage_use().unwrap();
    assert_eq!(use_before.library, 700_000);
    assert_eq!(use_before.attachments, PNG.len() as i64);
    assert_eq!(use_before.trash, 0);
    db.delete(&item.id).unwrap();
    assert_eq!(db.storage_use().unwrap().trash, 700_000 + PNG.len() as i64);
    db.purge(&item.id).unwrap();
    for table in ["attachments", "attachment_data", "library_meta"] {
        assert_eq!(count(&db, table), 0, "{table}");
    }
    assert!(db.storage_use().unwrap().free > 0);
}

#[test]
fn links_keep_what_is_known_and_refuse_bad_addresses() {
    let mut db = Db::open_in_memory().unwrap();
    let (item, _) = db
        .add_library_link("youtube.com/watch?v=synthetic", "محاضرة", "A Channel")
        .unwrap();
    let entry = db.library_entry(&item.id).unwrap();
    assert_eq!(entry.format, "link");
    assert_eq!(entry.attachment_id, None);
    assert_eq!(entry.source_url, "https://youtube.com/watch?v=synthetic");
    assert!(
        db.add_library_link("https://youtube.com/watch?v=synthetic", "", "")
            .unwrap()
            .1
    );
    // A pasted transcript is its description, and is searched.
    db.update(
        &item.id,
        &ItemInput {
            title: "محاضرة".into(),
            body: "synthetic transcript words".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(db.search("transcript").unwrap().len(), 1);
    assert_eq!(db.search("Channel").unwrap().len(), 1);
    db.describe_library(&item.id, "Someone", "").unwrap();
    assert_eq!(db.search("Channel").unwrap().len(), 0);
    for bad in ["file:///etc/passwd", "javascript:alert(1)"] {
        assert!(db.add_library_link(bad, "", "").is_err(), "{bad}");
    }
    assert!(db.describe_library(&item.id, "", "file:///x").is_err());
}

fn everything(vault: &mut Vault) -> serde_json::Value {
    let db = vault.db().unwrap();
    let mut records = serde_json::to_value(db.records().unwrap()).unwrap();
    for list in ["items", "relations", "attachments"] {
        records[list]
            .as_array_mut()
            .unwrap()
            .sort_by_key(|v| v.to_string());
    }
    records
}

/// A library with a large file, a link, and a note that mentions the file.
fn filled(folder: &Folder) -> (Vault, String) {
    let mut vault = open(folder);
    let db = vault.db().unwrap();
    let (file, _) = add(db, "big.bin", &large());
    db.add_library_link("example.com/talk", "talk", "").unwrap();
    let note = db
        .create(&ItemInput {
            title: "about it".into(),
            item_type: Some("note".into()),
            ..Default::default()
        })
        .unwrap();
    db.link(&note.id, &file.id, RelationKind::Mentions).unwrap();
    let id = file.id;
    (vault, id)
}

#[test]
fn backup_and_restore_keep_the_library() {
    let folder = Folder::new();
    let (mut vault, id) = filled(&folder);
    let out = Folder::new();
    let backup = out.0.join("b.nolivo-backup");
    vault.backup(&backup).unwrap();
    let fresh = Folder::new();
    let mut other = Vault::new(&fresh.0);
    let (token, ..) = other.stage_restore(&backup, Some(PASSWORD)).unwrap();
    other.restore(&token).unwrap();
    assert_eq!(everything(&mut other), everything(&mut vault));
    let db = other.db().unwrap();
    let file = db.library_entry(&id).unwrap().attachment_id.unwrap();
    assert_eq!(read(db, &file), large());
}

#[test]
fn export_and_import_keep_the_library() {
    let folder = Folder::new();
    let (mut vault, id) = filled(&folder);
    let out = Folder::new();
    let package = out.0.join("e.zip");
    vault.export_package(&package).unwrap();

    let fresh = Folder::new();
    let mut other = open(&fresh);
    let (token, preview) = other.stage_import(&package, None).unwrap();
    assert_eq!((preview.new, preview.attachments), (3, 1));
    // A preview writes nothing.
    assert_eq!(count(other.db().unwrap(), "attachment_data"), 0);
    other.import(&token, false).unwrap();
    assert_eq!(everything(&mut other), everything(&mut vault));
    let db = other.db().unwrap();
    let file = db.library_entry(&id).unwrap().attachment_id.unwrap();
    assert_eq!(read(db, &file), large());
    assert_eq!(db.search("big.bin").unwrap().len(), 1);

    // Again: nothing is new.
    let (token, again) = other.stage_import(&package, None).unwrap();
    assert_eq!((again.new, again.identical, again.attachments), (0, 3, 0));
    other.import(&token, false).unwrap();

    // The same from an encrypted backup.
    let backup = out.0.join("b.nolivo-backup");
    vault.backup(&backup).unwrap();
    let third = Folder::new();
    let mut third_vault = open(&third);
    let (token, _) = third_vault.stage_import(&backup, Some(PASSWORD)).unwrap();
    third_vault.import(&token, false).unwrap();
    assert_eq!(everything(&mut third_vault), everything(&mut vault));
}

#[test]
fn two_files_with_the_same_title_stay_two_entries() {
    let folder = Folder::new();
    let mut vault = open(&folder);
    add(vault.db().unwrap(), "paper.pdf", PDF);
    let out = Folder::new();
    let package = out.0.join("e.zip");
    vault.export_package(&package).unwrap();
    let fresh = Folder::new();
    let mut other = open(&fresh);
    add(other.db().unwrap(), "paper.pdf", b"%PDF-1.4 another one");
    let (token, _) = other.stage_import(&package, None).unwrap();
    let done = other.import(&token, false).unwrap();
    assert_eq!((done.new, done.duplicates, done.attachments), (1, 0, 1));
}

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in files {
        zip.start_file(*name, options).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn book() -> Vec<u8> {
    let container = br#"<?xml version="1.0"?><container><rootfiles>
        <rootfile full-path="OEBPS/book.opf"/></rootfiles></container>"#;
    let opf = "<?xml version=\"1.0\"?><package xmlns:dc=\"http://purl.org/dc/elements/1.1/\">
        <metadata><dc:title>كتاب تجريبي</dc:title><dc:creator>A Writer</dc:creator>
        <dc:language>ar</dc:language></metadata>
        <manifest>
          <item id=\"nav\" href=\"nav.xhtml\" properties=\"nav\"/>
          <item id=\"c1\" href=\"text/one%20a.xhtml\"/>
          <item id=\"c2\" href=\"text/two.xhtml\"/>
        </manifest>
        <spine><itemref idref=\"c1\"/><itemref idref=\"c2\"/></spine></package>";
    let nav = "<?xml version=\"1.0\"?><!DOCTYPE html><html><body><nav><ol>
        <li><a href=\"text/one%20a.xhtml\">الفصل الأول</a></li></ol></nav></body></html>";
    let one = "<html><head><title/></head><body><h1>Chapter</h1><p>first words</p>
        <script>fetch('http://example.com')</script>
        <img src=\"../img/p.png\" onerror=\"x()\"/><img src=\"http://example.com/t.png\"/>
        <img src=\"../../../etc/passwd\"/></body></html>";
    zip_of(&[
        ("mimetype", b"application/epub+zip"),
        ("META-INF/container.xml", container),
        ("OEBPS/book.opf", opf.as_bytes()),
        ("OEBPS/nav.xhtml", nav.as_bytes()),
        ("OEBPS/text/one a.xhtml", one.as_bytes()),
        (
            "OEBPS/text/two.xhtml",
            b"<html><body><p>second</p></body></html>",
        ),
        ("OEBPS/img/p.png", PNG),
    ])
}

#[test]
fn a_book_is_read_without_anything_that_runs_or_calls_out() {
    let mut db = Db::open_in_memory().unwrap();
    let (item, _) = add(&mut db, "b.epub", &book());
    let entry = db.library_entry(&item.id).unwrap();
    assert_eq!(entry.format, "epub");
    // The book names itself.
    assert_eq!(item.title, "كتاب تجريبي");
    assert_eq!(entry.author, "A Writer");
    assert_eq!(db.search("Writer").unwrap().len(), 1);
    let file = entry.attachment_id.unwrap();
    let found = db.book(&file).unwrap();
    assert_eq!(found.title, "كتاب تجريبي");
    assert_eq!(found.author, "A Writer");
    assert_eq!(found.chapters, ["الفصل الأول", ""]);
    let page = db.book_chapter(&file, 0).unwrap();
    assert!(page.contains("first words"), "{page}");
    assert!(page.contains("dir=\"rtl\""));
    assert!(page.contains("data:image/png;base64,"));
    for bad in [
        "<script",
        "fetch(",
        "onerror",
        "example.com/t.png\"",
        "passwd\"",
    ] {
        assert!(!page.contains(&format!("src=\"{bad}")), "{bad}");
    }
    assert!(!page.contains("<script") && !page.contains("fetch(") && !page.contains("onerror"));
    assert!(!page.contains("src=\"http"), "{page}");
    assert!(db.book_chapter(&file, 1).unwrap().contains("second"));
    assert!(db.book_chapter(&file, 2).is_err());
}

#[test]
fn broken_books_are_refused() {
    let mut db = Db::open_in_memory().unwrap();
    for (n, data) in [
        b"not a zip at all".to_vec(),
        zip_of(&[("mimetype", b"application/epub+zip")]),
        zip_of(&[("META-INF/container.xml", b"<container><rootfiles>")]),
    ]
    .into_iter()
    .enumerate()
    {
        let (item, _) = add(&mut db, &format!("{n}.epub"), &data);
        let file = db.library_entry(&item.id).unwrap().attachment_id.unwrap();
        assert_eq!(db.book(&file).unwrap_err().code(), "book_unreadable", "{n}");
    }
}

#[test]
fn a_version_3_archive_is_upgraded_and_kept() {
    let folder = Folder::new();
    let mut vault = open(&folder);
    let db = vault.db().unwrap();
    db.create(&ItemInput {
        title: "before".into(),
        ..Default::default()
    })
    .unwrap();
    db.conn
        .execute_batch(
            "DROP TABLE library_meta; DROP TABLE item_activity;
             ALTER TABLE resurfacing_feedback DROP COLUMN kind;
             ALTER TABLE resurfacing_feedback DROP COLUMN decided_at;
             ALTER TABLE resurfacing_feedback DROP COLUMN times; PRAGMA user_version = 3;",
        )
        .unwrap();
    vault.lock();
    vault.unlock(PASSWORD).unwrap();
    let db = vault.db().unwrap();
    assert_eq!(db.list().unwrap().len(), 1);
    assert!(db.library().unwrap().is_empty());
    assert_eq!(
        fs::read_dir(folder.0.join("safety-backups"))
            .unwrap()
            .count(),
        1
    );
}

#[test]
#[ignore = "large and slow; run by hand to measure"]
fn the_largest_file() {
    let folder = Folder::new();
    let mut vault = open(&folder);
    let source = folder.0.join("source.bin");
    fs::File::create(&source)
        .unwrap()
        .set_len(MAX_LIBRARY_BYTES)
        .unwrap();
    let db = vault.db().unwrap();
    let timed = |what: &str, start: std::time::Instant| {
        eprintln!("{what}: {:.1}s", start.elapsed().as_secs_f32());
    };
    let start = std::time::Instant::now();
    let (item, _) = db
        .add_library_file(
            &mut fs::File::open(&source).unwrap(),
            "source.bin",
            "",
            &AtomicBool::new(false),
            &mut |_, _| {},
        )
        .unwrap();
    timed("add", start);
    let file = db.library_entry(&item.id).unwrap().attachment_id.unwrap();
    let start = std::time::Instant::now();
    assert!(db.verify_attachment(&file).unwrap());
    timed("verify", start);
    let start = std::time::Instant::now();
    vault.backup(&folder.0.join("b.nolivo-backup")).unwrap();
    timed("backup", start);
    let start = std::time::Instant::now();
    vault.export_package(&folder.0.join("e.zip")).unwrap();
    timed("export", start);
}

#[test]
fn storage_is_reported_for_an_encrypted_archive() {
    let folder = Folder::new();
    let (mut vault, _) = filled(&folder);
    let use_now = vault.db().unwrap().storage_use().unwrap();
    assert_eq!(use_now.library, 700_000);
    assert!(use_now.database > 700_000);
}
