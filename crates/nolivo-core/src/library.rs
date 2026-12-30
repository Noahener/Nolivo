//! The digital library: documents and media kept as entries of type `library`.
//! The file itself is an attachment, so encryption, backups and deletion are the
//! same as for any other file. Large files are copied in and out in pieces and
//! never held whole in memory.

use crate::attachments::{self, Attachment, clean_name};
use crate::db::{now_ms, set_tags};
use crate::item::{MAX_BODY_BYTES, MAX_TITLE_CHARS};
use crate::net::{Cancel, Client, NetPolicy};
use crate::{Db, Error, Item, ItemInput, Result, normalize_url, search};
use rusqlite::blob::ZeroBlob;
use rusqlite::{Connection, MAIN_DB, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The largest file the library accepts.
pub const MAX_LIBRARY_BYTES: u64 = 500 * 1024 * 1024;
const CHUNK: usize = 256 * 1024;
/// Enough of a file to recognise its type.
pub(crate) const HEAD: usize = 64;
const MAX_AUTHOR_CHARS: usize = 300;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LibraryEntry {
    pub item_id: String,
    /// `None` for a saved link, or when the file is no longer there.
    pub attachment_id: Option<String>,
    /// The original file name.
    pub name: String,
    /// `pdf`, `epub`, `image`, `audio`, `video`, `text`, `link` or `other`.
    pub format: String,
    pub media_type: String,
    pub size: i64,
    pub source_url: String,
    pub author: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct StorageUse {
    pub library: i64,
    pub attachments: i64,
    pub web: i64,
    /// Files and pages of entries in the trash (included in the three above).
    pub trash: i64,
    /// The archive file, and how much of it is free for reuse.
    pub database: i64,
    pub free: i64,
}

pub(crate) fn format_of(media_type: &str) -> &'static str {
    match media_type {
        "application/pdf" => "pdf",
        "application/epub+zip" => "epub",
        t if t.starts_with("image/") => "image",
        t if t.starts_with("audio/") => "audio",
        t if t.starts_with("video/") => "video",
        t if t.starts_with("text/") => "text",
        _ => "other",
    }
}

fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(Error::Backup("cancelled"))
    } else {
        Ok(())
    }
}

fn hex(hash: Sha256) -> String {
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Reads until `buffer` is full or the source ends.
fn fill(source: &mut dyn Read, buffer: &mut [u8]) -> Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match source.read(&mut buffer[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Err(Error::Backup("file_error")),
        }
    }
    Ok(filled)
}

/// Adds an attachment of exactly `attachment.size` bytes read from `source`.
/// Sets its media type from the content and returns its SHA-256. Run it inside a
/// transaction: a failure leaves a partly written row.
pub(crate) fn insert_stream(
    conn: &Connection,
    attachment: &mut Attachment,
    source: &mut dyn Read,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<String> {
    let size = i32::try_from(attachment.size).map_err(|_| Error::Invalid("file_too_large"))?;
    conn.execute(
        "INSERT INTO attachments (id, item_id, name, media_type, size, sha256, created_at)
         VALUES (?1, ?2, ?3, '', ?4, '', ?5)",
        params![
            attachment.id,
            attachment.item_id,
            attachment.name,
            attachment.size,
            attachment.created_at
        ],
    )?;
    conn.execute(
        "INSERT INTO attachment_data (attachment_id, data) VALUES (?1, ?2)",
        params![attachment.id, ZeroBlob(size)],
    )?;
    let row = conn.last_insert_rowid();
    let mut blob = conn.blob_open(MAIN_DB, c"attachment_data", c"data", row, false)?;
    let mut buffer = vec![0u8; CHUNK];
    let mut hash = Sha256::new();
    let mut written = 0u64;
    loop {
        check_cancel(cancel)?;
        let n = fill(source, &mut buffer)?;
        if n == 0 {
            break;
        }
        if written == 0 {
            attachment.media_type =
                attachments::media_type(&attachment.name, &buffer[..n.min(HEAD)]).into();
        }
        written += n as u64;
        // A file that grew or shrank while being read is not stored.
        if written > attachment.size as u64 {
            return Err(Error::Invalid("file_changed"));
        }
        hash.update(&buffer[..n]);
        blob.write_all(&buffer[..n])?;
        progress(written);
    }
    if written != attachment.size as u64 {
        return Err(Error::Invalid("file_changed"));
    }
    if written == 0 {
        attachment.media_type = attachments::media_type(&attachment.name, &[]).into();
    }
    drop(blob);
    let sha = hex(hash);
    conn.execute(
        "UPDATE attachments SET media_type = ?2, sha256 = ?3 WHERE id = ?1",
        params![attachment.id, attachment.media_type, sha],
    )?;
    Ok(sha)
}

/// Writes a stored file to `target`, failing if it is not what was stored. The
/// last byte is checked only at the end, so discard the output on failure.
pub(crate) fn copy_out(
    conn: &Connection,
    id: &str,
    target: &mut dyn Write,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<()> {
    let damaged = Error::Invalid("attachment_damaged");
    let found: Option<(i64, i64, String)> = conn
        .query_row(
            "SELECT d.rowid, a.size, a.sha256 FROM attachments a
             JOIN attachment_data d ON d.attachment_id = a.id WHERE a.id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((row, size, sha)) = found else {
        return Err(damaged);
    };
    let mut blob = conn.blob_open(MAIN_DB, c"attachment_data", c"data", row, true)?;
    if blob.len() as i64 != size {
        return Err(damaged);
    }
    let mut buffer = vec![0u8; CHUNK];
    let mut hash = Sha256::new();
    let mut done = 0u64;
    loop {
        check_cancel(cancel)?;
        let n = fill(&mut blob, &mut buffer)?;
        if n == 0 {
            break;
        }
        done += n as u64;
        hash.update(&buffer[..n]);
        target.write_all(&buffer[..n])?;
        progress(done);
    }
    if hex(hash) == sha {
        Ok(())
    } else {
        Err(damaged)
    }
}

fn stream_hash(source: &mut dyn Read, cancel: &AtomicBool) -> Result<(String, u64)> {
    let mut buffer = vec![0u8; CHUNK];
    let mut hash = Sha256::new();
    let mut size = 0u64;
    loop {
        check_cancel(cancel)?;
        let n = fill(source, &mut buffer)?;
        if n == 0 {
            return Ok((hex(hash), size));
        }
        size += n as u64;
        if size > MAX_LIBRARY_BYTES {
            return Err(Error::Invalid("file_too_large"));
        }
        hash.update(&buffer[..n]);
    }
}

fn title_from(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let stem = if stem.trim().is_empty() { name } else { stem };
    stem.chars().take(MAX_TITLE_CHARS).collect()
}

fn clip(text: &str, limit: usize) -> String {
    text.trim().chars().take(limit).collect()
}

/// Inserts the entry itself. Its index row is written by the caller, once the
/// file and details that are searched exist.
fn new_entry(conn: &Connection, title: &str, body: &str, tags: &[String]) -> Result<String> {
    ItemInput {
        title: title.into(),
        body: body.into(),
        tags: tags.to_vec(),
        ..Default::default()
    }
    .validate()?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_ms();
    conn.execute(
        "INSERT INTO items (id, item_type, title, body, created_at, modified_at)
         VALUES (?1, 'library', ?2, ?3, ?4, ?4)",
        params![id, title, body, now],
    )?;
    set_tags(conn, &id, tags)?;
    Ok(id)
}

const ENTRY: &str = "SELECT m.item_id, a.id, COALESCE(a.name, ''), m.format,
    COALESCE(a.media_type, ''), COALESCE(a.size, 0), m.source_url, m.author
    FROM library_meta m
    LEFT JOIN attachments a ON a.id = m.attachment_id AND a.item_id = m.item_id";

fn entry(r: &rusqlite::Row) -> rusqlite::Result<LibraryEntry> {
    Ok(LibraryEntry {
        item_id: r.get(0)?,
        attachment_id: r.get(1)?,
        name: r.get(2)?,
        format: r.get(3)?,
        media_type: r.get(4)?,
        size: r.get(5)?,
        source_url: r.get(6)?,
        author: r.get(7)?,
    })
}

impl Db {
    /// Stores a file as a new library entry. If the same content is already in
    /// the library, that entry is returned with `true` and nothing is added.
    pub fn add_library_file<S: Read + Seek>(
        &mut self,
        source: &mut S,
        name: &str,
        source_url: &str,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(Item, bool)> {
        let file_error = |_| Error::Backup("file_error");
        source.seek(SeekFrom::Start(0)).map_err(file_error)?;
        let (sha, size) = stream_hash(source, cancel)?;
        let same: Option<String> = self
            .conn
            .query_row(
                "SELECT i.id FROM library_meta m
                 JOIN items i ON i.id = m.item_id
                 JOIN attachments a ON a.id = m.attachment_id
                 WHERE a.sha256 = ?1 AND i.deleted_at IS NULL LIMIT 1",
                [&sha],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = same {
            return Ok((self.get(&id)?, true));
        }
        source.seek(SeekFrom::Start(0)).map_err(file_error)?;

        let name = clean_name(name);
        let tx = self.conn.transaction()?;
        let id = new_entry(&tx, &title_from(&name), "", &[])?;
        let mut attachment = Attachment {
            id: uuid::Uuid::new_v4().to_string(),
            item_id: id.clone(),
            name,
            media_type: String::new(),
            size: size as i64,
            created_at: now_ms(),
        };
        let stored = insert_stream(&tx, &mut attachment, source, cancel, &mut |done| {
            progress(done, size)
        })?;
        if stored != sha {
            return Err(Error::Invalid("file_changed"));
        }
        tx.execute(
            "INSERT INTO library_meta (item_id, attachment_id, format, source_url, author)
             VALUES (?1, ?2, ?3, ?4, '')",
            params![
                id,
                attachment.id,
                format_of(&attachment.media_type),
                source_url
            ],
        )?;
        search::index_item(&tx, &id)?;
        tx.commit()?;
        if attachment.media_type == "application/epub+zip" {
            self.name_from_book(&id, &attachment.id)?;
        }
        Ok((self.get(&id)?, false))
    }

    /// Takes a book's own title and author. A book that cannot be read keeps
    /// the name of its file.
    fn name_from_book(&mut self, item_id: &str, attachment_id: &str) -> Result<()> {
        let Ok(book) = self.book(attachment_id) else {
            return Ok(());
        };
        let tx = self.conn.transaction()?;
        let title = clip(&book.title, MAX_TITLE_CHARS);
        if !title.is_empty() {
            tx.execute(
                "UPDATE items SET title = ?2 WHERE id = ?1",
                params![item_id, title],
            )?;
        }
        tx.execute(
            "UPDATE library_meta SET author = ?2 WHERE item_id = ?1",
            params![item_id, clip(&book.author, MAX_AUTHOR_CHARS)],
        )?;
        search::index_item(&tx, item_id)?;
        tx.commit()?;
        Ok(())
    }

    /// Saves a link with what is known about it; no file is downloaded. The same
    /// address again returns the entry that has it.
    pub fn add_library_link(
        &mut self,
        address: &str,
        title: &str,
        author: &str,
    ) -> Result<(Item, bool)> {
        let url = normalize_url(address)?.to_string();
        let same: Option<String> = self
            .conn
            .query_row(
                "SELECT i.id FROM library_meta m JOIN items i ON i.id = m.item_id
                 WHERE m.format = 'link' AND m.source_url = ?1 AND i.deleted_at IS NULL LIMIT 1",
                [&url],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = same {
            return Ok((self.get(&id)?, true));
        }
        let title = match clip(title, MAX_TITLE_CHARS) {
            t if t.is_empty() => clip(&url, MAX_TITLE_CHARS),
            t => t,
        };
        let tx = self.conn.transaction()?;
        let id = new_entry(&tx, &title, "", &[])?;
        tx.execute(
            "INSERT INTO library_meta (item_id, attachment_id, format, source_url, author)
             VALUES (?1, NULL, 'link', ?2, ?3)",
            params![id, url, clip(author, MAX_AUTHOR_CHARS)],
        )?;
        search::index_item(&tx, &id)?;
        tx.commit()?;
        Ok((self.get(&id)?, false))
    }

    /// Changes who made it and where it came from.
    pub fn describe_library(
        &mut self,
        item_id: &str,
        author: &str,
        source_url: &str,
    ) -> Result<()> {
        let source_url = match source_url.trim() {
            "" => String::new(),
            address => normalize_url(address)?.to_string(),
        };
        if author.len() > MAX_BODY_BYTES {
            return Err(Error::Invalid("body_too_long"));
        }
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE library_meta SET author = ?2, source_url = ?3 WHERE item_id = ?1",
            params![item_id, clip(author, MAX_AUTHOR_CHARS), source_url],
        )?;
        if changed == 0 {
            return Err(Error::NotFound(item_id.into()));
        }
        tx.execute(
            "UPDATE items SET modified_at = ?2 WHERE id = ?1",
            params![item_id, now_ms()],
        )?;
        search::index_item(&tx, item_id)?;
        tx.commit()?;
        Ok(())
    }

    pub fn library(&self) -> Result<Vec<LibraryEntry>> {
        let mut statement = self.conn.prepare(ENTRY)?;
        let found = statement
            .query_map([], entry)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(found)
    }

    pub fn library_entry(&self, item_id: &str) -> Result<LibraryEntry> {
        self.conn
            .query_row(&format!("{ENTRY} WHERE m.item_id = ?1"), [item_id], entry)
            .optional()?
            .ok_or_else(|| Error::NotFound(item_id.into()))
    }

    /// Lets `take` read a stored file. It checks what it reads.
    pub(crate) fn read_attachment(
        &self,
        id: &str,
        mut take: impl FnMut(&mut dyn Read) -> Result<()>,
    ) -> Result<()> {
        let row: i64 = self
            .conn
            .query_row(
                "SELECT rowid FROM attachment_data WHERE attachment_id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Invalid("attachment_damaged"))?;
        let mut blob = self
            .conn
            .blob_open(MAIN_DB, c"attachment_data", c"data", row, true)?;
        take(&mut blob)
    }

    /// Writes a stored file out, checking it on the way. On an error, discard
    /// what was written.
    pub fn copy_attachment(
        &self,
        id: &str,
        target: &mut dyn Write,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64),
    ) -> Result<()> {
        copy_out(&self.conn, id, target, cancel, progress)
    }

    /// Whether a stored file is still exactly what was stored.
    pub fn verify_attachment(&self, id: &str) -> Result<bool> {
        match copy_out(
            &self.conn,
            id,
            &mut std::io::sink(),
            &AtomicBool::new(false),
            &mut |_| {},
        ) {
            Ok(()) => Ok(true),
            Err(Error::Invalid("attachment_damaged")) => Ok(false),
            Err(e) => Err(e),
        }
    }

    pub fn storage_use(&self) -> Result<StorageUse> {
        let one = |sql: &str| -> Result<i64> { Ok(self.conn.query_row(sql, [], |r| r.get(0))?) };
        const MAIN: &str = "EXISTS (SELECT 1 FROM library_meta m WHERE m.attachment_id = a.id)";
        const PAGES: &str = "SELECT COALESCE(sum(length(CAST(c.page_html AS BLOB))
            + length(CAST(c.reader_html AS BLOB))
            + COALESCE((SELECT sum(r.size) FROM web_resources r WHERE r.capture_id = c.id), 0)), 0)
            FROM web_captures c";
        let trashed = "JOIN items i ON i.id = %.item_id WHERE i.deleted_at IS NOT NULL";
        // SQLCipher answers this one as text ("cipher_page_size").
        let page_size = self
            .conn
            .query_row("PRAGMA page_size", [], |r| {
                Ok(match r.get_ref(0)? {
                    rusqlite::types::ValueRef::Text(text) => {
                        std::str::from_utf8(text).ok().and_then(|t| t.parse().ok())
                    }
                    other => other.as_i64().ok(),
                })
            })?
            .ok_or(Error::Invalid("database"))?;
        Ok(StorageUse {
            library: one(&format!(
                "SELECT COALESCE(sum(a.size), 0) FROM attachments a WHERE {MAIN}"
            ))?,
            attachments: one(&format!(
                "SELECT COALESCE(sum(a.size), 0) FROM attachments a WHERE NOT {MAIN}"
            ))?,
            web: one(PAGES)?,
            trash: one(&format!(
                "SELECT COALESCE(sum(a.size), 0) FROM attachments a {}",
                trashed.replace('%', "a")
            ))? + one(&format!("{PAGES} {}", trashed.replace('%', "c")))?,
            database: one("PRAGMA page_count")? * page_size,
            free: one("PRAGMA freelist_count")? * page_size,
        })
    }
}

/// The largest file taken from an address.
const MAX_DOWNLOAD_BYTES: usize = 100 * 1024 * 1024;
const DOWNLOAD_TIME: Duration = Duration::from_secs(600);

/// A file fetched from an address, not yet stored.
pub struct Download {
    pub name: String,
    pub url: String,
    pub bytes: Vec<u8>,
}

/// Fetches one file, with the same guard as saved pages. A web page is refused:
/// the web archive is where pages are saved.
pub fn download(
    address: &str,
    policy: NetPolicy,
    cancel: Cancel,
    progress: &mut dyn FnMut(u64),
) -> Result<Download> {
    let url = normalize_url(address)?;
    let found =
        Client::new(policy, cancel, DOWNLOAD_TIME).get(&url, MAX_DOWNLOAD_BYTES, &mut |bytes| {
            progress(bytes as u64)
        })?;
    if matches!(
        found.media_type.as_str(),
        "text/html" | "application/xhtml+xml"
    ) {
        return Err(Error::Invalid("is_a_page"));
    }
    Ok(Download {
        name: download_name(&found.url, &found.media_type),
        url: found.url.to_string(),
        bytes: found.bytes,
    })
}

fn download_name(url: &url::Url, media_type: &str) -> String {
    let last = url
        .path_segments()
        .and_then(|mut s| s.rfind(|p| !p.is_empty()))
        .unwrap_or("download");
    let name = clean_name(&crate::epub::percent_decode(last));
    if name.contains('.') {
        return name;
    }
    let extension = match media_type {
        "application/pdf" => "pdf",
        "application/epub+zip" => "epub",
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "audio/mpeg" => "mp3",
        "video/mp4" => "mp4",
        _ => return name,
    };
    format!("{name}.{extension}")
}

fn is_youtube(url: &url::Url) -> bool {
    matches!(
        url.host_str(),
        Some("youtube.com" | "www.youtube.com" | "m.youtube.com" | "youtu.be")
    )
}

fn oembed(bytes: &[u8]) -> (String, String) {
    let value: serde_json::Value = serde_json::from_slice(bytes).unwrap_or_default();
    let field = |name: &str| clip(value[name].as_str().unwrap_or_default(), MAX_AUTHOR_CHARS);
    (field("title"), field("author_name"))
}

/// The title and channel of a YouTube link, from the site's public oEmbed
/// address. Empty for other sites or when it cannot be asked. No video or
/// transcript is fetched.
pub fn link_details(address: &str, policy: NetPolicy, cancel: Cancel) -> (String, String) {
    let ask = || -> Option<(String, String)> {
        let url = normalize_url(address).ok()?;
        if !is_youtube(&url) {
            return None;
        }
        let mut request = url::Url::parse("https://www.youtube.com/oembed").ok()?;
        request
            .query_pairs_mut()
            .append_pair("format", "json")
            .append_pair("url", url.as_str());
        let found = Client::new(policy, cancel, Duration::from_secs(15))
            .get(&request, 64 * 1024, &mut |_| {})
            .ok()?;
        Some(oembed(&found.bytes))
    };
    ask().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_is_named_from_its_address() {
        let name =
            |address: &str, kind: &str| download_name(&url::Url::parse(address).unwrap(), kind);
        assert_eq!(
            name("https://e.com/a/%D9%85%D9%84%D9%81.pdf?x=1", ""),
            "ملف.pdf"
        );
        assert_eq!(name("https://e.com/get/42", "application/pdf"), "42.pdf");
        assert_eq!(name("https://e.com/", "image/png"), "download.png");
        assert_eq!(name("https://e.com/..%2F..%2Fx", ""), "x");
    }

    #[test]
    fn only_the_title_and_channel_are_read_from_oembed() {
        let found = oembed(br#"{"title":" Talk ","author_name":"Someone","html":"<iframe>"}"#);
        assert_eq!(found, ("Talk".into(), "Someone".into()));
        assert_eq!(oembed(b"<html>"), Default::default());
    }
}
