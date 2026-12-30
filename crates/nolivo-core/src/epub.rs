//! A small EPUB reader. A book is untrusted: chapters go through the same
//! cleaner as saved web pages, keep none of the book's stylesheets or scripts,
//! and are shown in the same sandboxed frame.

use crate::html::{self, Assets, MARK};
use crate::{Db, Error, Result};
use base64::Engine;
use ego_tree::iter::Edge;
use rusqlite::{MAIN_DB, OptionalExtension};
use scraper::{Html, Node};
use serde::Serialize;
use std::collections::HashMap;
use std::io::{Read, Seek};

const MAX_XML_BYTES: u64 = 4 * 1024 * 1024;
const MAX_CHAPTER_BYTES: u64 = 5 * 1024 * 1024;
const MAX_IMAGE_BYTES: u64 = 10 * 1024 * 1024;
const MAX_CHAPTER_IMAGES_BYTES: usize = 30 * 1024 * 1024;
const MAX_CHAPTERS: usize = 2000;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Book {
    pub title: String,
    pub author: String,
    /// One name per chapter, in reading order. Empty where the book has none.
    pub chapters: Vec<String>,
}

struct Package {
    title: String,
    author: String,
    rtl: bool,
    /// Paths inside the archive, in reading order.
    spine: Vec<String>,
    names: HashMap<String, String>,
}

fn invalid() -> Error {
    Error::Invalid("book_unreadable")
}

fn base() -> url::Url {
    url::Url::parse("epub:///").expect("fixed address")
}

pub(crate) fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| text.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The archive path a reference in `from` points at.
fn resolve(from: &url::Url, reference: &str) -> Option<String> {
    let url = from.join(reference.trim()).ok()?;
    (url.scheme() == "epub").then(|| percent_decode(url.path().trim_start_matches('/')))
}

fn address(path: &str) -> url::Url {
    let mut url = base();
    url.set_path(path);
    url
}

/// Reads one member, never more than `limit` bytes. Nothing is ever extracted.
fn member<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, name: &str, limit: u64) -> Result<Vec<u8>> {
    let file = zip.by_name(name).map_err(|_| invalid())?;
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid())?;
    if bytes.len() as u64 > limit {
        return Err(invalid());
    }
    Ok(bytes)
}

fn text(bytes: Vec<u8>) -> String {
    match bytes.as_slice() {
        [0xFF, 0xFE, ..] => encoding_rs::UTF_16LE.decode(&bytes).0.into_owned(),
        [0xFE, 0xFF, ..] => encoding_rs::UTF_16BE.decode(&bytes).0.into_owned(),
        _ => String::from_utf8_lossy(&bytes).into_owned(),
    }
}

fn xml(source: &str) -> Result<roxmltree::Document<'_>> {
    let options = roxmltree::ParsingOptions {
        // XHTML files often carry a DOCTYPE; external entities are never read.
        allow_dtd: true,
        nodes_limit: 200_000,
    };
    roxmltree::Document::parse_with_options(source.trim_start_matches('\u{feff}'), options)
        .map_err(|_| invalid())
}

fn label(node: roxmltree::Node) -> String {
    let joined: String = node
        .descendants()
        .filter(|n| n.is_text())
        .filter_map(|n| n.text())
        .collect();
    joined
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(200)
        .collect()
}

fn open_package<R: Read + Seek>(zip: &mut zip::ZipArchive<R>) -> Result<Package> {
    let container = text(member(zip, "META-INF/container.xml", MAX_XML_BYTES)?);
    let opf_path = xml(&container)?
        .descendants()
        .find(|n| n.tag_name().name() == "rootfile")
        .and_then(|n| n.attribute("full-path"))
        .ok_or_else(invalid)?
        .to_string();
    let opf = text(member(zip, &opf_path, MAX_XML_BYTES)?);
    let document = xml(&opf)?;
    let first = |name: &str| {
        document
            .descendants()
            .find(|n| n.tag_name().name() == name)
            .map(label)
            .unwrap_or_default()
    };
    let here = address(&opf_path);
    let mut manifest = HashMap::new();
    let (mut nav, mut ncx) = (None, None);
    for item in document
        .descendants()
        .filter(|n| n.tag_name().name() == "item")
    {
        let (Some(id), Some(href)) = (item.attribute("id"), item.attribute("href")) else {
            continue;
        };
        let Some(path) = resolve(&here, href) else {
            continue;
        };
        if item
            .attribute("properties")
            .is_some_and(|p| p.split_whitespace().any(|p| p == "nav"))
        {
            nav = Some(path.clone());
        }
        if item.attribute("media-type") == Some("application/x-dtbncx+xml") {
            ncx = Some(path.clone());
        }
        manifest.insert(id.to_string(), path);
    }
    let spine_element = document
        .descendants()
        .find(|n| n.tag_name().name() == "spine")
        .ok_or_else(invalid)?;
    let spine: Vec<String> = spine_element
        .children()
        .filter_map(|n| n.attribute("idref"))
        .filter_map(|id| manifest.get(id).cloned())
        .take(MAX_CHAPTERS)
        .collect();
    if spine.is_empty() {
        return Err(invalid());
    }
    let rtl = spine_element.attribute("page-progression-direction") == Some("rtl")
        || ["ar", "he", "fa", "ur"]
            .iter()
            .any(|l| first("language").to_ascii_lowercase().starts_with(l));

    // The table of contents: the EPUB 3 page, or the EPUB 2 file. Optional.
    let mut names = HashMap::new();
    if let Some(path) = nav.or(ncx)
        && let Ok(source) = member(zip, &path, MAX_XML_BYTES).map(text)
        && let Ok(contents) = xml(&source)
    {
        let from = address(&path);
        for node in contents.descendants() {
            let (target, name) = match node.tag_name().name() {
                "a" => (node.attribute("href"), label(node)),
                "navPoint" => {
                    let child = |name: &str| node.children().find(|n| n.tag_name().name() == name);
                    (
                        child("content").and_then(|c| c.attribute("src")),
                        child("navLabel").map(label).unwrap_or_default(),
                    )
                }
                _ => continue,
            };
            if let Some(target) = target.and_then(|t| resolve(&from, t))
                && !name.is_empty()
            {
                names.entry(target).or_insert(name);
            }
        }
    }
    Ok(Package {
        title: first("title"),
        author: first("creator"),
        rtl,
        spine,
        names,
    })
}

/// XHTML allows `<title/>`; an HTML parser would read everything after it as
/// that element's content. Writes such tags out in full.
fn close_empty_elements(source: &str) -> String {
    const VOID: [&str; 8] = ["br", "hr", "img", "meta", "link", "input", "col", "wbr"];
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(end) = rest.find("/>") {
        let (head, tail) = rest.split_at(end);
        let name = head.rfind('<').and_then(|open| {
            let tag = &head[open + 1..];
            let name: String = tag
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-'))
                .collect();
            (!name.is_empty() && !tag.contains('>')).then_some(name)
        });
        out.push_str(head);
        match name {
            Some(name) if !VOID.contains(&name.to_ascii_lowercase().as_str()) => {
                out.push_str("></");
                out.push_str(&name);
                out.push('>');
            }
            _ => out.push_str("/>"),
        }
        rest = &tail[2..];
    }
    out.push_str(rest);
    out
}

struct Pictures<'a, R: Read + Seek> {
    zip: &'a mut zip::ZipArchive<R>,
    found: Vec<String>,
    total: usize,
}

impl<R: Read + Seek> Assets for Pictures<'_, R> {
    fn keep(&mut self, reference: &str, from: &url::Url) -> Option<usize> {
        let path = resolve(from, reference)?;
        let data = member(self.zip, &path, MAX_IMAGE_BYTES).ok()?;
        self.total += data.len();
        let kind = crate::attachments::media_type(&path, &data);
        if !kind.starts_with("image/") || self.total > MAX_CHAPTER_IMAGES_BYTES {
            return None;
        }
        let encoded = base64::engine::general_purpose::STANDARD.encode(data);
        self.found.push(format!("data:{kind};base64,{encoded}"));
        Some(self.found.len() - 1)
    }

    fn style(&mut self, _: &str, _: &url::Url) -> Option<(String, url::Url)> {
        None
    }
}

/// SVG cover pages draw a picture through `<image>`; show it as an ordinary one.
fn svg_images(document: &Html) -> Vec<String> {
    document
        .tree
        .root()
        .traverse()
        .filter_map(|edge| match edge {
            Edge::Open(node) => match node.value() {
                Node::Element(e) if e.name() == "image" => e
                    .attrs()
                    .find(|(name, _)| name.ends_with("href"))
                    .map(|(_, v)| v.to_string()),
                _ => None,
            },
            Edge::Close(_) => None,
        })
        .take(20)
        .collect()
}

fn render<R: Read + Seek>(
    zip: &mut zip::ZipArchive<R>,
    package: &Package,
    index: usize,
) -> Result<String> {
    let path = package.spine.get(index).ok_or_else(invalid)?;
    let source = text(member(zip, path, MAX_CHAPTER_BYTES)?);
    let document = Html::parse_document(&close_empty_elements(&source));
    let from = address(path);
    let mut pictures = Pictures {
        zip,
        found: Vec::new(),
        total: 0,
    };
    let mut body = String::new();
    if let Some(node) = html::find(&document, "body") {
        html::serialize(node, true, &from, &mut pictures, &mut body);
    }
    for reference in svg_images(&document) {
        if let Some(n) = pictures.keep(&reference, &from) {
            body.push_str(&format!("<img src=\"{}\" alt=\"\">", html::placeholder(n)));
        }
    }
    // Placeholders become the pictures themselves. A mark that was in the book's
    // own text is not one and is left out.
    let mut filled = String::with_capacity(body.len());
    for (i, part) in body.split(MARK).enumerate() {
        match (i % 2, part.parse::<usize>()) {
            (1, Ok(n)) => filled.push_str(pictures.found.get(n).map_or("", String::as_str)),
            _ => filled.push_str(part),
        }
    }
    let direction = if package.rtl { "rtl" } else { "auto" };
    Ok(html::document(
        &format!(" dir=\"{direction}\""),
        "",
        html::READING_STYLE,
        &filled,
    ))
}

impl Db {
    fn with_book<T>(
        &self,
        attachment_id: &str,
        read: impl FnOnce(&mut zip::ZipArchive<rusqlite::blob::Blob<'_>>) -> Result<T>,
    ) -> Result<T> {
        let row: i64 = self
            .conn
            .query_row(
                "SELECT rowid FROM attachment_data WHERE attachment_id = ?1",
                [attachment_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Invalid("attachment_damaged"))?;
        // Read in place: the book is not copied into memory.
        let blob = self
            .conn
            .blob_open(MAIN_DB, c"attachment_data", c"data", row, true)?;
        let mut zip = zip::ZipArchive::new(blob).map_err(|_| invalid())?;
        read(&mut zip)
    }

    pub fn book(&self, attachment_id: &str) -> Result<Book> {
        self.with_book(attachment_id, |zip| {
            let package = open_package(zip)?;
            Ok(Book {
                chapters: package
                    .spine
                    .iter()
                    .map(|path| package.names.get(path).cloned().unwrap_or_default())
                    .collect(),
                title: package.title,
                author: package.author,
            })
        })
    }

    /// One chapter as a self-contained document.
    pub fn book_chapter(&self, attachment_id: &str, index: usize) -> Result<String> {
        self.with_book(attachment_id, |zip| {
            let package = open_package(zip)?;
            render(zip, &package, index)
        })
    }
}
