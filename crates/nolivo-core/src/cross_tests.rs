//! P4, P5 and P6 together on one encrypted archive: one search, one set of
//! links, nothing left behind, and the same content after export and restore.

use crate::library_tests::{Folder, open};
use crate::net::{Cancel, NetPolicy};
use crate::web_tests::article_site;
use crate::{Db, ItemInput, RelationKind, Vault, capture};
use std::io::Cursor;
use std::sync::atomic::AtomicBool;

fn entry(db: &mut Db, kind: &str, title: &str, body: &str) -> String {
    db.create(&ItemInput {
        title: title.into(),
        body: body.into(),
        item_type: Some(kind.into()),
        tags: vec!["zebra".into()],
        ..Default::default()
    })
    .unwrap()
    .id
}

fn count(db: &Db, sql: &str) -> i64 {
    db.conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

/// No row points at something that is gone, and search knows every entry.
fn assert_whole(db: &Db) {
    let broken: Vec<String> = db
        .conn
        .prepare("PRAGMA foreign_key_check")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert!(broken.is_empty(), "{broken:?}");
    let check: String = db
        .conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(check, "ok");
    for sql in [
        "SELECT count(*) FROM attachments a
         LEFT JOIN attachment_data d ON d.attachment_id = a.id WHERE d.attachment_id IS NULL",
        "SELECT count(*) FROM items i
         LEFT JOIN items_fts f ON f.item_id = i.id WHERE f.item_id IS NULL",
        "SELECT count(*) FROM items_fts f
         LEFT JOIN items i ON i.id = f.item_id WHERE i.id IS NULL",
    ] {
        assert_eq!(count(db, sql), 0, "{sql}");
    }
}

fn found(vault: &mut Vault, term: &str) -> usize {
    vault.db().unwrap().search(term).unwrap().len()
}

#[test]
fn every_kind_of_entry_lives_in_one_archive() {
    let site = article_site();
    let address = format!("{}/guide/one", site.base);
    let page = capture(
        &address,
        NetPolicy { allow_local: true },
        Cancel::default(),
        &mut |_| {},
    )
    .unwrap();

    let folder = Folder::new();
    let mut vault = open(&folder);
    let db = vault.db().unwrap();
    let journal = entry(db, "journal", "Diary", "quokka in the journal");
    let note = entry(db, "note", "Note", "quokka in the note");
    let web = db.save_capture(&page, None, &["zebra".into()]).unwrap().id;
    let file = db
        .add_library_file(
            &mut Cursor::new(b"quokka bytes"),
            "quokka-list.txt",
            "",
            &AtomicBool::new(false),
            &mut |_, _| {},
        )
        .unwrap()
        .0
        .id;
    db.attach(&note, "side.txt", b"attached").unwrap();
    db.link(&note, &web, RelationKind::Mentions).unwrap();
    db.link(&note, &file, RelationKind::Related).unwrap();
    db.link(&journal, &note, RelationKind::Related).unwrap();
    db.record_open(&file).unwrap();
    db.mark_reviewed(&web).unwrap();
    db.hide_suggestion(&journal, None).unwrap();
    assert_eq!(found(&mut vault, "quokka"), 3);
    assert_eq!(found(&mut vault, "دليل"), 1);

    // Editing and saving the page again keep one entry, and search follows.
    let db = vault.db().unwrap();
    db.update(
        &journal,
        &ItemInput {
            title: "Diary".into(),
            body: "numbat now".into(),
            item_type: Some("journal".into()),
            tags: vec!["zebra".into()],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(db.save_capture(&page, None, &[]).unwrap().id, web);
    assert_eq!(db.captures(&web).unwrap().len(), 2);
    assert_whole(db);
    assert_eq!(found(&mut vault, "quokka"), 2);
    assert_eq!(found(&mut vault, "numbat"), 1);

    let out = Folder::new();
    let package = out.0.join("all.zip");
    let backup = out.0.join("all.nolivo-backup");
    vault.export_package(&package).unwrap();
    vault.backup(&backup).unwrap();
    let raw = std::fs::read(&backup).unwrap();
    for secret in [&b"quokka"[..], b"numbat", b"attached"] {
        assert!(!raw.windows(secret.len()).any(|w| w == secret));
    }

    // Into two empty archives, then again: the same content, never doubled.
    for (source, secret) in [(&package, None), (&backup, Some("correct horse 1"))] {
        let fresh = Folder::new();
        let mut other = open(&fresh);
        for round in 0..2 {
            let (token, summary) = other.stage_import(source, secret).unwrap();
            assert_eq!(summary.new, if round == 0 { 4 } else { 0 });
            other.import(&token, false).unwrap();
        }
        assert_eq!(found(&mut other, "quokka"), 2);
        assert_eq!(found(&mut other, "numbat"), 1);
        let db = other.db().unwrap();
        assert_eq!(db.list().unwrap().len(), 4);
        assert_eq!(db.relations(&note).unwrap().len(), 3);
        assert_eq!(db.captures(&web).unwrap().len(), 2);
        assert_eq!(count(db, "SELECT count(*) FROM library_meta"), 1);
        assert_eq!(db.hidden_suggestions("2027-01-01").unwrap().len(), 1);
        assert_whole(db);
    }

    // Permanent delete leaves nothing behind.
    let db = vault.db().unwrap();
    for id in [&journal, &note, &web, &file] {
        db.delete(id).unwrap();
        db.purge(id).unwrap();
    }
    assert_whole(db);
    for table in [
        "items",
        "items_fts",
        "item_tags",
        "relations",
        "attachments",
        "attachment_data",
        "web_captures",
        "web_resources",
        "library_meta",
        "item_activity",
        "resurfacing_feedback",
    ] {
        assert_eq!(
            count(db, &format!("SELECT count(*) FROM {table}")),
            0,
            "{table}"
        );
    }
    assert_eq!(found(&mut vault, "quokka"), 0);
}
