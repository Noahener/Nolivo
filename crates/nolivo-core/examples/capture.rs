//! Captures pages and prints what was kept, without storing anything.
//! `cargo run -p nolivo-core --example capture -- [--local] <address>...`

use nolivo_core::{Cancel, Db, NetPolicy, capture};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let allow_local = args.first().is_some_and(|a| a == "--local");
    if allow_local {
        args.remove(0);
    }
    let mut db = Db::open_in_memory().expect("database");
    for address in args {
        let started = std::time::Instant::now();
        match capture(
            &address,
            NetPolicy { allow_local },
            Cancel::default(),
            &mut |_| {},
        ) {
            Ok(page) => {
                let item = db.save_capture(&page, None, &[]).expect("save");
                let saved = &db.captures(&item.id).expect("versions")[0];
                let view = db.capture_view(&saved.id, false).expect("view");
                println!(
                    "{address}: {} in {:?}, {} KB stored, view {} KB, {} missing, {} words",
                    saved.status,
                    started.elapsed(),
                    saved.size / 1024,
                    view.html.len() / 1024,
                    saved.missing,
                    item.body.split_whitespace().count(),
                );
                if let Ok(folder) = std::env::var("CAPTURE_OUT") {
                    std::fs::write(format!("{folder}/{}.html", saved.id), view.html)
                        .expect("write");
                }
            }
            Err(e) => println!("{address}: {}", e.code()),
        }
    }
}
