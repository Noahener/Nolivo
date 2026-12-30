use crate::transfer::Source;
use crate::{Db, ItemInput, Reason, RelationKind, Suggestion};

/// Far enough ahead that entries made during the test are old.
const LATER: &str = "2090-06-15";

fn add(db: &mut Db, title: &str, body: &str, tags: &[&str]) -> String {
    let input = ItemInput {
        title: title.into(),
        body: body.into(),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        ..Default::default()
    };
    db.create(&input).unwrap().id
}

fn at(date: &str) -> i64 {
    let db = Db::open_in_memory().unwrap();
    db.conn
        .query_row(
            "SELECT CAST(strftime('%s', ?1) AS INTEGER) * 1000",
            [date],
            |r| r.get(0),
        )
        .unwrap()
}

/// Makes an entry look as if it was written and last edited on `date`.
fn written(db: &Db, id: &str, date: &str) {
    db.conn
        .execute(
            "UPDATE items SET created_at = ?2, modified_at = ?2 WHERE id = ?1",
            rusqlite::params![id, at(date)],
        )
        .unwrap();
}

fn ids(found: &[Suggestion]) -> Vec<&str> {
    found.iter().map(|s| s.item.id.as_str()).collect()
}

#[test]
fn age_alone_never_brings_an_entry_back() {
    let mut db = Db::open_in_memory().unwrap();
    add(&mut db, "Old and unconnected", "nothing points here", &[]);
    assert!(db.forgotten(LATER, 10).unwrap().is_empty());
}

#[test]
fn linked_entries_come_back_after_a_month_with_an_explanation() {
    let mut db = Db::open_in_memory().unwrap();
    let hub = add(&mut db, "Hub", "alpha", &[]);
    let a = add(&mut db, "A", "bravo", &[]);
    let b = add(&mut db, "B", "charlie", &[]);
    db.link(&hub, &a, RelationKind::Related).unwrap();
    db.link(&b, &hub, RelationKind::Mentions).unwrap();
    for id in [&hub, &a, &b] {
        written(&db, id, "2025-01-01");
    }
    // Only the hub has two links (score 4); one link (2) is not enough.
    let found = db.forgotten("2026-01-01", 10).unwrap();
    assert_eq!(ids(&found), [hub.as_str()]);
    assert_eq!(found[0].reasons[0], Reason::Linked { count: 2 });
    assert!(matches!(found[0].reasons[1], Reason::NotSeen { days } if days > 360));
    // Too recent to be forgotten.
    assert!(db.forgotten("2025-01-10", 10).unwrap().is_empty());
}

#[test]
fn current_tags_and_words_point_back_and_opening_or_reviewing_clears_it() {
    let mut db = Db::open_in_memory().unwrap();
    let old = add(
        &mut db,
        "Balcony",
        "tomatoes and basil seedlings",
        &["garden"],
    );
    written(&db, &old, "2024-03-01");
    let other = add(&mut db, "Taxes", "forms and receipts", &["money"]);
    written(&db, &other, "2024-03-01");
    let now = add(&mut db, "Spring", "basil seedlings again", &["garden"]);
    written(&db, &now, "2026-03-01");

    let found = db.forgotten("2026-03-05", 10).unwrap();
    assert_eq!(ids(&found), [old.as_str()]);
    assert!(found[0].reasons.contains(&Reason::RecentTags {
        tags: vec!["garden".into()]
    }));
    assert!(
        found[0]
            .reasons
            .iter()
            .any(|r| matches!(r, Reason::RecentWords { words } if words.contains(&"basil".into())))
    );

    // Opening is recorded at the real time, after the pretend today.
    let before = db.get(&old).unwrap();
    db.record_open(&old).unwrap();
    assert_eq!(db.get(&old).unwrap(), before, "looking changes nothing");
    assert!(db.forgotten("2026-03-05", 10).unwrap().is_empty());
}

#[test]
fn opening_counts_visits_not_renders() {
    let mut db = Db::open_in_memory().unwrap();
    let id = add(&mut db, "Recipe", "lentils", &[]);
    written(&db, &id, "2025-01-01");
    for _ in 0..5 {
        db.record_open(&id).unwrap();
    }
    let count = |db: &Db| -> u32 {
        db.conn
            .query_row("SELECT open_count FROM item_activity", [], |r| r.get(0))
            .unwrap()
    };
    assert_eq!(count(&db), 1);
    for _ in 0..2 {
        db.conn
            .execute("UPDATE item_activity SET last_opened = 0", [])
            .unwrap();
        db.record_open(&id).unwrap();
    }
    assert_eq!(count(&db), 3);

    // Opened three times long ago, plus one link: enough.
    let other = add(&mut db, "Other", "rice", &[]);
    db.link(&id, &other, RelationKind::Related).unwrap();
    db.conn
        .execute(
            "UPDATE item_activity SET last_opened = ?1",
            [at("2025-02-01")],
        )
        .unwrap();
    let found = db.forgotten(LATER, 10).unwrap();
    assert_eq!(found[0].item.id, id);
    assert!(found[0].reasons.contains(&Reason::OftenOpened { times: 3 }));
}

#[test]
fn snooze_dismiss_hide_and_undo() {
    let mut db = Db::open_in_memory().unwrap();
    let hub = add(&mut db, "Hub", "alpha", &[]);
    let a = add(&mut db, "A", "bravo", &[]);
    let b = add(&mut db, "B", "charlie", &[]);
    db.link(&hub, &a, RelationKind::Related).unwrap();
    db.link(&hub, &b, RelationKind::Related).unwrap();
    for id in [&hub, &a, &b] {
        written(&db, id, "2025-01-01");
    }
    let shown = |db: &Db, day: &str| !db.forgotten(day, 10).unwrap().is_empty();

    db.snooze_suggestion(&hub, "2026-01-01", 7).unwrap();
    assert!(!shown(&db, "2026-01-07"));
    assert!(shown(&db, "2026-01-08"));
    db.undo_suggestion(&hub).unwrap();
    assert!(shown(&db, "2026-01-02"));

    db.dismiss_suggestion(&hub, "2026-01-01").unwrap();
    assert!(!shown(&db, "2026-03-31"));
    let hidden = db.hidden_suggestions("2026-03-31").unwrap();
    assert_eq!(hidden.len(), 1);
    assert_eq!(hidden[0].kind, "dismissed");
    assert_eq!(hidden[0].until.as_deref(), Some("2026-04-01"));
    // It returns, ranked one lower for having been dismissed.
    assert!(shown(&db, "2026-04-01"));
    assert!(db.hidden_suggestions("2026-04-01").unwrap().is_empty());

    db.hide_suggestion(&hub, None).unwrap();
    assert!(!shown(&db, LATER));
    assert_eq!(db.hidden_suggestions(LATER).unwrap()[0].kind, "hidden");
    db.undo_suggestion(&hub).unwrap();
    assert!(db.hidden_suggestions("2026-05-01").unwrap().is_empty());
    assert_eq!(db.list().unwrap().len(), 3, "nothing was deleted");
}

#[test]
fn repeated_dismissal_outweighs_weak_evidence() {
    let mut db = Db::open_in_memory().unwrap();
    let hub = add(&mut db, "Hub", "alpha", &[]);
    let a = add(&mut db, "A", "bravo", &[]);
    let b = add(&mut db, "B", "charlie", &[]);
    db.link(&hub, &a, RelationKind::Related).unwrap();
    db.link(&hub, &b, RelationKind::Related).unwrap();
    for id in [&hub, &a, &b] {
        written(&db, id, "2025-01-01");
    }
    db.dismiss_suggestion(&hub, "2025-02-01").unwrap();
    db.dismiss_suggestion(&hub, "2025-06-01").unwrap();
    assert!(db.forgotten(LATER, 10).unwrap().is_empty());
}

#[test]
fn deleted_entries_are_never_suggested_and_purge_removes_their_history() {
    let mut db = Db::open_in_memory().unwrap();
    let hub = add(&mut db, "Hub", "alpha", &[]);
    let a = add(&mut db, "A", "bravo", &[]);
    let b = add(&mut db, "B", "charlie", &[]);
    db.link(&hub, &a, RelationKind::Related).unwrap();
    db.link(&hub, &b, RelationKind::Related).unwrap();
    db.record_open(&hub).unwrap();
    db.hide_suggestion(&hub, None).unwrap();
    db.delete(&hub).unwrap();
    assert!(db.forgotten(LATER, 10).unwrap().is_empty());
    assert!(db.hidden_suggestions(LATER).unwrap().is_empty());
    db.purge(&hub).unwrap();
    let left: i64 = db
        .conn
        .query_row(
            "SELECT (SELECT count(*) FROM item_activity)
                  + (SELECT count(*) FROM resurfacing_feedback)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
    assert!(db.record_open(&hub).is_err());
}

#[test]
fn saved_pages_appear_on_this_day_after_journal_entries() {
    let mut db = Db::open_in_memory().unwrap();
    let journal = add(&mut db, "Diary", "a day", &[]);
    written(&db, &journal, "2025-06-15");
    let mut pages = Vec::new();
    for n in 0..3 {
        let id = add(&mut db, &format!("Page {n}"), "text", &[]);
        db.conn
            .execute("UPDATE items SET item_type = 'web' WHERE id = ?1", [&id])
            .unwrap();
        written(&db, &id, "2025-06-15");
        pages.push(id);
    }
    let note = add(&mut db, "Note", "text", &[]);
    db.conn
        .execute("UPDATE items SET item_type = 'note' WHERE id = ?1", [&note])
        .unwrap();
    written(&db, &note, "2025-06-15");

    let found = db.on_this_day("2026-06-15").unwrap();
    assert_eq!(found.len(), 3, "one journal entry and two pages");
    assert_eq!(found[0].item.id, journal);
    assert_eq!(found[0].reasons, [Reason::OnThisDay { years: 1 }]);
    assert_eq!(found[1].reasons, [Reason::AddedOnThisDay { years: 1 }]);
    assert!(!ids(&found).contains(&note.as_str()));
}

#[test]
fn a_tag_on_everything_is_not_evidence() {
    let mut db = Db::open_in_memory().unwrap();
    let first = add(&mut db, "one", "aaa", &["all", "daily"]);
    for n in 0..30 {
        add(&mut db, &format!("e{n}"), "bbb", &["all", "daily"]);
    }
    assert!(db.related(&first, LATER, 5).unwrap().is_empty());
}

#[test]
fn topics_count_tags_and_words_in_both_languages() {
    let mut db = Db::open_in_memory().unwrap();
    for n in 0..3 {
        add(
            &mut db,
            "",
            &format!("gardening notes {n} الحديقة"),
            &["home"],
        );
    }
    for n in 0..5 {
        add(&mut db, "", &format!("unrelated{n}"), &[]);
    }
    let topics = db.topics().unwrap();
    assert_eq!(topics.tags[0].name, "home");
    assert_eq!(topics.tags[0].count, 3);
    let words: Vec<&str> = topics.words.iter().map(|w| w.name.as_str()).collect();
    assert!(words.contains(&"gardening"));
    assert!(words.contains(&"الحديقة"));
    // A topic word can be searched for.
    assert_eq!(db.search("الحديقه").unwrap().len(), 3);
}

/// Run with: cargo test --release -p nolivo-core large_archive_memory -- --ignored --nocapture
#[test]
#[ignore]
fn large_archive_memory() {
    // Encrypted and on disk, as in the app.
    let folder = crate::library_tests::Folder::new();
    let mut vault = crate::library_tests::open(&folder);
    let db = vault.db().unwrap();
    let words = [
        "garden",
        "travel",
        "family",
        "work",
        "books",
        "music",
        "health",
        "الحديقة",
        "السفر",
        "العيلة",
    ];
    let mut all = Vec::new();
    for n in 0..20_000usize {
        let body = format!(
            "{} {} {} entry number {n} with a little more text to be realistic",
            words[n % 10],
            words[(n / 7) % 10],
            words[(n / 11) % 10]
        );
        all.push(add(
            db,
            &format!("Entry {n}"),
            &body,
            &[&format!("t{}", n % 200)],
        ));
    }
    for n in (0..10_000).step_by(2) {
        db.link(&all[n], &all[n + 1], RelationKind::Related)
            .unwrap();
        db.link(&all[n], &all[(n + 3) % 20_000], RelationKind::Related)
            .unwrap();
    }
    db.conn
        .execute("UPDATE items SET created_at = 0, modified_at = 0", [])
        .unwrap();
    for id in all.iter().take(10) {
        written(db, id, "2090-06-01");
    }
    let time = |name: &str, f: &dyn Fn()| {
        let start = std::time::Instant::now();
        f();
        eprintln!("{name}: {:?}", start.elapsed());
    };
    time("forgotten", &|| {
        assert!(!db.forgotten(LATER, 6).unwrap().is_empty())
    });
    time("on_this_day", &|| drop(db.on_this_day(LATER).unwrap()));
    time("related", &|| drop(db.related(&all[0], LATER, 5).unwrap()));
    time("topics", &|| drop(db.topics().unwrap()));
    time("record_open", &|| db.record_open(&all[5]).unwrap());
}

#[test]
fn choices_and_reviews_travel_with_a_package_but_open_history_does_not() {
    let dir = std::env::temp_dir().join(format!("nolivo-memory-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut from = Db::open_in_memory().unwrap();
    let id = add(&mut from, "Kept", "text", &[]);
    from.dismiss_suggestion(&id, "2026-01-01").unwrap();
    from.mark_reviewed(&id).unwrap();
    from.record_open(&id).unwrap();
    let package = dir.join("all.zip");
    from.export_package(&package).unwrap();

    let mut to = Db::open_in_memory().unwrap();
    let records = crate::transfer::read_package(&package).unwrap();
    to.merge(&records, &mut Source::Package(package), false, true)
        .unwrap();
    let hidden = to.hidden_suggestions("2026-01-02").unwrap();
    assert_eq!(hidden[0].kind, "dismissed");
    assert_eq!(hidden[0].until.as_deref(), Some("2026-04-01"));
    let (reviewed, opened): (bool, i64) = to
        .conn
        .query_row(
            "SELECT last_reviewed IS NOT NULL, open_count FROM item_activity",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(reviewed);
    assert_eq!(opened, 0);
    std::fs::remove_dir_all(&dir).unwrap();
}
