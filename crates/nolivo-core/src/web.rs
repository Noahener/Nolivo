//! Saved web pages. `capture` downloads and cleans a page without touching the
//! archive, so an interrupted capture leaves nothing behind; `save_capture`
//! then stores it in one transaction.

use crate::attachments::digest;
use crate::db::{now_ms, set_tags};
use crate::html::{self, Assets};
use crate::net::{Cancel, Client, NetPolicy, check_cancel, normalize_url};
use crate::{Db, Error, Item, Result, item::MAX_BODY_BYTES, item::MAX_TITLE_CHARS, search};
use base64::Engine;
use rusqlite::{Connection, OptionalExtension, params};
use scraper::{Html, Node, Selector};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

const MAX_PAGE_BYTES: usize = 5 * 1024 * 1024;
const MAX_RESOURCE_BYTES: usize = 5 * 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 40 * 1024 * 1024;
const MAX_RESOURCES: usize = 200;
const TIME_BUDGET: Duration = Duration::from_secs(120);

#[derive(Debug, Clone)]
pub(crate) struct Resource {
    pub url: String,
    pub media_type: String,
    pub data: Option<Vec<u8>>,
    /// Why it is missing; empty when it was stored.
    pub error: String,
}

/// A downloaded page, ready to be stored.
#[derive(Debug, Clone)]
pub struct Capture {
    pub url: String,
    pub final_url: String,
    pub title: String,
    pub author: String,
    pub publisher: String,
    /// "complete" or "partial".
    pub status: &'static str,
    /// "needs_scripts" when the page is mostly drawn by scripts.
    pub note: &'static str,
    pub(crate) page_html: String,
    pub(crate) reader_html: String,
    pub(crate) text: String,
    pub(crate) resources: Vec<Resource>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct CaptureProgress {
    pub resources: usize,
    pub bytes: usize,
}

struct Downloader<'a> {
    client: Client,
    resources: Vec<Resource>,
    known: HashMap<String, Option<usize>>,
    total: usize,
    requests: usize,
    cancelled: bool,
    progress: &'a mut dyn FnMut(CaptureProgress),
}

impl Downloader<'_> {
    fn record(&mut self, url: &str, media_type: &str, data: Option<Vec<u8>>, error: &str) -> usize {
        self.resources.push(Resource {
            url: url.to_string(),
            media_type: media_type.to_string(),
            data,
            error: error.to_string(),
        });
        self.resources.len() - 1
    }

    /// The bytes at `address`, or why not.
    fn download(
        &mut self,
        address: &str,
    ) -> std::result::Result<(Vec<u8>, String, url::Url), String> {
        if self.requests >= MAX_RESOURCES || self.total >= MAX_TOTAL_BYTES {
            return Err("limit".into());
        }
        self.requests += 1;
        let limit = MAX_RESOURCE_BYTES.min(MAX_TOTAL_BYTES - self.total);
        let url = normalize_url(address).map_err(|e| e.code().to_string())?;
        let found = self.client.get(&url, limit, &mut |_| {}).map_err(|e| {
            if e.code() == "cancelled" {
                self.cancelled = true;
            }
            e.code().to_string()
        })?;
        self.total += found.bytes.len();
        (self.progress)(CaptureProgress {
            resources: self.requests,
            bytes: self.total,
        });
        Ok((found.bytes, found.media_type, found.url))
    }
}

/// Pictures and fonts, recognised by their content. SVG has no signature.
fn media_type(data: &[u8], declared: &str) -> Option<&'static str> {
    let starts = |p: &[u8]| data.starts_with(p);
    Some(if starts(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if starts(b"\xff\xd8\xff") {
        "image/jpeg"
    } else if starts(b"GIF87a") || starts(b"GIF89a") {
        "image/gif"
    } else if data.len() > 12 && starts(b"RIFF") && &data[8..12] == b"WEBP" {
        "image/webp"
    } else if data.len() > 12 && &data[4..12] == b"ftypavif" {
        "image/avif"
    } else if starts(b"\x00\x00\x01\x00") {
        "image/x-icon"
    } else if starts(b"wOF2") {
        "font/woff2"
    } else if starts(b"wOFF") {
        "font/woff"
    } else if starts(b"OTTO") {
        "font/otf"
    } else if starts(b"\x00\x01\x00\x00") {
        "font/ttf"
    } else if declared == "image/svg+xml" {
        "image/svg+xml"
    } else {
        return None;
    })
}

impl Assets for Downloader<'_> {
    fn keep(&mut self, address: &str, _base: &url::Url) -> Option<usize> {
        if let Some(known) = self.known.get(address) {
            return *known;
        }
        let kept = match self.download(address) {
            Ok((bytes, declared, _)) => match media_type(&bytes, &declared) {
                Some(kind) => Some(self.record(address, kind, Some(bytes), "")),
                None => {
                    self.record(address, &declared, None, "unsupported");
                    None
                }
            },
            Err(why) => {
                self.record(address, "", None, &why);
                None
            }
        };
        self.known.insert(address.to_string(), kept);
        kept
    }

    fn style(&mut self, address: &str, _base: &url::Url) -> Option<(String, url::Url)> {
        let failed = match self.download(address) {
            Ok((bytes, declared, url))
                if matches!(declared.as_str(), "text/css" | "text/plain") =>
            {
                return Some((String::from_utf8_lossy(&bytes).into_owned(), url));
            }
            Ok((_, declared, _)) => (declared, "unsupported".to_string()),
            Err(why) => (String::new(), why),
        };
        self.record(address, &failed.0, None, &failed.1);
        None
    }
}

/// Uses the declared character set, so older Arabic pages read correctly.
fn decode(bytes: &[u8], declared: Option<&str>) -> String {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_ascii_lowercase();
    let in_page = head.split("charset=").nth(1).map(|rest| {
        rest.trim_start_matches(['"', '\''])
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .next()
            .unwrap_or("")
    });
    let encoding = declared
        .or(in_page)
        .and_then(|label| encoding_rs::Encoding::for_label(label.as_bytes()))
        .unwrap_or(encoding_rs::UTF_8);
    encoding.decode(bytes).0.into_owned()
}

fn meta(document: &Html, selector: &str) -> String {
    let selector = Selector::parse(selector).expect("fixed selector");
    document
        .select(&selector)
        .find_map(|e| e.value().attr("content"))
        .map(clip)
        .unwrap_or_default()
}

fn clip(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_TITLE_CHARS)
        .collect()
}

/// The element that holds the article, if the page says which.
fn main_content(document: &Html) -> Option<ego_tree::NodeRef<'_, Node>> {
    let selector = Selector::parse("article, main, [role=main]").expect("fixed selector");
    document
        .select(&selector)
        .map(|e| *e)
        .map(|node| (html::text_of(node, MAX_BODY_BYTES).len(), node))
        .filter(|(length, _)| *length >= 200)
        .max_by_key(|(length, _)| *length)
        .map(|(_, node)| node)
        .or_else(|| html::find(document, "body"))
}

/// Downloads a page and what it needs to be read offline. Scripts are neither
/// run nor kept, and nothing behind a login or paywall is attempted.
pub fn capture(
    address: &str,
    policy: NetPolicy,
    cancel: Cancel,
    progress: &mut dyn FnMut(CaptureProgress),
) -> Result<Capture> {
    let requested = normalize_url(address)?;
    let client = Client::new(policy, cancel.clone(), TIME_BUDGET);
    let page = client.get(&requested, MAX_PAGE_BYTES, &mut |bytes| {
        progress(CaptureProgress {
            resources: 0,
            bytes,
        })
    })?;
    if !matches!(
        page.media_type.as_str(),
        "text/html" | "application/xhtml+xml"
    ) {
        return Err(Error::Backup("not_a_page"));
    }
    let source = decode(&page.bytes, page.charset.as_deref()).replace(html::MARK, "");
    let document = Html::parse_document(&source);
    let final_url = page.url.clone();
    // The page may move the starting point of its relative addresses.
    let base = Selector::parse("base[href]")
        .ok()
        .and_then(|s| document.select(&s).next())
        .and_then(|e| e.value().attr("href"))
        .and_then(|href| final_url.join(href).ok())
        .unwrap_or_else(|| final_url.clone());

    let mut downloader = Downloader {
        total: page.bytes.len(),
        client,
        resources: Vec::new(),
        known: HashMap::new(),
        requests: 0,
        cancelled: false,
        progress,
    };

    // Stylesheets first, in the page's order.
    let mut style = String::new();
    let sheets = Selector::parse("link[rel~=stylesheet], style").expect("fixed selector");
    for element in document.select(&sheets) {
        check_cancel(&cancel)?;
        let media = element.value().attr("media").unwrap_or("").trim();
        let text = if element.value().name() == "style" {
            html::css(
                &element.text().collect::<String>(),
                &base,
                &mut downloader,
                0,
            )
        } else {
            let Some(url) = element.value().attr("href").and_then(|h| base.join(h).ok()) else {
                continue;
            };
            match downloader.style(url.as_str(), &base) {
                Some((sheet, from)) => html::css(&sheet, &from, &mut downloader, 0),
                None => continue,
            }
        };
        if media.is_empty() || media == "all" || media.contains(['{', '}', '<', ';']) {
            style.push_str(&text);
        } else {
            style.push_str(&format!("@media {media} {{\n{text}\n}}"));
        }
        style.push('\n');
    }
    style.push_str(html::PAGE_STYLE);

    let attributes = |name: &str| {
        html::find(&document, name)
            .and_then(|n| n.value().as_element().map(html::root_attributes))
            .unwrap_or_default()
    };
    let mut body = String::new();
    if let Some(node) = html::find(&document, "body") {
        html::serialize(node, false, &base, &mut downloader, &mut body);
    }
    let page_html = html::document(&attributes("html"), &attributes("body"), &style, &body);

    let content = main_content(&document);
    let mut reading = String::new();
    let mut text = String::new();
    if let Some(node) = content {
        html::serialize(node, true, &base, &mut downloader, &mut reading);
        text = html::text_of(node, MAX_BODY_BYTES);
    }
    check_cancel(&cancel)?;
    if downloader.cancelled {
        return Err(Error::Backup("cancelled"));
    }

    let title = Some(meta(&document, "meta[property='og:title']"))
        .filter(|t| !t.is_empty())
        .or_else(|| {
            let selector = Selector::parse("title").expect("fixed selector");
            document
                .select(&selector)
                .next()
                .map(|e| clip(&e.text().collect::<String>()))
        })
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| final_url.host_str().unwrap_or_default().to_string());
    let direction = html::find(&document, "html")
        .and_then(|n| n.value().as_element().and_then(|e| e.attr("dir")))
        .filter(|d| matches!(*d, "rtl" | "ltr"))
        .unwrap_or("auto");
    let mut heading = String::new();
    html::escape(&title, &mut heading);
    let reader_html = html::document(
        &format!(" dir=\"{direction}\""),
        "",
        html::READING_STYLE,
        &format!("<h1 dir=\"auto\">{heading}</h1>{reading}"),
    );

    let scripted = Selector::parse("script").expect("fixed selector");
    let note = if text.chars().count() < 200 && document.select(&scripted).next().is_some() {
        "needs_scripts"
    } else {
        ""
    };
    let missing = downloader.resources.iter().any(|r| r.data.is_none());
    let status = if missing || !note.is_empty() {
        "partial"
    } else {
        "complete"
    };

    Ok(Capture {
        url: requested.to_string(),
        final_url: final_url.to_string(),
        title,
        author: Some(meta(&document, "meta[name=author]"))
            .filter(|a| !a.is_empty())
            .unwrap_or_else(|| meta(&document, "meta[property='article:author']")),
        publisher: meta(&document, "meta[property='og:site_name']"),
        status,
        note,
        page_html,
        reader_html,
        text,
        resources: downloader.resources,
    })
}

/// One saved version of a page.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CaptureInfo {
    pub id: String,
    pub item_id: String,
    pub url: String,
    pub final_url: String,
    pub captured_at: i64,
    pub status: String,
    pub note: String,
    pub title: String,
    pub author: String,
    pub publisher: String,
    /// Stored bytes, and how many resources are missing.
    #[serde(default)]
    pub size: i64,
    #[serde(default)]
    pub missing: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MissingResource {
    pub url: String,
    pub reason: String,
}

/// A saved page as a self-contained document.
#[derive(Debug, Clone, Serialize)]
pub struct CaptureView {
    pub html: String,
    pub missing: Vec<MissingResource>,
}

const INFO: &str = "SELECT c.id, c.item_id, c.url, c.final_url, c.captured_at, c.status, c.note,
    c.page_title, c.author, c.publisher,
    length(CAST(c.page_html AS BLOB)) + length(CAST(c.reader_html AS BLOB))
      + COALESCE((SELECT sum(r.size) FROM web_resources r WHERE r.capture_id = c.id), 0),
    (SELECT count(*) FROM web_resources r WHERE r.capture_id = c.id AND r.data IS NULL)
    FROM web_captures c";

fn info(r: &rusqlite::Row<'_>) -> rusqlite::Result<CaptureInfo> {
    Ok(CaptureInfo {
        id: r.get(0)?,
        item_id: r.get(1)?,
        url: r.get(2)?,
        final_url: r.get(3)?,
        captured_at: r.get(4)?,
        status: r.get(5)?,
        note: r.get(6)?,
        title: r.get(7)?,
        author: r.get(8)?,
        publisher: r.get(9)?,
        size: r.get(10)?,
        missing: r.get(11)?,
    })
}

/// Whether any stored resource no longer matches its record.
pub(crate) fn damaged(conn: &Connection) -> Result<bool> {
    let mut stmt = conn.prepare("SELECT size, sha256, data FROM web_resources")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let (size, hash): (i64, String) = (row.get(0)?, row.get(1)?);
        let data: Option<Vec<u8>> = row.get(2)?;
        let good = match data {
            Some(data) => data.len() as i64 == size && digest(&data) == hash,
            None => size == 0,
        };
        if !good {
            return Ok(true);
        }
    }
    Ok(false)
}

impl Db {
    /// Stores a capture: a new version of `item_id`, or of the saved page with
    /// the same address, or a new entry. Earlier versions are never replaced.
    pub fn save_capture(
        &mut self,
        capture: &Capture,
        item_id: Option<&str>,
        tags: &[String],
    ) -> Result<Item> {
        let existing: Option<String> = match item_id {
            Some(id) => Some(self.get(id)?.id),
            None => self
                .conn
                .query_row(
                    "SELECT i.id FROM web_captures c JOIN items i ON i.id = c.item_id
                     WHERE c.url = ?1 AND i.deleted_at IS NULL LIMIT 1",
                    [&capture.url],
                    |r| r.get(0),
                )
                .optional()?,
        };
        let now = now_ms();
        let tx = self.conn.transaction()?;
        let id = match existing {
            Some(id) => {
                // A partial version does not take over from a complete one.
                let complete_before: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM web_captures
                     WHERE item_id = ?1 AND status = 'complete')",
                    [&id],
                    |r| r.get(0),
                )?;
                if capture.status == "complete" || !complete_before {
                    tx.execute(
                        "UPDATE items SET body = ?2, modified_at = ?3 WHERE id = ?1",
                        params![id, capture.text, now],
                    )?;
                }
                id
            }
            None => {
                let id = uuid::Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO items (id, item_type, title, body, created_at, modified_at)
                     VALUES (?1, 'web', ?2, ?3, ?4, ?4)",
                    params![id, capture.title, capture.text, now],
                )?;
                set_tags(&tx, &id, tags)?;
                id
            }
        };
        search::index_item(&tx, &id)?;

        let capture_id = uuid::Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO web_captures (id, item_id, url, final_url, captured_at, status, note,
                 page_title, author, publisher, page_html, reader_html)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                capture_id,
                id,
                capture.url,
                capture.final_url,
                now,
                capture.status,
                capture.note,
                capture.title,
                capture.author,
                capture.publisher,
                capture.page_html,
                capture.reader_html
            ],
        )?;
        for (seq, r) in capture.resources.iter().enumerate() {
            tx.execute(
                "INSERT INTO web_resources (capture_id, seq, url, media_type, size, sha256, error, data)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    capture_id,
                    seq as i64,
                    r.url,
                    r.media_type,
                    r.data.as_ref().map_or(0, Vec::len) as i64,
                    r.data.as_deref().map(digest).unwrap_or_default(),
                    r.error,
                    r.data
                ],
            )?;
        }
        tx.commit()?;
        self.get(&id)
    }

    /// The versions of a saved page: complete ones first, newest first.
    pub fn captures(&self, item_id: &str) -> Result<Vec<CaptureInfo>> {
        let mut stmt = self.conn.prepare(&format!(
            "{INFO} WHERE c.item_id = ?1
             ORDER BY c.status = 'complete' DESC, c.captured_at DESC, c.rowid DESC"
        ))?;
        let rows = stmt
            .query_map([item_id], info)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// One version, ready to show: cleaned again, with its resources inside.
    pub fn capture_view(&self, capture_id: &str, reading: bool) -> Result<CaptureView> {
        let column = if reading { "reader_html" } else { "page_html" };
        let (stored, address): (String, String) = self
            .conn
            .query_row(
                &format!("SELECT {column}, final_url FROM web_captures WHERE id = ?1"),
                [capture_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(capture_id.into()))?;
        let base = url::Url::parse(&address).map_err(|_| Error::Backup("damaged_capture"))?;
        let mut page = if reading {
            // The reading style is ours; apply it anew.
            let cleaned = html::clean_again(&stored, &base);
            cleaned.replacen(
                "<style></style>",
                &format!("<style>{}</style>", html::READING_STYLE),
                1,
            )
        } else {
            html::clean_again(&stored, &base)
        };

        let mut stmt = self.conn.prepare(
            "SELECT seq, url, media_type, sha256, error, data FROM web_resources
             WHERE capture_id = ?1 ORDER BY seq",
        )?;
        let mut rows = stmt.query([capture_id])?;
        let mut missing = Vec::new();
        while let Some(row) = rows.next()? {
            let seq: i64 = row.get(0)?;
            let (url, media_type, hash): (String, String, String) =
                (row.get(1)?, row.get(2)?, row.get(3)?);
            let data: Option<Vec<u8>> = row.get(5)?;
            let mark = html::placeholder(seq as usize);
            match data.filter(|d| digest(d) == hash) {
                Some(data) if page.contains(&mark) => {
                    let safe: String = media_type
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric() || "/+-.".contains(*c))
                        .collect();
                    let value = base64::engine::general_purpose::STANDARD.encode(data);
                    page = page.replace(&mark, &format!("data:{safe};base64,{value}"));
                }
                Some(_) => {}
                None => {
                    let reason: String = row.get(4)?;
                    missing.push(MissingResource {
                        url,
                        reason: if reason.is_empty() {
                            "damaged".into()
                        } else {
                            reason
                        },
                    });
                }
            }
        }
        // References to resources that are not stored lead nowhere.
        while let Some(start) = page.find(html::MARK) {
            let after = start + html::MARK.len_utf8();
            let end = page[after..]
                .find(html::MARK)
                .map_or(after, |i| after + i + html::MARK.len_utf8());
            page.replace_range(start..end, "about:invalid");
        }
        Ok(CaptureView {
            html: page,
            missing,
        })
    }

    /// Removes one version. The last one goes only with its entry.
    pub fn remove_capture(&self, capture_id: &str) -> Result<()> {
        let changed = self.conn.execute(
            "DELETE FROM web_captures WHERE id = ?1 AND EXISTS (
                 SELECT 1 FROM web_captures o
                 WHERE o.item_id = web_captures.item_id AND o.id <> ?1)",
            [capture_id],
        )?;
        match changed {
            0 => Err(Error::Invalid("last_capture")),
            _ => Ok(()),
        }
    }
}
