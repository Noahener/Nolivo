use crate::html::{self, Assets};
use crate::net::{is_public, normalize_url};
use crate::web::Capture;
use crate::*;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nsynthetic";
const FONT: &[u8] = b"wOF2synthetic-font";

/// A tiny web site on this computer: path -> (status, headers, body).
pub(crate) struct Site {
    pub base: String,
}

type Pages = HashMap<&'static str, (u16, &'static str, Vec<u8>)>;

pub(crate) fn serve(pages: Pages) -> Site {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            let _ = reader.read_line(&mut first);
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok() && line.len() > 2 {
                line.clear();
            }
            let path = first.split(' ').nth(1).unwrap_or("/");
            let (status, header, body) = pages.get(path).cloned().unwrap_or((
                404,
                "Content-Type: text/plain",
                b"no".to_vec(),
            ));
            let head = format!(
                "HTTP/1.1 {status} X\r\n{header}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream
                .write_all(head.as_bytes())
                .and_then(|_| stream.write_all(&body));
        }
    });
    Site { base }
}

const HTML: &str = "Content-Type: text/html; charset=utf-8";

const ARTICLE: &str = r##"<!doctype html><html lang="ar" dir="rtl"><head>
<title>صفحة تجريبية</title><meta name="author" content="كاتب تجريبي">
<meta property="og:site_name" content="Synthetic Docs">
<link rel="stylesheet" href="/css/site.css"><script src="/evil.js"></script>
<meta http-equiv="refresh" content="0;url=http://example.invalid/">
</head><body class="docs">
<nav><a href="/other">menu</a></nav>
<article><h1>دليل المكتبة</h1>
<p onclick="steal()">هذا نص عربي طويل عن أرشفة الصفحات وقراءتها دون اتصال بالإنترنت، وهو مكتوب للاختبار فقط.
This synthetic paragraph is long enough to count as the article of the page, so the reader view picks it
and not the menu, the footer or anything a script would draw later on the client side.</p>
<img src="/img/a.png" alt="picture" onerror="steal()"><img data-src="/img/a.png" src="data:image/gif;base64,R0lGODlhAQABAA==">
<a href="/guide/two">التالي</a> <a href="javascript:steal()">bad</a> <a href="#top">top</a>
<form action="http://example.invalid/"><input name="password"><button>go</button></form>
<iframe src="file:///etc/passwd"></iframe><object data="x.swf"></object>
<svg viewBox="0 0 1 1" onload="steal()"><script>steal()</script><path d="M0 0"/></svg>
<div style="background:url(/img/a.png);color:red">styled</div>
</article></body></html>"##;

const CSS: &str = r#"@import "more.css";
/* url(/never.png) */
@font-face { font-family: s; src: url('../font.woff2') format('woff2'); }
body { background: URL(/img/a.png) } .x::after { content: "</style><script>steal()</script>" }"#;

pub(crate) fn article_site() -> Site {
    let mut pages: Pages = HashMap::new();
    pages.insert("/guide/one", (200, HTML, ARTICLE.as_bytes().to_vec()));
    pages.insert("/css/site.css", (200, "Content-Type: text/css", CSS.into()));
    pages.insert(
        "/css/more.css",
        (
            200,
            "Content-Type: text/css",
            b".y { color: blue }".to_vec(),
        ),
    );
    pages.insert(
        "/font.woff2",
        (200, "Content-Type: font/woff2", FONT.to_vec()),
    );
    pages.insert("/img/a.png", (200, "Content-Type: image/png", PNG.to_vec()));
    serve(pages)
}

fn local() -> NetPolicy {
    NetPolicy { allow_local: true }
}

fn fetch(url: &str) -> Result<Capture> {
    capture(url, local(), Cancel::default(), &mut |_| {})
}

fn code<T: std::fmt::Debug>(result: Result<T>) -> &'static str {
    result.unwrap_err().code()
}

/// Nothing that could run, load or submit.
fn assert_inert(page: &str) {
    let lower = page.to_lowercase();
    for bad in [
        "<script",
        "<iframe",
        "<object",
        "<form",
        "<input",
        "<button",
        " onclick",
        " onerror",
        " onload",
        "javascript:",
        "http-equiv=\"refresh\"",
        "file:///",
        "src=\"http",
        "url(http",
        "url(\"http",
        "@import",
    ] {
        assert!(!lower.contains(bad), "{bad} survived in {page}");
    }
}

#[test]
fn a_static_page_is_captured_with_its_resources_and_read_offline() {
    let site = article_site();
    let mut seen = 0;
    let captured = capture(
        &format!("{}/guide/one", site.base),
        local(),
        Cancel::default(),
        &mut |p| seen = seen.max(p.resources),
    )
    .unwrap();
    assert!(seen >= 3, "progress was reported");
    assert_eq!(captured.status, "complete");
    assert_eq!(captured.title, "صفحة تجريبية");
    assert_eq!(captured.author, "كاتب تجريبي");
    assert_eq!(captured.publisher, "Synthetic Docs");

    let mut db = Db::open_in_memory().unwrap();
    let item = db.save_capture(&captured, None, &["web".into()]).unwrap();
    assert_eq!(item.item_type, "web");
    assert!(item.body.contains("أرشفة الصفحات"));
    assert_eq!(
        db.search("ارشفه").unwrap().len(),
        1,
        "Arabic search finds it"
    );

    let version = &db.captures(&item.id).unwrap()[0];
    assert!(version.missing == 0 && version.size > 0);
    let page = db.capture_view(&version.id, false).unwrap();
    assert!(page.missing.is_empty());
    assert_inert(&page.html);
    assert!(page.html.contains("data:image/png;base64,"));
    assert!(
        page.html.contains("data:font/woff2;base64,"),
        "{}",
        page.html
    );
    assert!(page.html.contains("color: blue"), "imported stylesheet");
    assert!(page.html.contains("default-src 'none'"));
    assert!(page.html.contains("dir=\"rtl\""));
    assert!(
        page.html
            .contains(&format!("data-link=\"{}/guide/two\"", site.base))
    );
    assert!(page.html.contains("href=\"about:srcdoc#top\""));
    assert!(!page.html.contains(html::MARK));

    let reading = db.capture_view(&version.id, true).unwrap().html;
    assert_inert(&reading);
    assert!(reading.contains("دليل المكتبة") && !reading.contains(">menu<"));
    assert!(reading.contains("color-scheme: light dark"));
    assert!(reading.contains("data:image/png;base64,"));
}

#[test]
fn missing_and_script_drawn_pages_are_reported_as_partial() {
    let mut pages: Pages = HashMap::new();
    let broken = r#"<title>t</title><link rel=stylesheet href=/no.css><body><img src=/no.png>
        <img src=/not-a-picture><p>short</p><script>render()</script>"#;
    pages.insert("/p", (200, HTML, broken.into()));
    pages.insert(
        "/not-a-picture",
        (200, "Content-Type: image/png", b"<html>".to_vec()),
    );
    let site = serve(pages);
    let captured = fetch(&format!("{}/p", site.base)).unwrap();
    assert_eq!(captured.status, "partial");
    assert_eq!(captured.note, "needs_scripts");

    let mut db = Db::open_in_memory().unwrap();
    let item = db.save_capture(&captured, None, &[]).unwrap();
    let view = db
        .capture_view(&db.captures(&item.id).unwrap()[0].id, false)
        .unwrap();
    let reasons: Vec<&str> = view.missing.iter().map(|m| m.reason.as_str()).collect();
    assert_eq!(
        reasons,
        ["fetch_not_found", "fetch_not_found", "unsupported"]
    );
    assert!(view.html.contains("data-missing"));
    assert_inert(&view.html);
}

#[test]
fn unavailable_and_unsuitable_addresses_fail_without_saving() {
    let mut pages: Pages = HashMap::new();
    pages.insert(
        "/pdf",
        (200, "Content-Type: application/pdf", b"%PDF".to_vec()),
    );
    pages.insert("/private", (403, HTML, b"".to_vec()));
    pages.insert("/loop", (302, "Location: /loop", b"".to_vec()));
    pages.insert("/big", (200, HTML, vec![b'a'; 6 * 1024 * 1024]));
    pages.insert("/out", (302, "Location: file:///etc/passwd", b"".to_vec()));
    let site = serve(pages);
    let at = |path: &str| fetch(&format!("{}{path}", site.base));
    assert_eq!(code(at("/nothing")), "fetch_not_found");
    assert_eq!(code(at("/private")), "fetch_denied");
    assert_eq!(code(at("/pdf")), "not_a_page");
    assert_eq!(code(at("/loop")), "too_many_redirects");
    assert_eq!(code(at("/big")), "fetch_too_large");
    assert_eq!(code(at("/out")), "bad_url");
    assert_eq!(code(fetch("http://127.0.0.1:1/")), "fetch_failed");
    for bad in [
        "",
        "file:///etc/passwd",
        "ftp://x/y",
        "http://user:pw@example.com/",
        "a b",
    ] {
        assert_eq!(code(fetch(bad)), "bad_url", "{bad}");
    }
}

#[test]
fn the_app_cannot_be_used_to_reach_this_computer_or_its_network() {
    let site = article_site();
    let refused = capture(
        &format!("{}/guide/one", site.base),
        NetPolicy::default(),
        Cancel::default(),
        &mut |_| {},
    );
    assert_eq!(code(refused), "local_address");
    for ip in [
        "127.0.0.1",
        "10.1.1.1",
        "192.168.0.1",
        "172.16.0.1",
        "169.254.169.254",
        "100.64.0.1",
        "0.0.0.0",
        "::1",
        "fe80::1",
        "fd00::1",
        "::ffff:127.0.0.1",
        "64:ff9b::7f00:1",
        "2002:7f00:1::",
    ] {
        assert!(!is_public(ip.parse().unwrap()), "{ip}");
    }
    for ip in ["93.184.216.34", "1.1.1.1", "2606:4700::1111"] {
        assert!(is_public(ip.parse().unwrap()), "{ip}");
    }
    assert_eq!(
        normalize_url("Example.com/a#b").unwrap().as_str(),
        "https://example.com/a"
    );
}

#[test]
fn a_cancelled_capture_leaves_nothing() {
    let site = article_site();
    let cancel: Cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    let result = capture(
        &format!("{}/guide/one", site.base),
        local(),
        cancel,
        &mut move |p| {
            if p.resources >= 1 {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        },
    );
    assert_eq!(code(result), "cancelled");
}

#[test]
fn recapturing_keeps_versions_and_a_partial_one_does_not_take_over() {
    let site = article_site();
    let address = format!("{}/guide/one", site.base);
    let good = fetch(&address).unwrap();
    let mut db = Db::open_in_memory().unwrap();
    let item = db.save_capture(&good, None, &[]).unwrap();
    let mut worse = good.clone();
    worse.status = "partial";
    worse.text = "only a little".into();
    let same = db.save_capture(&worse, None, &[]).unwrap();
    assert_eq!(same.id, item.id, "the same address is one entry");
    assert_eq!(same.body, item.body);
    let versions = db.captures(&item.id).unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[0].status, "complete", "shown first");

    // The page's text is not editable; its title and tags are.
    let edit = ItemInput {
        title: "mine".into(),
        body: "replaced".into(),
        tags: vec!["t".into()],
        ..Default::default()
    };
    let edited = db.update(&item.id, &edit).unwrap();
    assert!(edited.title == "mine" && edited.body == item.body);

    db.remove_capture(&versions[1].id).unwrap();
    assert_eq!(code(db.remove_capture(&versions[0].id)), "last_capture");
    db.delete(&item.id).unwrap();
    db.purge(&item.id).unwrap();
    for table in ["web_captures", "web_resources"] {
        let left: i64 = db
            .conn
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0, "{table}");
    }
}

#[test]
fn a_tampered_stored_page_is_cleaned_before_it_is_shown() {
    let site = article_site();
    let captured = fetch(&format!("{}/guide/one", site.base)).unwrap();
    let mut db = Db::open_in_memory().unwrap();
    let item = db.save_capture(&captured, None, &[]).unwrap();
    let id = db.captures(&item.id).unwrap()[0].id.clone();
    db.conn
        .execute(
            "UPDATE web_captures SET page_html = ?1 WHERE id = ?2",
            [
                "<html><head><style>b{background:url(http://x/y)}</style></head><body>
                 <script>alert(1)</script><img src=http://x/a.png onerror=1>
                 <a href=javascript:1>x</a><iframe></iframe><p>kept \u{E000}99\u{E000}</p>",
                &id,
            ],
        )
        .unwrap();
    let shown = db.capture_view(&id, false).unwrap().html;
    assert_inert(&shown);
    assert!(shown.contains("kept") && shown.contains("default-src 'none'"));
}

#[test]
fn deeply_nested_and_hostile_markup_does_not_crash_the_cleaner() {
    struct None_;
    impl Assets for None_ {
        fn keep(&mut self, _: &str, _: &url::Url) -> Option<usize> {
            None
        }
        fn style(&mut self, _: &str, _: &url::Url) -> Option<(String, url::Url)> {
            None
        }
    }
    let base = url::Url::parse("https://example.com/").unwrap();
    let deep = "<div>".repeat(5000);
    assert!(html::clean_again(&deep, &base).contains("</div>"));
    for css in [
        "url(",
        "url(\"",
        "@import",
        "/*",
        "'",
        "\"\\",
        "a</style>b",
        "url(عربي)",
    ] {
        let out = html::css(css, &base, &mut None_, 0);
        assert!(!out.contains("</style"), "{css} -> {out}");
    }
}

#[test]
fn a_pages_own_elements_keep_their_names_but_nothing_that_runs() {
    let base = url::Url::parse("https://example.com/").unwrap();
    let page = html::clean_again(
        "<body><doc-toolbar class=\"top\" onclick=\"x()\">menu</doc-toolbar></body>",
        &base,
    );
    assert!(
        page.contains("<doc-toolbar class=\"top\">menu</doc-toolbar>"),
        "{page}"
    );
    assert_inert(&page);
}

#[test]
fn saved_pages_join_links_files_and_trash_like_any_entry() {
    let site = article_site();
    let mut db = Db::open_in_memory().unwrap();
    let page = db
        .save_capture(
            &fetch(&format!("{}/guide/one", site.base)).unwrap(),
            None,
            &[],
        )
        .unwrap();
    let note = db
        .create(&ItemInput {
            item_type: Some("note".into()),
            title: "about that page".into(),
            ..Default::default()
        })
        .unwrap();
    db.link(&note.id, &page.id, RelationKind::Mentions).unwrap();
    assert_eq!(db.relations(&page.id).unwrap().len(), 1);
    db.delete(&page.id).unwrap();
    assert!(db.search("ارشفه").unwrap().is_empty());
    db.restore(&page.id).unwrap();
    assert_eq!(db.search("ارشفه").unwrap().len(), 1);
    assert_eq!(db.relations(&page.id).unwrap().len(), 1);
}

#[test]
fn saved_pages_survive_backup_restore_export_and_import() {
    let site = article_site();
    let captured = fetch(&format!("{}/guide/one", site.base)).unwrap();
    let dir = std::env::temp_dir().join(format!("nolivo-web-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let cost = Cost {
        memory_kib: 8 * 1024,
        passes: 1,
        lanes: 1,
    };
    let open = |name: &str| {
        let mut v = Vault::with_cost(&dir.join(name), cost);
        let recovery = v.setup_begin().unwrap();
        v.setup_confirm("synthetic password", recovery.rsplit('-').next().unwrap())
            .unwrap();
        v
    };
    let mut first = open("a");
    let item = first
        .db()
        .unwrap()
        .save_capture(&captured, None, &[])
        .unwrap();
    let id = first.db().unwrap().captures(&item.id).unwrap()[0]
        .id
        .clone();
    let original = first.db().unwrap().capture_view(&id, false).unwrap().html;

    let package = dir.join("export.zip");
    first.export_package(&package).unwrap();
    let backup = dir.join("full.nolivo-backup");
    first.db().unwrap().backup_to(&backup).unwrap();
    let raw = std::fs::read(&backup).unwrap();
    assert!(!raw.windows(14).any(|w| w == b"synthetic para"));

    for (name, source) in [("b", &package), ("c", &backup)] {
        let mut clean = open(name);
        let secret = (name == "c").then_some("synthetic password");
        let (token, summary) = clean.stage_import(source, secret).unwrap();
        assert_eq!(summary.new, 1);
        clean.import(&token, false).unwrap();
        let db = clean.db().unwrap();
        assert_eq!(db.capture_view(&id, false).unwrap().html, original);
        assert!(db.capture_view(&id, true).unwrap().html.contains("دليل"));
        let (token, again) = clean.stage_import(source, secret).unwrap();
        clean.import(&token, false).unwrap();
        assert_eq!(again.identical, 1);
        assert_eq!(clean.db().unwrap().captures(&item.id).unwrap().len(), 1);
    }

    first.db().unwrap().delete(&item.id).unwrap();
    first.db().unwrap().purge(&item.id).unwrap();
    let staged = first.stage_restore(&backup, None).unwrap();
    first.restore(&staged.0).unwrap();
    assert_eq!(
        first.db().unwrap().capture_view(&id, false).unwrap().html,
        original
    );
    let _ = std::fs::remove_dir_all(dir);
}
