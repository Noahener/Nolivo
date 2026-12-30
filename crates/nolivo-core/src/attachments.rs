//! Files attached to entries. Their bytes live inside the encrypted database,
//! so backups, restores and transactions cover them and a reference cannot be
//! left pointing at nothing.

use crate::db::now_ms;
use crate::{Db, Error, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};

pub const MAX_ATTACHMENT_BYTES: usize = 50 * 1024 * 1024;
pub const MAX_ATTACHMENTS_PER_ITEM: i64 = 100;
const MAX_NAME_CHARS: usize = 200;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Attachment {
    pub id: String,
    pub item_id: String,
    pub name: String,
    pub media_type: String,
    pub size: i64,
    pub created_at: i64,
}

pub(crate) fn digest(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The content decides for the types that are shown in the app; the extension
/// only labels the rest.
pub(crate) fn media_type(name: &str, data: &[u8]) -> &'static str {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return "image/png";
    }
    if data.starts_with(b"\xff\xd8\xff") {
        return "image/jpeg";
    }
    if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        return "image/gif";
    }
    if data.len() > 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP" {
        return "image/webp";
    }
    if data.starts_with(b"%PDF-") {
        return "application/pdf";
    }
    // The first entry of an EPUB is its type, stored uncompressed.
    if data.starts_with(b"PK\x03\x04")
        && data.get(30..58) == Some(&b"mimetypeapplication/epub+zip"[..])
    {
        return "application/epub+zip";
    }
    let extension = name
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if data.len() > 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WAVE" {
        return "audio/wav";
    }
    if data.starts_with(b"fLaC") {
        return "audio/flac";
    }
    if data.starts_with(b"ID3") || (data.starts_with(b"\xff") && extension == "mp3") {
        return "audio/mpeg";
    }
    if data.starts_with(b"OggS") {
        return if extension == "ogv" {
            "video/ogg"
        } else {
            "audio/ogg"
        };
    }
    if data.get(4..8) == Some(&b"ftyp"[..]) {
        match extension.as_str() {
            "m4a" | "m4b" => return "audio/mp4",
            "mov" => return "video/quicktime",
            "mp4" | "m4v" => return "video/mp4",
            _ => {}
        }
    }
    if data.starts_with(b"\x1a\x45\xdf\xa3") {
        return if extension == "mkv" {
            "video/x-matroska"
        } else {
            "video/webm"
        };
    }
    match extension.as_str() {
        "txt" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        _ => "application/octet-stream",
    }
}

/// A display name, never a path: no separators, control or direction-override
/// characters.
pub(crate) fn clean_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let kept: String = last
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(MAX_NAME_CHARS)
        .collect();
    match kept.trim().trim_matches('.') {
        "" => "file".into(),
        _ => kept.trim().to_string(),
    }
}

pub(crate) fn insert(conn: &Connection, attachment: &Attachment, data: &[u8]) -> Result<()> {
    conn.execute(
        "INSERT INTO attachments (id, item_id, name, media_type, size, sha256, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            attachment.id,
            attachment.item_id,
            attachment.name,
            attachment.media_type,
            data.len() as i64,
            digest(data),
            attachment.created_at
        ],
    )?;
    conn.execute(
        "INSERT INTO attachment_data (attachment_id, data) VALUES (?1, ?2)",
        params![attachment.id, data],
    )?;
    Ok(())
}

const COLUMNS: &str = "id, item_id, name, media_type, size, created_at";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Attachment> {
    Ok(Attachment {
        id: r.get(0)?,
        item_id: r.get(1)?,
        name: r.get(2)?,
        media_type: r.get(3)?,
        size: r.get(4)?,
        created_at: r.get(5)?,
    })
}

/// Attachments whose stored bytes do not match what was recorded.
pub(crate) fn damaged(conn: &Connection) -> Result<Vec<String>> {
    let mut statement = conn.prepare("SELECT id FROM attachments")?;
    let ids = statement
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut broken = Vec::new();
    for id in ids {
        // In pieces: a library file can be hundreds of megabytes.
        let checked = crate::library::copy_out(
            conn,
            &id,
            &mut std::io::sink(),
            &std::sync::atomic::AtomicBool::new(false),
            &mut |_| {},
        );
        match checked {
            Ok(()) => {}
            Err(Error::Invalid("attachment_damaged")) => broken.push(id),
            Err(e) => return Err(e),
        }
    }
    Ok(broken)
}

impl Db {
    pub fn attach(&mut self, item_id: &str, name: &str, data: &[u8]) -> Result<Attachment> {
        if data.len() > MAX_ATTACHMENT_BYTES {
            return Err(Error::Invalid("attachment_too_large"));
        }
        let name = clean_name(name);
        let attachment = Attachment {
            id: uuid::Uuid::new_v4().to_string(),
            item_id: item_id.into(),
            media_type: media_type(&name, data).into(),
            name,
            size: data.len() as i64,
            created_at: now_ms(),
        };
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE items SET modified_at = ?2 WHERE id = ?1 AND deleted_at IS NULL",
            params![item_id, attachment.created_at],
        )?;
        if changed == 0 {
            return Err(Error::NotFound(item_id.into()));
        }
        let count: i64 = tx.query_row(
            "SELECT count(*) FROM attachments WHERE item_id = ?1",
            [item_id],
            |r| r.get(0),
        )?;
        if count >= MAX_ATTACHMENTS_PER_ITEM {
            return Err(Error::Invalid("too_many_attachments"));
        }
        insert(&tx, &attachment, data)?;
        tx.commit()?;
        Ok(attachment)
    }

    pub fn attachments(&self, item_id: &str) -> Result<Vec<Attachment>> {
        let mut statement = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM attachments WHERE item_id = ?1
             AND id NOT IN (SELECT attachment_id FROM library_meta
                            WHERE attachment_id IS NOT NULL)
             ORDER BY created_at, rowid"
        ))?;
        let found = statement
            .query_map([item_id], row)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(found)
    }

    pub fn attachment(&self, id: &str) -> Result<Attachment> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM attachments WHERE id = ?1"),
                [id],
                row,
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(id.into()))
    }

    /// The bytes, only if they are what was stored.
    pub fn attachment_data(&self, id: &str) -> Result<Vec<u8>> {
        let found: Option<(Vec<u8>, String)> = self
            .conn
            .query_row(
                "SELECT d.data, a.sha256 FROM attachments a
                 JOIN attachment_data d ON d.attachment_id = a.id WHERE a.id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match found {
            Some((data, sha)) if digest(&data) == sha => Ok(data),
            _ => Err(Error::Invalid("attachment_damaged")),
        }
    }

    /// A library entry's own file stays with it; delete the entry instead.
    pub fn remove_attachment(&self, id: &str) -> Result<()> {
        let main: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM library_meta WHERE attachment_id = ?1)",
            [id],
            |r| r.get(0),
        )?;
        if main {
            return Err(Error::Invalid("main_file"));
        }
        match self
            .conn
            .execute("DELETE FROM attachments WHERE id = ?1", [id])?
        {
            0 => Err(Error::NotFound(id.into())),
            _ => Ok(()),
        }
    }
}
