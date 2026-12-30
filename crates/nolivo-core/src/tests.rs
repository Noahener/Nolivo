use crate::cipher::Lock;
use crate::keys::{Cost, Envelope, Keys};
use crate::*;

const CHEAP: Cost = Cost {
    memory_kib: 8,
    passes: 1,
    lanes: 1,
};

fn input(title: &str, body: &str) -> ItemInput {
    ItemInput {
        title: title.into(),
        body: body.into(),
        ..Default::default()
    }
}

fn dated(title: &str, date: &str, tags: &[&str]) -> ItemInput {
    ItemInput {
        event_date: Some(date.into()),
        event_precision: Some(DatePrecision::Day),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        ..input(title, "")
    }
}

/// The app only ever uses an encrypted file, so the behavior tests do too.
fn db() -> Db {
    let keys = Keys::generate().unwrap();
    let envelope = Envelope::create(&keys, "test password", "TEST", CHEAP).unwrap();
    let path = temp_dir().join("encrypted.db");
    let db = Db::open_as(&path, Some(&Lock { keys, envelope })).unwrap();
    let head = std::fs::read(&path).unwrap();
    assert!(!head.starts_with(b"SQLite format 3"), "not encrypted");
    db
}

fn titles(items: &[Item]) -> Vec<&str> {
    items.iter().map(|i| i.title.as_str()).collect()
}

fn temp_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nolivo-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn create_update_trash_restore_purge() {
    let mut db = db();
    let a = db.create(&input("أول يوم", "نص عربي and English")).unwrap();
    let b = db.create(&input("Second", "body")).unwrap();

    let a2 = db.update(&a.id, &input("معدّل", "x")).unwrap();
    assert_eq!(a2.created_at, a.created_at);

    db.delete(&b.id).unwrap();
    assert_eq!(db.list().unwrap().len(), 1);
    assert_eq!(db.list_trash().unwrap().len(), 1);
    assert!(db.search("Second").unwrap().is_empty());
    db.restore(&b.id).unwrap();
    assert_eq!(db.search("Second").unwrap().len(), 1);

    assert!(
        matches!(db.purge(&b.id), Err(Error::NotFound(_))),
        "only from the trash"
    );
    db.delete(&b.id).unwrap();
    db.purge(&b.id).unwrap();
    assert!(db.list_trash().unwrap().is_empty());
}

#[test]
fn rejects_bad_input() {
    let mut db = db();
    assert_eq!(
        db.create(&input("  ", "")).unwrap_err().code(),
        "empty_entry"
    );
    for bad in [
        "2025-02-29",
        "2025-13-01",
        "25-01-01",
        "2025-1-01x",
        "٢٠٢٥-٠١-٠١",
    ] {
        assert_eq!(
            db.create(&dated("t", bad, &[])).unwrap_err().code(),
            "bad_date",
            "{bad}"
        );
    }
    assert!(db.create(&dated("t", "2024-02-29", &[])).is_ok());
    let long = "x".repeat(501);
    assert_eq!(
        db.create(&input(&long, "")).unwrap_err().code(),
        "title_too_long"
    );
}

#[test]
fn a_failed_write_leaves_nothing_behind() {
    let mut db = db();
    db.conn
        .execute_batch(
            "CREATE TRIGGER boom BEFORE INSERT ON item_tags
                        BEGIN SELECT RAISE(ABORT, 'boom'); END;",
        )
        .unwrap();
    assert!(db.create(&dated("t", "2025-01-01", &["x"])).is_err());
    assert!(db.list().unwrap().is_empty());
}

#[test]
fn timeline_orders_by_event_date() {
    let mut db = db();
    db.create(&dated("new", "2025-05-01", &[])).unwrap();
    db.create(&dated("old", "2020-05-01", &[])).unwrap();
    db.create(&input("today", "")).unwrap();
    assert_eq!(titles(&db.list().unwrap()), ["today", "new", "old"]);
}

#[test]
fn tags_are_deduplicated_and_cleaned_up() {
    let mut db = db();
    let a = db
        .create(&dated(
            "a",
            "2025-01-01",
            &["#Books", "books ", "قِراءة", "قراءه"],
        ))
        .unwrap();
    assert_eq!(a.tags, ["Books", "قِراءة"]);
    db.delete(&a.id).unwrap();
    db.purge(&a.id).unwrap();
    let left: i64 = db
        .conn
        .query_row("SELECT count(*) FROM tags", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn search_handles_arabic_english_and_hostile_input() {
    let mut db = db();
    db.create(&input("رحلة الإسكندرية", "قَرأتُ في المكتبة على البحر"))
        .unwrap();
    db.create(&input("Trip notes", "Stoicism and مكتبة 100%_done"))
        .unwrap();
    let count = |q: &str| db.search(q).unwrap().len();

    assert_eq!(count("الاسكندريه"), 1, "alef and ta marbuta");
    assert_eq!(count("قرأت"), 1, "diacritics");
    assert_eq!(count("علي"), 1, "alef maqsura");
    assert_eq!(count("مكتبة"), 2, "matches inside الـ words");
    assert_eq!(count("STOIC"), 1, "case and partial word");
    assert_eq!(count("في"), 1, "short words are scanned");
    assert_eq!(count("مكتبة trip"), 1, "all words must match");
    assert_eq!(count("%"), 1, "LIKE wildcards are literal");
    assert_eq!(count("_"), 1);
    for hostile in [
        "\"",
        "a\" OR \"b",
        "*",
        "NEAR(",
        "'; DROP TABLE items;--",
        "\0\0\0",
        "",
    ] {
        db.search(hostile).unwrap();
    }
    assert_eq!(db.list().unwrap().len(), 2);
}

#[test]
fn relations_are_typed_directed_and_cascade() {
    let mut db = db();
    let a = db.create(&input("a", "")).unwrap();
    let b = db.create(&input("b", "")).unwrap();
    assert_eq!(
        db.link(&a.id, &a.id, RelationKind::Related)
            .unwrap_err()
            .code(),
        "self_link"
    );
    db.link(&a.id, &b.id, RelationKind::Continues).unwrap();
    db.link(&a.id, &b.id, RelationKind::Mentions).unwrap();
    assert_eq!(
        db.link(&a.id, &b.id, RelationKind::Mentions)
            .unwrap_err()
            .code(),
        "already_linked"
    );
    assert!(!db.relations(&b.id).unwrap()[0].outgoing);
    let c = db.create(&input("c", "")).unwrap();
    db.link(&a.id, &c.id, RelationKind::Related).unwrap();
    assert_eq!(
        db.link(&c.id, &a.id, RelationKind::Related)
            .unwrap_err()
            .code(),
        "already_linked"
    );
    db.delete(&c.id).unwrap();
    db.purge(&c.id).unwrap();

    db.delete(&b.id).unwrap();
    assert!(
        db.relations(&a.id).unwrap().is_empty(),
        "hidden while in the trash"
    );
    db.restore(&b.id).unwrap();
    assert_eq!(
        db.relations(&a.id).unwrap().len(),
        2,
        "kept through restore"
    );
    db.delete(&b.id).unwrap();
    db.purge(&b.id).unwrap();
    let left: i64 = db
        .conn
        .query_row("SELECT count(*) FROM relations", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn on_this_day_respects_year_precision_and_leap_day() {
    let mut db = db();
    db.create(&dated("two years", "2024-12-24", &[])).unwrap();
    db.create(&dated("same year", "2026-12-24", &[])).unwrap();
    db.create(&dated("other day", "2024-12-23", &[])).unwrap();
    db.create(&ItemInput {
        event_precision: Some(DatePrecision::Month),
        ..dated("month only", "2023-12-24", &[])
    })
    .unwrap();
    let cards = db.on_this_day("2026-12-24").unwrap();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].reasons, [Reason::OnThisDay { years: 2 }]);

    db.create(&dated("leap", "2024-02-29", &[])).unwrap();
    assert_eq!(db.on_this_day("2026-02-28").unwrap().len(), 1);
    assert!(db.on_this_day("2028-02-28").unwrap().is_empty());
}

#[test]
fn related_needs_enough_evidence_and_respects_feedback() {
    let mut db = db();
    let now = db
        .create(&dated("Walking by the lighthouse", "2026-12-20", &["sea"]))
        .unwrap();
    let strong = db
        .create(&dated("The lighthouse again", "2024-01-01", &["sea"]))
        .unwrap();
    db.create(&dated("Only a tag", "2023-01-01", &["sea"]))
        .unwrap();
    db.create(&dated("unrelated", "2022-01-01", &[])).unwrap();

    let found = db.related(&now.id, "2026-12-24", 10).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].item.id, strong.id);
    assert!(found[0].reasons.contains(&Reason::SharedTags {
        tags: vec!["sea".into()]
    }));
    assert!(found[0].reasons.contains(&Reason::SharedWords {
        words: vec!["lighthouse".into()]
    }));

    db.snooze_suggestion(&strong.id, "2026-12-24", 7).unwrap();
    assert!(db.related(&now.id, "2026-12-30", 10).unwrap().is_empty());
    assert_eq!(db.related(&now.id, "2026-12-31", 10).unwrap().len(), 1);
    db.hide_suggestion(&strong.id, None).unwrap();
    assert!(db.related(&now.id, "2099-01-01", 10).unwrap().is_empty());
}

#[test]
fn linked_entries_are_not_suggested_but_their_neighbors_count() {
    let mut db = db();
    let a = db.create(&dated("a", "2026-01-01", &["t"])).unwrap();
    let b = db.create(&dated("b", "2025-01-01", &[])).unwrap();
    let c = db.create(&dated("c", "2024-01-01", &["t"])).unwrap();
    db.link(&a.id, &b.id, RelationKind::Related).unwrap();
    db.link(&b.id, &c.id, RelationKind::Related).unwrap();
    let found = db.related(&a.id, "2026-12-24", 10).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].item.id, c.id);
}

#[test]
fn upgrades_a_p1_archive_without_losing_data_and_backs_it_up() {
    let dir = temp_dir();
    let path = dir.join("nolivo.db");
    {
        let old = rusqlite::Connection::open(&path).unwrap();
        old.execute_batch(
            "CREATE TABLE items (id TEXT PRIMARY KEY, item_type TEXT NOT NULL DEFAULT 'journal',
                title TEXT NOT NULL, body TEXT NOT NULL, created_at INTEGER NOT NULL,
                modified_at INTEGER NOT NULL, deleted_at INTEGER);
             INSERT INTO items VALUES ('keep','journal','قديم','من النسخة الأولى',
                1000000000000, 1000000000000, NULL);",
        )
        .unwrap();
    }
    {
        let db = Db::open(&path).unwrap();
        assert_eq!(db.get("keep").unwrap().title, "قديم");
        assert_eq!(db.search("الاولي").unwrap().len(), 1, "old rows are indexed");
    }
    Db::open(&path).unwrap();
    let backups = std::fs::read_dir(&dir)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|x| x == "bak")
        })
        .count();
    assert_eq!(backups, 1, "one backup, only when upgrading");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn refuses_an_archive_from_a_newer_version() {
    let dir = temp_dir();
    let path = dir.join("nolivo.db");
    rusqlite::Connection::open(&path)
        .unwrap()
        .pragma_update(None, "user_version", 99)
        .unwrap();
    assert!(matches!(Db::open(&path), Err(Error::NewerSchema(99))));
    std::fs::remove_dir_all(dir).unwrap();
}

// --- Recent entries ---

fn set_modified(db: &Db, id: &str, at: i64) {
    db.conn
        .execute("UPDATE items SET modified_at = ?2 WHERE id = ?1", (id, at))
        .unwrap();
}

#[test]
fn recent_is_empty_for_an_empty_archive() {
    assert!(db().recent(4).unwrap().is_empty());
}

#[test]
fn recent_orders_by_last_edit_and_respects_the_limit() {
    let mut db = db();
    let ids: Vec<String> = (1..=6)
        .map(|n| {
            let id = db.create(&input(&format!("e{n}"), "x")).unwrap().id;
            set_modified(&db, &id, n * 1000);
            id
        })
        .collect();
    assert_eq!(titles(&db.recent(4).unwrap()), ["e6", "e5", "e4", "e3"]);
    assert_eq!(db.recent(20).unwrap().len(), 6, "fewer than asked for");
    assert!(db.recent(0).unwrap().is_empty());

    db.delete(&ids[5]).unwrap();
    assert_eq!(titles(&db.recent(2).unwrap()), ["e5", "e4"]);

    // Editing an old entry brings it to the front.
    db.update(&ids[0], &input("e1 edited", "x")).unwrap();
    assert_eq!(titles(&db.recent(2).unwrap()), ["e1 edited", "e5"]);
}

/// The same result the Home screen used to compute from the whole timeline.
#[test]
fn recent_breaks_ties_in_timeline_order_and_loads_tags() {
    let mut db = db();
    for (title, date) in [
        ("2020", "2020-01-01"),
        ("2024", "2024-01-01"),
        ("2022", "2022-01-01"),
    ] {
        let id = db.create(&dated(title, date, &["t"])).unwrap().id;
        set_modified(&db, &id, 5000);
    }
    let recent = db.recent(2).unwrap();
    assert_eq!(titles(&recent), ["2024", "2022"]);
    assert_eq!(recent[0].tags, ["t"]);

    let mut old_way = db.list().unwrap();
    old_way.sort_by_key(|i| std::cmp::Reverse(i.modified_at));
    assert_eq!(db.recent(3).unwrap(), old_way);
}

#[test]
fn notes_have_no_date_and_stay_out_of_on_this_day() {
    let mut db = db();
    let note = ItemInput {
        item_type: Some("note".into()),
        ..input("reference", "## عنوان\n\n- [ ] task\n\n```\ncode  \n```\n")
    };
    let saved = db.create(&note).unwrap();
    assert_eq!(saved.item_type, "note");
    assert_eq!(saved.body, note.body, "Markdown is stored exactly as typed");

    let dated_note = ItemInput {
        item_type: Some("note".into()),
        ..dated("n", "2020-03-14", &[])
    };
    assert!(db.create(&dated_note).is_err());
    assert!(
        db.update(&saved.id, &dated("n", "2020-03-14", &[]))
            .is_err()
    );
    let kept = db.update(&saved.id, &input("renamed", "x")).unwrap();
    assert_eq!(kept.item_type, "note", "the kind never changes");

    db.create(&dated("journal day", "2020-03-14", &[])).unwrap();
    let later = db.create(&note).unwrap();
    db.conn
        .execute(
            "UPDATE items SET created_at = 1584187200000 WHERE id = ?1",
            [&later.id],
        )
        .unwrap();
    let found = db.on_this_day("2026-03-14").unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].item.item_type, "journal");
}
