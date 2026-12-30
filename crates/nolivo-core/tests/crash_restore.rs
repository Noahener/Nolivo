//! Kills a process in the middle of a restore and checks what is left.
//! The archive must be exactly the old one or exactly the new one.
//! All data is synthetic.

use nolivo_core::{Db, ItemInput, restore_archive, stage_backup};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

const CHILD: &str = "NOLIVO_CRASH_DIR";
const DAMAGED_CHILD: &str = "NOLIVO_CRASH_DAMAGED_DIR";

fn fill(path: &Path, label: &str, count: usize) -> Db {
    let mut db = Db::open(path).unwrap();
    for i in 0..count {
        db.create(&ItemInput {
            title: format!("{label} {i}"),
            body: "synthetic ".repeat(400),
            ..Default::default()
        })
        .unwrap();
    }
    db
}

/// Runs in the child process: restore, then exit.
fn child(dir: &Path) {
    let path = dir.join("nolivo.db");
    let staged = stage_backup(&dir.join("new.nolivo-backup"), &dir.join("staging")).unwrap();
    let mut slot = Db::open(&path).ok();
    std::fs::write(dir.join("started"), b"").unwrap();
    restore_archive(&mut slot, &path, staged, &dir.join("safety")).unwrap();
}

/// One restore in a child process, left to finish.
fn restore_time(root: &Path) -> Duration {
    let dir = root.join("timing");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(root.join("template.db"), dir.join("nolivo.db")).unwrap();
    std::fs::copy(
        root.join("new.nolivo-backup"),
        dir.join("new.nolivo-backup"),
    )
    .unwrap();
    let mut process = Command::new(std::env::current_exe().unwrap())
        .args([
            "a_killed_restore_leaves_the_old_or_the_new_archive",
            "--exact",
        ])
        .env(CHILD, &dir)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    while !dir.join("started").exists() {
        assert!(
            process.try_wait().unwrap().is_none(),
            "child ended before starting"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    let start = Instant::now();
    assert!(process.wait().unwrap().success());
    let taken = start.elapsed();
    std::fs::remove_dir_all(&dir).unwrap();
    taken
}

#[test]
fn a_killed_restore_leaves_the_old_or_the_new_archive() {
    if let Ok(dir) = std::env::var(CHILD) {
        child(Path::new(&dir));
        return;
    }
    let root = std::env::temp_dir().join(format!("nolivo-crash-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    fill(&root.join("source.db"), "new", 600)
        .backup_to(&root.join("new.nolivo-backup"))
        .unwrap();
    fill(&root.join("template.db"), "old", 300);

    // Spread the kills over how long one restore takes on this machine.
    let step = restore_time(&root) * 3 / 2 / 40;
    let (mut old, mut new) = (0, 0);
    for round in 0..40u32 {
        let dir = root.join(format!("round-{round}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(root.join("template.db"), dir.join("nolivo.db")).unwrap();
        std::fs::copy(
            root.join("new.nolivo-backup"),
            dir.join("new.nolivo-backup"),
        )
        .unwrap();

        let mut process = Command::new(std::env::current_exe().unwrap())
            .args([
                "a_killed_restore_leaves_the_old_or_the_new_archive",
                "--exact",
            ])
            .env(CHILD, &dir)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let start = Instant::now();
        while !dir.join("started").exists() {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "child never started"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(step * round);
        let _ = process.kill();
        process.wait().unwrap();

        let db = Db::open_checked(&dir.join("nolivo.db")).expect("archive must stay readable");
        let items = db.list().unwrap();
        let is = |label: &str| items.iter().all(|i| i.title.starts_with(label));
        match items.len() {
            300 if is("old") => old += 1,
            600 if is("new") => new += 1,
            n => panic!("round {round}: mixed or partial archive with {n} entries"),
        }
        drop(db);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    println!("killed mid-restore: {old} kept the old archive, {new} had the new one");
    assert!(
        old > 0 && new > 0,
        "kill timing did not cover both sides: {old}/{new}"
    );
    std::fs::remove_dir_all(&root).unwrap();
}

/// Replacing a damaged file is not one SQLite transaction, so kill that too.
#[test]
fn a_killed_replacement_of_a_damaged_archive_loses_nothing() {
    if let Ok(dir) = std::env::var(DAMAGED_CHILD) {
        child(Path::new(&dir));
        return;
    }
    let root = std::env::temp_dir().join(format!("nolivo-crash-damaged-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    fill(&root.join("source.db"), "new", 600)
        .backup_to(&root.join("new.nolivo-backup"))
        .unwrap();
    let damaged = b"synthetic damage ".repeat(20_000);

    let (mut old, mut new) = (0, 0);
    for round in 0..60u64 {
        let dir = root.join(format!("round-{round}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("nolivo.db"), &damaged).unwrap();
        std::fs::copy(
            root.join("new.nolivo-backup"),
            dir.join("new.nolivo-backup"),
        )
        .unwrap();

        let mut process = Command::new(std::env::current_exe().unwrap())
            .args([
                "a_killed_replacement_of_a_damaged_archive_loses_nothing",
                "--exact",
            ])
            .env(DAMAGED_CHILD, &dir)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let start = Instant::now();
        while !dir.join("started").exists() {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "child never started"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(Duration::from_millis(round));
        let _ = process.kill();
        process.wait().unwrap();

        // What the next start of the app sees.
        match Db::open_checked(&dir.join("nolivo.db")) {
            Ok(db) => {
                assert_eq!(
                    db.list().unwrap().len(),
                    600,
                    "round {round}: partial or empty"
                );
                new += 1;
            }
            Err(_) => {
                assert_eq!(std::fs::read(dir.join("nolivo.db")).unwrap(), damaged);
                old += 1;
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    println!("killed mid-replacement: {old} still damaged and untouched, {new} replaced");
    std::fs::remove_dir_all(&root).unwrap();
}
