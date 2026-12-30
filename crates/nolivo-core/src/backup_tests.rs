//! All data here is synthetic.

use crate::backup::{copy_new, publish_by_rename, replace_file};
use crate::*;
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};

/// A scratch folder that is removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("nolivo-backup-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }
    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    fn files(&self, name: &str) -> Vec<PathBuf> {
        fs::read_dir(self.at(name))
            .map(|d| d.map(|e| e.unwrap().path()).collect())
            .unwrap_or_default()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn input(title: &str) -> ItemInput {
    ItemInput {
        title: title.into(),
        body: "نص تجريبي synthetic text".into(),
        ..Default::default()
    }
}

/// An archive with every kind of stored data.
fn archive(dir: &Folder) -> (PathBuf, Db) {
    let path = dir.at("nolivo.db");
    let mut db = Db::open(&path).unwrap();
    let a = db
        .create(&ItemInput {
            event_date: Some("2024-02-29".into()),
            event_precision: Some(DatePrecision::Day),
            tags: vec!["sea".into(), "بحر".into()],
            ..input("first")
        })
        .unwrap();
    let b = db.create(&input("second")).unwrap();
    let c = db.create(&input("trashed")).unwrap();
    db.link(&a.id, &b.id, RelationKind::InspiredBy).unwrap();
    db.hide_suggestion(&b.id, Some("2030-01-01")).unwrap();
    db.delete(&c.id).unwrap();
    (path, db)
}

/// Every stored row, to compare archives exactly.
fn dump(path: &Path) -> Vec<String> {
    let conn = Connection::open(path).unwrap();
    let mut rows = Vec::new();
    for table in [
        "items",
        "tags",
        "item_tags",
        "relations",
        "resurfacing_feedback",
        "item_activity",
    ] {
        let mut stmt = conn
            .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
            .unwrap();
        let columns = stmt.column_count();
        let mut found = stmt.query([]).unwrap();
        while let Some(row) = found.next().unwrap() {
            let values: Vec<rusqlite::types::Value> =
                (0..columns).map(|i| row.get(i).unwrap()).collect();
            rows.push(format!("{table}: {values:?}"));
        }
    }
    rows
}

fn good_backup(dir: &Folder) -> (PathBuf, PathBuf, Db) {
    let (path, db) = archive(dir);
    let outside = dir.at("outside");
    fs::create_dir_all(&outside).unwrap();
    let backup = outside.join("good.nolivo-backup");
    db.backup_to(&backup).unwrap();
    (path, backup, db)
}

fn stage_error(dir: &Folder, file: &Path) -> &'static str {
    let code = stage_backup(file, &dir.at("staging")).unwrap_err().code();
    assert!(dir.files("staging").is_empty(), "staging copy left behind");
    code
}

#[test]
fn round_trip_restores_every_row() {
    let dir = Folder::new();
    let (path, backup, mut db) = good_backup(&dir);
    let before = dump(&path);
    let expected = db.info().unwrap();

    db.create(&input("written after the backup")).unwrap();
    let after_change = dump(&path);

    let staged = stage_backup(&backup, &dir.at("staging")).unwrap();
    assert_eq!(staged.info, expected);
    assert_eq!((expected.entries, expected.trashed), (2, 1));
    let mut slot = Some(db);
    let safety = restore_archive(&mut slot, &path, staged, &dir.at("safety"))
        .unwrap()
        .unwrap();

    assert_eq!(dump(&path), before);
    assert_eq!(
        dump(&safety),
        after_change,
        "safety copy holds what was replaced"
    );
    let db = slot.unwrap();
    assert_eq!(db.search("بحر").unwrap().len(), 1);
    assert!(db.search("written after").unwrap().is_empty());
    assert!(dir.files("staging").is_empty());
}

#[test]
fn a_backup_never_replaces_an_existing_file() {
    let dir = Folder::new();
    let (_, db) = archive(&dir);
    let target = dir.at("mine.nolivo-backup");
    fs::write(&target, b"something precious").unwrap();

    assert_eq!(db.backup_to(&target).unwrap_err().code(), "backup_exists");
    assert_eq!(
        copy_new(&dir.at("nolivo.db"), &target).unwrap_err().code(),
        "backup_exists"
    );
    assert_eq!(
        db.backup_to(&dir.at("nolivo.db")).unwrap_err().code(),
        "backup_exists"
    );
    assert_eq!(fs::read(&target).unwrap(), b"something precious");

    #[cfg(unix)]
    {
        let link = dir.at("dangling");
        std::os::unix::fs::symlink(dir.at("nowhere"), &link).unwrap();
        assert_eq!(db.backup_to(&link).unwrap_err().code(), "backup_exists");
        assert!(!dir.at("nowhere").exists());
    }
}

#[test]
fn a_failed_backup_leaves_no_file() {
    let dir = Folder::new();
    let (_, db) = archive(&dir);
    let target = dir.at("missing folder").join("x.nolivo-backup");
    assert_eq!(db.backup_to(&target).unwrap_err().code(), "backup_failed");
    assert!(!target.exists());
    let leftovers = dir
        .files("")
        .into_iter()
        .filter(|p| p.to_string_lossy().contains("partial"));
    assert_eq!(leftovers.count(), 0);
}

#[test]
fn rejects_files_that_are_not_backups() {
    let dir = Folder::new();
    let (_, backup, _db) = good_backup(&dir);
    let file = dir.at("candidate");

    assert_eq!(stage_error(&dir, &dir.at("absent")), "backup_unreadable");
    assert_eq!(stage_error(&dir, &dir.0), "backup_unreadable");
    fs::write(&file, b"").unwrap();
    assert_eq!(stage_error(&dir, &file), "not_a_backup");
    fs::write(&file, "just some text, long enough to have a header").unwrap();
    assert_eq!(stage_error(&dir, &file), "not_a_backup");

    fs::remove_file(&file).unwrap();
    Connection::open(&file)
        .unwrap()
        .execute_batch("CREATE TABLE other (x)")
        .unwrap();
    assert_eq!(stage_error(&dir, &file), "not_a_backup");

    fs::copy(&backup, &file).unwrap();
    fs::write(dir.at("candidate-journal"), b"pending").unwrap();
    assert_eq!(stage_error(&dir, &file), "backup_incomplete");
}

#[test]
fn rejects_damaged_backups() {
    let dir = Folder::new();
    let (_, backup, _db) = good_backup(&dir);
    let bytes = fs::read(&backup).unwrap();
    let file = dir.at("candidate");

    for keep in [100, 4096, bytes.len() / 2, bytes.len() - 4096] {
        fs::write(&file, &bytes[..keep]).unwrap();
        let code = stage_error(&dir, &file);
        assert!(
            ["backup_damaged", "not_a_backup"].contains(&code),
            "{keep}: {code}"
        );
    }
    // Overwrite each page after the first with noise, one at a time.
    let mut rejected = 0;
    for page in 1..bytes.len() / 4096 {
        let mut broken = bytes.clone();
        broken[page * 4096..(page + 1) * 4096].fill(0xA5);
        fs::write(&file, &broken).unwrap();
        match stage_backup(&file, &dir.at("staging")) {
            // Allowed only if the noise hit data that is rebuilt or unused.
            Ok(staged) => assert_eq!((staged.info.entries, staged.info.trashed), (2, 1)),
            Err(e) => {
                assert!(
                    ["backup_damaged", "not_a_backup"].contains(&e.code()),
                    "{}",
                    e.code()
                );
                rejected += 1;
            }
        }
    }
    assert!(rejected >= 5, "only {rejected} damaged pages were rejected");
}

#[test]
fn rejects_tampered_or_newer_backups() {
    let dir = Folder::new();
    let (_, backup, _db) = good_backup(&dir);
    let tampered = |sql: &str| {
        let file = dir.at("candidate");
        let _ = fs::remove_file(&file);
        fs::copy(&backup, &file).unwrap();
        Connection::open(&file).unwrap().execute_batch(sql).unwrap();
        stage_error(&dir, &file)
    };
    assert_eq!(tampered("PRAGMA user_version = 99"), "newer_schema");
    assert_eq!(
        tampered("CREATE TRIGGER t AFTER INSERT ON items BEGIN DELETE FROM items; END"),
        "not_a_backup"
    );
    assert_eq!(tampered("CREATE VIEW v AS SELECT 1"), "not_a_backup");
    assert_eq!(tampered("DROP TABLE relations"), "not_a_backup");
    assert_eq!(
        tampered("UPDATE items SET event_date = 'soon', event_precision = 'day'"),
        "backup_damaged"
    );
    assert_eq!(
        tampered("UPDATE items SET title = x'00ff'"),
        "backup_damaged"
    );
    assert_eq!(
        tampered("UPDATE items SET created_at = 'now'"),
        "backup_damaged"
    );
    assert_eq!(
        tampered("PRAGMA foreign_keys = OFF; DELETE FROM items"),
        "backup_damaged"
    );
}

#[test]
fn restores_a_pre_upgrade_p1_backup() {
    let dir = Folder::new();
    let old = dir.at("old.bak");
    Connection::open(&old)
        .unwrap()
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS items (
                id          TEXT PRIMARY KEY,
                item_type   TEXT NOT NULL DEFAULT 'journal',
                title       TEXT NOT NULL,
                body        TEXT NOT NULL,
                created_at  INTEGER NOT NULL,
                modified_at INTEGER NOT NULL,
                deleted_at  INTEGER
            );
            INSERT INTO items VALUES ('k','journal','from P1','synthetic',1,1,NULL);",
        )
        .unwrap();
    let original = fs::read(&old).unwrap();
    let (path, db) = archive(&dir);
    let staged = stage_backup(&old, &dir.at("staging")).unwrap();
    let mut slot = Some(db);
    restore_archive(&mut slot, &path, staged, &dir.at("safety")).unwrap();
    assert_eq!(slot.unwrap().search("from P1").unwrap().len(), 1);
    assert_eq!(
        fs::read(&old).unwrap(),
        original,
        "the chosen file is only read"
    );

    // The upgraded archive can itself be backed up and staged.
    let upgraded = dir.at("upgraded.nolivo-backup");
    Db::open(&path).unwrap().backup_to(&upgraded).unwrap();
    stage_backup(&upgraded, &dir.at("staging")).unwrap();
}

#[test]
fn restore_aborts_if_the_current_archive_cannot_be_saved() {
    let dir = Folder::new();
    let (path, backup, mut db) = good_backup(&dir);
    db.create(&input("newer")).unwrap();
    let before = dump(&path);
    let staged = stage_backup(&backup, &dir.at("staging")).unwrap();
    // A file where the safety folder should be.
    fs::write(dir.at("safety"), b"in the way").unwrap();

    let mut slot = Some(db);
    let error = restore_archive(&mut slot, &path, staged, &dir.at("safety")).unwrap_err();
    assert_eq!(error.code(), "safety_backup_failed");
    assert_eq!(dump(&path), before);
    assert_eq!(slot.unwrap().list().unwrap().len(), 3);
}

#[test]
fn a_write_failure_during_restore_keeps_the_current_archive() {
    let dir = Folder::new();
    let path = dir.at("nolivo.db");
    let mut big = Db::open(&dir.at("big.db")).unwrap();
    for i in 0..200 {
        big.create(&ItemInput {
            body: "synthetic ".repeat(500),
            ..input(&format!("big {i}"))
        })
        .unwrap();
    }
    let backup = dir.at("big.nolivo-backup");
    big.backup_to(&backup).unwrap();

    let mut db = Db::open(&path).unwrap();
    db.create(&input("small archive")).unwrap();
    let before = dump(&path);
    // Simulates a full disk: the archive may not grow.
    let pages: i64 = db
        .conn
        .query_row("PRAGMA page_count", [], |r| r.get(0))
        .unwrap();
    db.conn
        .query_row(&format!("PRAGMA max_page_count = {pages}"), [], |_| Ok(()))
        .unwrap();

    let staged = stage_backup(&backup, &dir.at("staging")).unwrap();
    let mut slot = Some(db);
    let error = restore_archive(&mut slot, &path, staged, &dir.at("safety")).unwrap_err();
    assert_eq!(error.code(), "restore_failed");
    assert_eq!(dump(&path), before);
    assert_eq!(slot.unwrap().list().unwrap().len(), 1);
    assert_eq!(dir.files("safety").len(), 1);
}

#[test]
fn a_damaged_archive_is_reported_kept_and_can_be_replaced() {
    let dir = Folder::new();
    let (path, backup, db) = good_backup(&dir);
    drop(db);
    let garbage = b"this is no longer a database".repeat(200);
    fs::write(&path, &garbage).unwrap();
    assert!(Db::open_checked(&path).is_err());
    assert_eq!(
        fs::read(&path).unwrap(),
        garbage,
        "opening must not modify it"
    );

    let staged = stage_backup(&backup, &dir.at("staging")).unwrap();
    let mut slot = None;
    let kept = restore_archive(&mut slot, &path, staged, &dir.at("safety"))
        .unwrap()
        .unwrap();
    assert_eq!(fs::read(kept.join("nolivo.db")).unwrap(), garbage);
    assert_eq!(slot.unwrap().list().unwrap().len(), 2);
}

#[test]
fn damage_found_while_open_still_allows_restore() {
    let dir = Folder::new();
    let (path, backup, db) = good_backup(&dir);
    drop(db);
    let mut bytes = fs::read(&path).unwrap();
    bytes[4096..3 * 4096].fill(0xA5);
    fs::write(&path, &bytes).unwrap();

    // `open` only reads the header, so this can succeed on a damaged file.
    let Ok(db) = Db::open(&path) else {
        panic!("expected a file that opens but is damaged inside");
    };
    let staged = stage_backup(&backup, &dir.at("staging")).unwrap();
    let mut slot = Some(db);
    let kept = restore_archive(&mut slot, &path, staged, &dir.at("safety"))
        .unwrap()
        .unwrap();
    assert_eq!(fs::read(kept.join("nolivo.db")).unwrap(), bytes);
    assert_eq!(slot.unwrap().list().unwrap().len(), 2);
}

#[test]
fn detects_destinations_inside_the_archive_folder() {
    let dir = Folder::new();
    let data = dir.at("data");
    fs::create_dir_all(data.join("sub")).unwrap();
    assert!(is_inside(&data.join("x"), &data));
    assert!(is_inside(&data.join("sub/x"), &data));
    assert!(is_inside(&data.join("sub/../x"), &data));
    assert!(!is_inside(&dir.at("x"), &data));
}

#[test]
fn restore_refuses_an_archive_that_another_process_holds() {
    let dir = Folder::new();
    let (path, backup, db) = good_backup(&dir);
    drop(db);
    let before = fs::read(&path).unwrap();
    let other = Connection::open(&path).unwrap();
    other.execute_batch("BEGIN EXCLUSIVE").unwrap();

    let staged = stage_backup(&backup, &dir.at("staging")).unwrap();
    let mut slot = None;
    let error = restore_archive(&mut slot, &path, staged, &dir.at("safety")).unwrap_err();
    assert_eq!(error.code(), "archive_busy");
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn a_locked_archive_is_never_replaced() {
    let dir = Folder::new();
    let (path, backup, db) = good_backup(&dir);
    let other = Connection::open(&path).unwrap();
    other
        .execute_batch("BEGIN EXCLUSIVE; UPDATE items SET title = 'mine'")
        .unwrap();

    let staged = stage_backup(&backup, &dir.at("staging")).unwrap();
    let mut slot = Some(db);
    let error = restore_archive(&mut slot, &path, staged, &dir.at("safety")).unwrap_err();
    assert_eq!(error.code(), "archive_busy");
    assert!(slot.is_some());
    other.execute_batch("COMMIT").unwrap();
    assert_eq!(slot.unwrap().list().unwrap()[0].title, "mine");
}

#[test]
fn rejects_values_the_app_could_not_read() {
    let dir = Folder::new();
    let (_, backup, _db) = good_backup(&dir);
    for sql in [
        "UPDATE items SET item_type = CAST(x'ff' AS TEXT)",
        "UPDATE relations SET kind = x'00'",
        "UPDATE items SET modified_at = 9000000000000000000",
        "UPDATE items SET deleted_at = -1",
        "UPDATE resurfacing_feedback SET snoozed_until = 'later'",
    ] {
        let file = dir.at("candidate");
        let _ = fs::remove_file(&file);
        fs::copy(&backup, &file).unwrap();
        Connection::open(&file).unwrap().execute_batch(sql).unwrap();
        assert_eq!(stage_error(&dir, &file), "backup_damaged", "{sql}");
    }
}

#[test]
fn rejects_another_encoding_and_changed_text_inside_the_schema() {
    let dir = Folder::new();
    let (path, _, _db) = good_backup(&dir);
    let schema: Vec<String> = {
        let conn = Connection::open(&path).unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT sql FROM sqlite_master WHERE sql IS NOT NULL
                      AND name NOT LIKE 'items_fts_%' ORDER BY rowid",
            )
            .unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect()
    };
    let build = |file: &Path, setup: &str, change: fn(&str) -> String| {
        let conn = Connection::open(file).unwrap();
        conn.execute_batch(setup).unwrap();
        for sql in &schema {
            conn.execute_batch(&change(sql)).unwrap();
        }
        conn.pragma_update(None, "user_version", 1).unwrap();
    };
    let utf16 = dir.at("utf16");
    build(&utf16, "PRAGMA encoding = 'UTF-16le'", str::to_string);
    assert_eq!(stage_error(&dir, &utf16), "not_a_backup");

    let spaced = dir.at("spaced");
    build(&spaced, "", |sql| sql.replace("'day'", "'d ay'"));
    assert_eq!(stage_error(&dir, &spaced), "not_a_backup");
}

#[test]
fn a_failed_file_swap_reopens_the_old_archive() {
    let dir = Folder::new();
    let (path, backup, db) = good_backup(&dir);
    drop(db);
    let mut bytes = fs::read(&path).unwrap();
    bytes[4096..3 * 4096].fill(0xA5);
    fs::write(&path, &bytes).unwrap();

    let staged = stage_backup(&backup, &dir.at("staging")).unwrap();
    fs::remove_file(&staged.path).unwrap(); // makes the rename fail
    let mut slot = Some(Db::open(&path).unwrap());
    let error = restore_archive(&mut slot, &path, staged, &dir.at("safety")).unwrap_err();
    assert_eq!(error.code(), "restore_failed");
    assert!(slot.is_some());
    assert_eq!(fs::read(&path).unwrap(), bytes);
}

#[test]
fn publishing_without_hard_links_never_replaces_a_file() {
    let dir = Folder::new();
    let (temporary, target) = (dir.at("temporary"), dir.at("target"));
    fs::write(&temporary, b"new").unwrap();
    fs::write(&target, b"precious").unwrap();
    assert_eq!(
        publish_by_rename(&temporary, &target).unwrap_err().code(),
        "backup_exists"
    );
    assert_eq!(fs::read(&target).unwrap(), b"precious");
    publish_by_rename(&temporary, &dir.at("fresh")).unwrap();
    assert_eq!(fs::read(dir.at("fresh")).unwrap(), b"new");
}

#[test]
fn startup_problems_are_told_apart() {
    let dir = Folder::new();
    let (path, db) = archive(&dir);
    drop(db);
    let problem = || open_problem(&Db::open_checked(&path).err().unwrap());
    let other = Connection::open(&path).unwrap();
    other.execute_batch("BEGIN EXCLUSIVE").unwrap();
    assert_eq!(problem(), "archive_busy");
    drop(other);
    fs::write(&path, b"not a database at all".repeat(300)).unwrap();
    assert_eq!(problem(), "archive_damaged");
}

// --- Replacing a damaged archive file ---

/// A damaged archive with a leftover journal, and a validated replacement.
fn damaged(dir: &Folder) -> (PathBuf, Vec<u8>, StagedBackup) {
    let (path, backup, db) = good_backup(dir);
    drop(db);
    let garbage = b"synthetic damage".repeat(300);
    fs::write(&path, &garbage).unwrap();
    fs::write(dir.at("nolivo.db-journal"), b"old journal").unwrap();
    let staged = stage_backup(&backup, &dir.at("staging")).unwrap();
    (path, garbage, staged)
}

fn refused() -> std::io::Error {
    std::io::Error::from(std::io::ErrorKind::PermissionDenied)
}

fn assert_untouched(dir: &Folder, path: &Path, garbage: &[u8]) {
    assert_eq!(fs::read(path).unwrap(), garbage);
    assert_eq!(
        fs::read(dir.at("nolivo.db-journal")).unwrap(),
        b"old journal"
    );
    assert!(!dir.at("nolivo.db.incoming").exists());
}

#[test]
fn a_replacement_that_cannot_be_put_beside_the_archive_changes_nothing() {
    let dir = Folder::new();
    let (path, garbage, staged) = damaged(&dir);
    let error = replace_file(&path, &staged, &dir.at("safety"), |_, _| Err(refused())).unwrap_err();
    assert_eq!(error.code(), "restore_failed");
    assert_untouched(&dir, &path, &garbage);
}

#[test]
fn a_failed_swap_puts_the_old_files_back_and_withdraws_the_replacement() {
    let dir = Folder::new();
    let (path, garbage, staged) = damaged(&dir);
    let error = replace_file(&path, &staged, &dir.at("safety"), |from, to| {
        // The first rename succeeds; taking the archive's name does not.
        if to.ends_with("nolivo.db") {
            Err(refused())
        } else {
            fs::rename(from, to)
        }
    })
    .unwrap_err();
    assert_eq!(error.code(), "restore_failed");
    assert_untouched(&dir, &path, &garbage);
    let kept = &dir.files("safety")[0];
    assert_eq!(fs::read(kept.join("nolivo.db")).unwrap(), garbage);
    // Nothing is applied behind the user's back at the next start.
    assert!(Db::open_checked(&path).is_err());
}

/// Every state a crash can leave after the replacement has been put in place.
#[test]
fn an_interrupted_swap_is_finished_at_the_next_start() {
    for (journal_left, archive_left) in [(true, true), (false, true), (false, false)] {
        let dir = Folder::new();
        let (path, _, staged) = damaged(&dir);
        copy_new(&staged.path, &dir.at("nolivo.db.incoming")).unwrap();
        if !journal_left {
            fs::remove_file(dir.at("nolivo.db-journal")).unwrap();
        }
        if !archive_left {
            fs::remove_file(&path).unwrap();
        }
        let db = Db::open_checked(&path).unwrap();
        // Never a new, empty archive in place of the missing one.
        assert_eq!(db.list().unwrap().len(), 2);
        assert!(!dir.at("nolivo.db.incoming").exists());
        assert!(!dir.at("nolivo.db-journal").exists());
    }
}

#[test]
fn an_unfinishable_swap_is_reported_and_keeps_the_replacement() {
    let dir = Folder::new();
    let path = dir.at("nolivo.db");
    // A folder in the archive's place cannot be renamed over.
    fs::create_dir_all(path.join("occupied")).unwrap();
    fs::write(dir.at("nolivo.db.incoming"), b"replacement").unwrap();
    let Err(error) = Db::open_checked(&path) else {
        panic!("must not open");
    };
    assert_eq!(open_problem(&error), "restore_pending");
    assert_eq!(
        fs::read(dir.at("nolivo.db.incoming")).unwrap(),
        b"replacement"
    );
}

#[test]
fn no_safety_copy_means_no_replacement_of_a_damaged_archive() {
    let dir = Folder::new();
    let (path, garbage, staged) = damaged(&dir);
    fs::write(dir.at("safety"), b"in the way").unwrap();
    let mut slot = None;
    let error = restore_archive(&mut slot, &path, staged, &dir.at("safety")).unwrap_err();
    assert_eq!(error.code(), "safety_backup_failed");
    assert_untouched(&dir, &path, &garbage);
}

#[test]
fn a_staging_failure_leaves_the_archive_alone() {
    let dir = Folder::new();
    let (path, backup, _db) = good_backup(&dir);
    let before = dump(&path);
    fs::write(dir.at("staging"), b"in the way").unwrap();
    assert!(stage_backup(&backup, &dir.at("staging")).is_err());
    assert_eq!(dump(&path), before);
}

#[test]
fn an_archive_that_cannot_be_read_is_not_replaced() {
    let dir = Folder::new();
    let (_, backup, db) = good_backup(&dir);
    drop(db);
    // SQLite cannot open a folder; this is not damage to the content.
    let path = dir.at("folder.db");
    fs::create_dir_all(&path).unwrap();
    let staged = stage_backup(&backup, &dir.at("staging")).unwrap();
    let mut slot = None;
    let error = restore_archive(&mut slot, &path, staged, &dir.at("safety")).unwrap_err();
    assert_eq!(error.code(), "archive_unreadable");
    assert!(path.is_dir());
}

/// Windows only: another program holding the file without sharing deletion.
#[cfg(windows)]
#[test]
fn a_file_held_open_by_another_program_is_not_replaced() {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let dir = Folder::new();
    let (path, garbage, staged) = damaged(&dir);
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&path)
        .unwrap();
    let mut slot = None;
    assert!(restore_archive(&mut slot, &path, staged, &dir.at("safety")).is_err());
    drop(held);
    assert_eq!(fs::read(&path).unwrap(), garbage);
    assert!(!dir.at("nolivo.db.incoming").exists());
}
