//! Speed of the encrypted archive on synthetic data:
//! `cargo run -p nolivo-core --release --example bench`
use nolivo_core::{ItemInput, Vault};
use std::time::Instant;

fn main() -> nolivo_core::Result<()> {
    let root = std::env::temp_dir().join(format!("nolivo-bench-{}", std::process::id()));
    let words = [
        "رحلة",
        "مكتبة",
        "البحر",
        "قراءة",
        "فكرة",
        "stoicism",
        "garden",
        "memory",
        "walking",
        "المدرسة",
        "صديق",
        "quiet",
        "morning",
        "قهوة",
        "dream",
        "الشتاء",
    ];
    let pick = |n: usize| words[(n.wrapping_mul(2654435761) >> 7) % words.len()];
    let password = "synthetic password";

    let mut vault = Vault::new(&root.join("archive"));
    let recovery = vault.setup_begin()?;
    let last = recovery.rsplit('-').next().expect("a group").to_string();
    let t = Instant::now();
    vault.setup_confirm(password, &last)?;
    println!("create archive: {:?}", t.elapsed());

    let db = vault.db().expect("open");
    let start = Instant::now();
    for i in 0..10_000 {
        let body = (0..80)
            .map(|j| pick(i * 97 + j))
            .collect::<Vec<_>>()
            .join(" ");
        db.create(&ItemInput {
            title: format!("{} {} {i}", pick(i), pick(i + 3)),
            body,
            tags: vec![pick(i + 11).into()],
            ..Default::default()
        })?;
    }
    println!("inserted 10000 in {:?}", start.elapsed());
    for q in ["مكتبة", "stoicism garden", "9999", "في", "zzzz"] {
        let mut times: Vec<_> = (0..20)
            .map(|_| {
                let t = Instant::now();
                db.search(q).map(|r| (t.elapsed(), r.len()))
            })
            .collect::<nolivo_core::Result<_>>()?;
        times.sort();
        println!("{q:>16}: {:>4} hits, p95 {:?}", times[0].1, times[18].0);
    }
    let t = Instant::now();
    let n = db.list()?.len();
    println!("list {n}: {:?}", t.elapsed());
    let mut times: Vec<_> = (0..20)
        .map(|_| {
            let t = Instant::now();
            db.recent(4).map(|_| t.elapsed())
        })
        .collect::<nolivo_core::Result<_>>()?;
    times.sort();
    println!("recent 4: p95 {:?}", times[18]);
    let today = db.today()?;
    let t = Instant::now();
    db.related_from_past(&today, 3)?;
    println!("related_from_past: {:?}", t.elapsed());

    let copy = root.join("copy.nolivo-backup");
    let t = Instant::now();
    vault.backup(&copy)?;
    println!(
        "backup: {:?} ({} MB)",
        t.elapsed(),
        std::fs::metadata(&copy)?.len() / 1_000_000
    );
    let t = Instant::now();
    let (token, ..) = vault.stage_restore(&copy, None)?;
    println!("validate chosen backup: {:?}", t.elapsed());
    let t = Instant::now();
    vault.restore(&token)?;
    println!("restore with safety copy: {:?}", t.elapsed());
    vault.lock();
    let t = Instant::now();
    vault.unlock(password)?;
    println!("unlock (key derivation and check): {:?}", t.elapsed());
    drop(vault);
    let _ = std::fs::remove_dir_all(root);
    Ok(())
}
