//! Portable export and merging import. Format: docs/export-format.md.
//!
//! An import only ever adds. Everything happens in one transaction, so a
//! failure or a crash leaves the archive as it was.

use crate::attachments::{Attachment, MAX_ATTACHMENT_BYTES, clean_name, digest};
use crate::item::is_valid_date;
use crate::{DatePrecision, Db, Error, ItemInput, Result, normalize, search};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use zip::write::SimpleFileOptions;

const FORMAT: &str = "nolivo-export";
pub(crate) const VERSION: u32 = 4;
const RECORDS: &str = "nolivo.json";
const MAX_RECORDS_BYTES: u64 = 256 * 1024 * 1024;
const MAX_TIME_MS: i64 = 253_402_214_400_000;
const MAX_PAGE_MEMBER: u64 = 64 * 1024 * 1024;
const MAX_RESOURCE_MEMBER: i64 = 5 * 1024 * 1024;
const KINDS: [&str; 4] = ["related", "continues", "inspired_by", "mentions"];

#[derive(Debug, Serialize, Deserialize, Clone)]
pub(crate) struct ExportItem {
    pub id: String,
    #[serde(rename = "type")]
    pub item_type: String,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    pub modified_at: i64,
    pub event_date: Option<String>,
    pub event_precision: Option<DatePrecision>,
    pub deleted_at: Option<i64>,
    pub tags: Vec<String>,
    /// For an entry of type `library` (version 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<ExportLibrary>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub(crate) struct ExportLibrary {
    /// The entry's own file; `None` for a link.
    pub attachment_id: Option<String>,
    pub format: String,
    pub source_url: String,
    pub author: String,
    /// Of that file, so that two different files are never taken as one entry.
    #[serde(default)]
    pub sha256: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ExportRelation {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub created_at: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ExportAttachment {
    pub id: String,
    pub item_id: String,
    pub name: String,
    pub media_type: String,
    pub size: i64,
    pub sha256: String,
    pub created_at: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Feedback {
    pub item_id: String,
    /// `None` means "never suggest this".
    pub snoozed_until: Option<String>,
    /// How and when that was chosen (version 4).
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub decided_at: Option<i64>,
    #[serde(default = "once")]
    pub times: i64,
}

fn once() -> i64 {
    1
}

/// An entry the user marked as gone over (version 4). When entries were
/// opened is not exported.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Reviewed {
    pub item_id: String,
    pub at: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Records {
    pub format: String,
    pub version: u32,
    pub items: Vec<ExportItem>,
    pub relations: Vec<ExportRelation>,
    pub attachments: Vec<ExportAttachment>,
    pub feedback: Vec<Feedback>,
    /// Saved web pages (version 2).
    #[serde(default)]
    pub captures: Vec<ExportCapture>,
    #[serde(default)]
    pub reviewed: Vec<Reviewed>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ExportCapture {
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
    pub resources: Vec<ExportResource>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ExportResource {
    pub seq: i64,
    pub url: String,
    pub media_type: String,
    pub size: i64,
    /// Empty for a resource that was not captured.
    pub sha256: String,
    pub error: String,
}

/// What an import would do, or did.
#[derive(Debug, Default, Clone, Serialize, PartialEq)]
pub struct ImportSummary {
    pub new: usize,
    /// Already here under the same identity.
    pub identical: usize,
    /// Already here as a different entry with the same content.
    pub duplicates: usize,
    /// Same identity, different content.
    pub conflicts: usize,
    pub attachments: usize,
    pub relations: usize,
}

/// Where the bytes of an import come from.
pub(crate) enum Source {
    Package(PathBuf),
    Archive(Box<Db>),
}

fn failed() -> Error {
    Error::Backup("export_failed")
}

fn invalid() -> Error {
    Error::Backup("import_invalid")
}

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn valid_time(t: i64) -> bool {
    (0..=MAX_TIME_MS).contains(&t)
}

/// Nothing from a package is used before every record has passed.
fn validate(records: &Records) -> Result<()> {
    if records.format != FORMAT {
        return Err(invalid());
    }
    if records.version > VERSION {
        return Err(Error::Backup("newer_format"));
    }
    let mut ids = HashSet::new();
    for item in &records.items {
        let input = ItemInput {
            title: item.title.clone(),
            body: item.body.clone(),
            event_date: item.event_date.clone(),
            event_precision: item.event_precision,
            tags: item.tags.clone(),
            item_type: match item.item_type.as_str() {
                "web" | "library" if item.event_date.is_none() => None,
                _ => Some(item.item_type.clone()),
            },
        };
        if !valid_id(&item.id)
            || !ids.insert(item.id.as_str())
            || !valid_time(item.created_at)
            || !valid_time(item.modified_at)
            || item.deleted_at.is_some_and(|t| !valid_time(t))
            || input.validate().is_err()
            || (item.item_type == "library") != item.library.is_some()
        {
            return Err(invalid());
        }
    }
    for r in &records.relations {
        if !ids.contains(r.source.as_str())
            || !ids.contains(r.target.as_str())
            || r.source == r.target
            || !KINDS.contains(&r.kind.as_str())
            || !valid_time(r.created_at)
        {
            return Err(invalid());
        }
    }
    let files: HashMap<&str, &str> = records
        .attachments
        .iter()
        .map(|a| (a.id.as_str(), a.item_id.as_str()))
        .collect();
    let mut main_files = HashSet::new();
    for item in &records.items {
        let Some(library) = &item.library else {
            continue;
        };
        let file_ok = library
            .attachment_id
            .as_deref()
            .is_none_or(|id| files.get(id) == Some(&item.id.as_str()) && main_files.insert(id));
        let formats = [
            "pdf", "epub", "image", "audio", "video", "text", "link", "other",
        ];
        if !file_ok
            || !formats.contains(&library.format.as_str())
            || !(library.source_url.is_empty()
                || crate::net::normalize_url(&library.source_url).is_ok())
            || library.author.chars().count() > 300
        {
            return Err(invalid());
        }
    }
    let mut seen = HashSet::new();
    for a in &records.attachments {
        let limit = if main_files.contains(a.id.as_str()) {
            crate::MAX_LIBRARY_BYTES
        } else {
            MAX_ATTACHMENT_BYTES as u64
        };
        if !valid_id(&a.id)
            || !seen.insert(a.id.as_str())
            || !ids.contains(a.item_id.as_str())
            || !(0..=limit as i64).contains(&a.size)
            || a.sha256.len() != 64
            || !valid_time(a.created_at)
        {
            return Err(invalid());
        }
    }
    let mut versions = HashSet::new();
    for c in &records.captures {
        let mut seqs = HashSet::new();
        let resources_ok = c.resources.iter().all(|r| {
            (0..10_000).contains(&r.seq)
                && seqs.insert(r.seq)
                && (0..=MAX_RESOURCE_MEMBER).contains(&r.size)
                && (r.sha256.len() == 64 || (r.sha256.is_empty() && r.size == 0))
        });
        if !valid_id(&c.id)
            || !versions.insert(c.id.as_str())
            || !ids.contains(c.item_id.as_str())
            || !matches!(c.status.as_str(), "complete" | "partial")
            || !valid_time(c.captured_at)
            || crate::net::normalize_url(&c.final_url).is_err()
            || !resources_ok
        {
            return Err(invalid());
        }
    }
    let feedback_ok = records.feedback.iter().all(|f| {
        ids.contains(f.item_id.as_str())
            && f.snoozed_until.as_deref().is_none_or(is_valid_date)
            && f.kind
                .as_deref()
                .is_none_or(|k| matches!(k, "snoozed" | "dismissed" | "hidden"))
            && f.decided_at.is_none_or(valid_time)
            && (1..=1_000_000).contains(&f.times)
    });
    let reviewed_ok = records
        .reviewed
        .iter()
        .all(|r| ids.contains(r.item_id.as_str()) && valid_time(r.at));
    if !feedback_ok || !reviewed_ok {
        return Err(invalid());
    }
    Ok(())
}

fn package(path: &Path) -> Result<zip::ZipArchive<File>> {
    let file = File::open(path).map_err(|_| Error::Backup("backup_unreadable"))?;
    zip::ZipArchive::new(file).map_err(|_| invalid())
}

/// Reads one member by exact name, never more than `limit` bytes. Nothing is
/// ever extracted to a path taken from the package.
fn member(archive: &mut zip::ZipArchive<File>, name: &str, limit: u64) -> Result<Vec<u8>> {
    let file = archive.by_name(name).map_err(|_| invalid())?;
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid())?;
    if bytes.len() as u64 > limit {
        return Err(invalid());
    }
    Ok(bytes)
}

fn page_name(capture: &str, reading: bool) -> String {
    let file = if reading { "reader.html" } else { "page.html" };
    format!("web/{capture}/{file}")
}

fn resource_name(capture: &str, seq: i64) -> String {
    format!("web/{capture}/{seq}")
}

fn attachment_name(id: &str) -> String {
    format!("attachments/{id}")
}

impl Db {
    fn stored_page(&self, capture: &str, reading: bool) -> Result<String> {
        let column = if reading { "reader_html" } else { "page_html" };
        Ok(self.conn.query_row(
            &format!("SELECT {column} FROM web_captures WHERE id = ?1"),
            [capture],
            |r| r.get(0),
        )?)
    }

    fn resource_data(&self, capture: &str, seq: i64) -> Result<Vec<u8>> {
        Ok(self.conn.query_row(
            "SELECT data FROM web_resources WHERE capture_id = ?1 AND seq = ?2",
            params![capture, seq],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn records(&self) -> Result<Records> {
        let mut library: HashMap<String, ExportLibrary> = self
            .conn
            .prepare(
                "SELECT m.item_id, a.id, m.format, m.source_url, m.author,
                        COALESCE(a.sha256, '')
                 FROM library_meta m LEFT JOIN attachments a
                   ON a.id = m.attachment_id AND a.item_id = m.item_id",
            )?
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    ExportLibrary {
                        attachment_id: r.get(1)?,
                        format: r.get(2)?,
                        source_url: r.get(3)?,
                        author: r.get(4)?,
                        sha256: r.get(5)?,
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let items = self
            .query(
                &format!(
                    "SELECT {} FROM items i ORDER BY i.created_at, i.rowid",
                    crate::db::COLUMNS
                ),
                [],
            )?
            .into_iter()
            .map(|i| ExportItem {
                library: library.remove(&i.id),
                id: i.id,
                item_type: i.item_type,
                title: i.title,
                body: i.body,
                created_at: i.created_at,
                modified_at: i.modified_at,
                event_date: i.event_date,
                event_precision: i.event_precision,
                deleted_at: i.deleted_at,
                tags: i.tags,
            })
            .collect();
        let relations = self
            .conn
            .prepare("SELECT source_id, target_id, kind, created_at FROM relations ORDER BY rowid")?
            .query_map([], |r| {
                Ok(ExportRelation {
                    source: r.get(0)?,
                    target: r.get(1)?,
                    kind: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let attachments = self
            .conn
            .prepare(
                "SELECT id, item_id, name, media_type, size, sha256, created_at
                 FROM attachments ORDER BY rowid",
            )?
            .query_map([], |r| {
                Ok(ExportAttachment {
                    id: r.get(0)?,
                    item_id: r.get(1)?,
                    name: r.get(2)?,
                    media_type: r.get(3)?,
                    size: r.get(4)?,
                    sha256: r.get(5)?,
                    created_at: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let feedback = self
            .conn
            .prepare(
                "SELECT item_id, snoozed_until, kind, decided_at, times
                 FROM resurfacing_feedback ORDER BY item_id",
            )?
            .query_map([], |r| {
                Ok(Feedback {
                    item_id: r.get(0)?,
                    snoozed_until: r.get(1)?,
                    kind: r.get(2)?,
                    decided_at: r.get(3)?,
                    times: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut captures: Vec<ExportCapture> = self
            .conn
            .prepare(
                "SELECT id, item_id, url, final_url, captured_at, status, note,
                        page_title, author, publisher FROM web_captures ORDER BY rowid",
            )?
            .query_map([], |r| {
                Ok(ExportCapture {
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
                    resources: Vec::new(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut stmt = self.conn.prepare(
            "SELECT seq, url, media_type, size, sha256, error FROM web_resources
             WHERE capture_id = ?1 ORDER BY seq",
        )?;
        for capture in &mut captures {
            capture.resources = stmt
                .query_map([&capture.id], |r| {
                    Ok(ExportResource {
                        seq: r.get(0)?,
                        url: r.get(1)?,
                        media_type: r.get(2)?,
                        size: r.get(3)?,
                        sha256: r.get(4)?,
                        error: r.get(5)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
        }
        let reviewed = self
            .conn
            .prepare(
                "SELECT item_id, last_reviewed FROM item_activity
                 WHERE last_reviewed IS NOT NULL ORDER BY item_id",
            )?
            .query_map([], |r| {
                Ok(Reviewed {
                    item_id: r.get(0)?,
                    at: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Records {
            format: FORMAT.into(),
            version: VERSION,
            items,
            relations,
            attachments,
            feedback,
            captures,
            reviewed,
        })
    }

    /// Writes an **unencrypted** package to a file that must not exist.
    pub fn export_package(&self, destination: &Path) -> Result<usize> {
        if destination.symlink_metadata().is_ok() {
            return Err(Error::Backup("backup_exists"));
        }
        let parent = match destination.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        let temporary = parent.join(format!(".nolivo-{}.partial", uuid::Uuid::new_v4()));
        let written = self.write_package(&temporary).and_then(|count| {
            crate::backup::publish(&temporary, destination)?;
            Ok(count)
        });
        let _ = std::fs::remove_file(&temporary);
        written
    }

    fn write_package(&self, path: &Path) -> Result<usize> {
        // One read transaction: every part of the package is from the same moment.
        let snapshot = self.conn.unchecked_transaction()?;
        let records = self.records()?;
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default().large_file(false);
        // Files are copied in pieces, and stored as they are: most are compressed.
        let stored = options.compression_method(zip::CompressionMethod::Stored);
        for a in &records.attachments {
            zip.start_file(attachment_name(&a.id), stored)
                .map_err(|_| failed())?;
            self.copy_attachment(&a.id, &mut zip, &AtomicBool::new(false), &mut |_| {})?;
        }
        let mut add = |name: &str, bytes: &[u8]| -> Result<()> {
            zip.start_file(name, options).map_err(|_| failed())?;
            zip.write_all(bytes)?;
            Ok(())
        };
        add(
            RECORDS,
            &serde_json::to_vec_pretty(&records).map_err(|_| failed())?,
        )?;
        for c in &records.captures {
            for reading in [false, true] {
                add(
                    &page_name(&c.id, reading),
                    self.stored_page(&c.id, reading)?.as_bytes(),
                )?;
            }
            for r in c.resources.iter().filter(|r| !r.sha256.is_empty()) {
                add(
                    &resource_name(&c.id, r.seq),
                    &self.resource_data(&c.id, r.seq)?,
                )?;
            }
        }
        // For people and other tools; the import reads only the records.
        for item in records.items.iter().filter(|i| i.deleted_at.is_none()) {
            let day = item.event_date.as_deref().unwrap_or("undated");
            let name = format!("readable/{}/{day}-{}.md", item.item_type, item.id);
            let tags: String = item.tags.iter().map(|t| format!(" #{t}")).collect();
            let text = format!("# {}\n\n{}\n\n{}\n", item.title, item.body, tags.trim());
            add(&name, text.as_bytes())?;
        }
        zip.finish().map_err(|_| failed())?.sync_all()?;
        snapshot.finish()?;
        Ok(records.items.len())
    }

    /// Adds what is missing. `copy_conflicts` keeps the imported version of a
    /// conflicting entry as a second entry; otherwise it is left out. With
    /// `apply` false, nothing is changed and the summary says what would happen.
    pub(crate) fn merge(
        &mut self,
        records: &Records,
        source: &mut Source,
        copy_conflicts: bool,
        apply: bool,
    ) -> Result<ImportSummary> {
        validate(records)?;
        let existing: HashMap<String, String> = self
            .records()?
            .items
            .iter()
            .map(|i| (i.id.clone(), fingerprint(i)))
            .collect();
        let mut by_content: HashMap<String, String> = existing
            .iter()
            .map(|(id, print)| (print.clone(), id.clone()))
            .collect();

        let mut zip = match source {
            Source::Package(path) => Some(package(path)?),
            Source::Archive(_) => None,
        };
        let tx = self.conn.transaction()?;
        let mut summary = ImportSummary::default();
        // Package id -> id in this archive.
        let mut target: HashMap<&str, String> = HashMap::new();
        // Entries added by this import, and package file id -> id here.
        let mut added: HashSet<&str> = HashSet::new();
        let mut files: HashMap<&str, String> = HashMap::new();
        for item in &records.items {
            let print = fingerprint(item);
            let here = existing.get(&item.id);
            let id = if here == Some(&print) {
                summary.identical += 1;
                item.id.clone()
            } else if let Some(other) = by_content.get(&print) {
                summary.duplicates += 1;
                other.clone()
            } else {
                if here.is_some() {
                    summary.conflicts += 1;
                    if !copy_conflicts {
                        continue;
                    }
                } else {
                    summary.new += 1;
                }
                let id = match here {
                    Some(_) => uuid::Uuid::new_v4().to_string(),
                    None => item.id.clone(),
                };
                insert_item(&tx, &id, item)?;
                added.insert(&item.id);
                by_content.insert(print, id.clone());
                id
            };
            target.insert(&item.id, id);
        }

        for r in &records.relations {
            let (Some(a), Some(b)) = (target.get(r.source.as_str()), target.get(r.target.as_str()))
            else {
                continue;
            };
            if a == b {
                continue;
            }
            summary.relations += tx.execute(
                "INSERT OR IGNORE INTO relations (id, source_id, target_id, kind, created_at)
                 SELECT ?1, ?2, ?3, ?4, ?5 WHERE NOT EXISTS (
                     SELECT 1 FROM relations WHERE ?4 = 'related' AND kind = 'related'
                     AND source_id = ?3 AND target_id = ?2)",
                params![uuid::Uuid::new_v4().to_string(), a, b, r.kind, r.created_at],
            )?;
        }

        for a in &records.attachments {
            let Some(item_id) = target.get(a.item_id.as_str()) else {
                continue;
            };
            let present: Option<String> = tx
                .query_row(
                    "SELECT id FROM attachments
                     WHERE item_id = ?1 AND sha256 = ?2 AND name = ?3",
                    params![item_id, a.sha256, clean_name(&a.name)],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(here) = present {
                files.insert(&a.id, here);
                continue;
            }
            summary.attachments += 1;
            let taken: Option<i64> = tx
                .query_row("SELECT 1 FROM attachments WHERE id = ?1", [&a.id], |r| {
                    r.get(0)
                })
                .optional()?;
            let mut attachment = Attachment {
                id: match taken {
                    Some(_) => uuid::Uuid::new_v4().to_string(),
                    None => a.id.clone(),
                },
                item_id: item_id.clone(),
                media_type: String::new(),
                name: clean_name(&a.name),
                size: a.size,
                created_at: a.created_at,
            };
            // Read and checked even in a preview, so a bad file is found early.
            // A preview does not write it.
            let conn: &Connection = &tx;
            let mut take = |reader: &mut dyn Read| -> Result<()> {
                let cancel = AtomicBool::new(false);
                let sha = if apply {
                    crate::library::insert_stream(
                        conn,
                        &mut attachment,
                        reader,
                        &cancel,
                        &mut |_| {},
                    )?
                } else {
                    let (sha, size) = hash_of(reader, a.size as u64)?;
                    if size != a.size as u64 {
                        return Err(invalid());
                    }
                    sha
                };
                if sha == a.sha256 {
                    Ok(())
                } else {
                    Err(invalid())
                }
            };
            match (&mut zip, &*source) {
                (Some(zip), _) => {
                    let mut file = zip
                        .by_name(&attachment_name(&a.id))
                        .map_err(|_| invalid())?;
                    take(&mut file).map_err(|e| match e {
                        Error::Backup("file_error") | Error::Invalid("file_changed") => invalid(),
                        other => other,
                    })?;
                }
                (None, Source::Archive(db)) => db.read_attachment(&a.id, take)?,
                (None, Source::Package(_)) => return Err(invalid()),
            }
            files.insert(&a.id, attachment.id);
        }

        for item in records
            .items
            .iter()
            .filter(|i| added.contains(i.id.as_str()))
        {
            let (Some(library), Some(id)) = (&item.library, target.get(item.id.as_str())) else {
                continue;
            };
            let file = library
                .attachment_id
                .as_deref()
                .filter(|_| apply)
                .and_then(|f| files.get(f));
            tx.execute(
                "INSERT INTO library_meta (item_id, attachment_id, format, source_url, author)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, file, library.format, library.source_url, library.author],
            )?;
            search::index_item(&tx, id)?;
        }

        for c in &records.captures {
            let Some(item_id) = target.get(c.item_id.as_str()) else {
                continue;
            };
            let present: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM web_captures
                 WHERE item_id = ?1 AND captured_at = ?2 AND final_url = ?3)",
                params![item_id, c.captured_at, c.final_url],
                |r| r.get(0),
            )?;
            if present {
                continue;
            }
            let mut pages = Vec::new();
            for reading in [false, true] {
                pages.push(match (&mut zip, &*source) {
                    (Some(zip), _) => {
                        String::from_utf8(member(zip, &page_name(&c.id, reading), MAX_PAGE_MEMBER)?)
                            .map_err(|_| invalid())?
                    }
                    (None, Source::Archive(db)) => db.stored_page(&c.id, reading)?,
                    (None, Source::Package(_)) => return Err(invalid()),
                });
            }
            let taken: Option<i64> = tx
                .query_row("SELECT 1 FROM web_captures WHERE id = ?1", [&c.id], |r| {
                    r.get(0)
                })
                .optional()?;
            let id = match taken {
                Some(_) => uuid::Uuid::new_v4().to_string(),
                None => c.id.clone(),
            };
            tx.execute(
                "INSERT INTO web_captures (id, item_id, url, final_url, captured_at, status,
                     note, page_title, author, publisher, page_html, reader_html)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    id,
                    item_id,
                    c.url,
                    c.final_url,
                    c.captured_at,
                    c.status,
                    c.note,
                    c.title,
                    c.author,
                    c.publisher,
                    pages[0],
                    pages[1]
                ],
            )?;
            for r in &c.resources {
                let data = if r.sha256.is_empty() {
                    None
                } else {
                    let data = match (&mut zip, &*source) {
                        (Some(zip), _) => member(zip, &resource_name(&c.id, r.seq), r.size as u64)?,
                        (None, Source::Archive(db)) => db.resource_data(&c.id, r.seq)?,
                        (None, Source::Package(_)) => return Err(invalid()),
                    };
                    if data.len() as i64 != r.size || digest(&data) != r.sha256 {
                        return Err(invalid());
                    }
                    Some(data)
                };
                tx.execute(
                    "INSERT INTO web_resources
                         (capture_id, seq, url, media_type, size, sha256, error, data)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        id,
                        r.seq,
                        r.url,
                        r.media_type,
                        r.size,
                        r.sha256,
                        r.error,
                        data
                    ],
                )?;
            }
        }

        for f in &records.feedback {
            if let Some(id) = target.get(f.item_id.as_str()) {
                tx.execute(
                    "INSERT OR IGNORE INTO resurfacing_feedback
                         (item_id, snoozed_until, kind, decided_at, times)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, f.snoozed_until, f.kind, f.decided_at, f.times],
                )?;
            }
        }
        for r in &records.reviewed {
            if let Some(id) = target.get(r.item_id.as_str()) {
                tx.execute(
                    "INSERT OR IGNORE INTO item_activity (item_id, last_reviewed)
                     VALUES (?1, ?2)",
                    params![id, r.at],
                )?;
            }
        }
        if apply {
            tx.commit()?;
        }
        Ok(summary)
    }
}

/// The SHA-256 and length of what `reader` gives, up to one byte past `limit`.
fn hash_of(reader: &mut dyn Read, limit: u64) -> Result<(String, u64)> {
    let mut hash = sha2::Sha256::new();
    let size = std::io::copy(&mut reader.take(limit + 1), &mut hash).map_err(|_| invalid())?;
    let sha = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok((sha, size))
}

/// What makes two entries "the same": what the user wrote and said about it,
/// and for a library entry, its file.
fn fingerprint(item: &ExportItem) -> String {
    let mut tags: Vec<String> = item.tags.iter().map(|t| normalize(t.trim())).collect();
    tags.sort();
    serde_json::json!([
        item.item_type,
        item.title,
        item.body,
        item.event_date,
        item.event_precision,
        tags,
        item.library
            .as_ref()
            .map(|l| (&l.sha256, &l.source_url, &l.author))
    ])
    .to_string()
}

fn insert_item(conn: &Connection, id: &str, item: &ExportItem) -> Result<()> {
    conn.execute(
        "INSERT INTO items (id, item_type, title, body, created_at, modified_at,
                            event_date, event_precision, deleted_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            item.item_type,
            item.title,
            item.body,
            item.created_at,
            item.modified_at,
            item.event_date,
            item.event_precision.map(DatePrecision::as_str),
            item.deleted_at
        ],
    )?;
    crate::db::set_tags(conn, id, &item.tags)?;
    search::index_item(conn, id)
}

/// Reads the records of a package without trusting anything in it.
pub(crate) fn read_package(path: &Path) -> Result<Records> {
    let bytes = member(&mut package(path)?, RECORDS, MAX_RECORDS_BYTES)?;
    let records: Records = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    validate(&records)?;
    Ok(records)
}
