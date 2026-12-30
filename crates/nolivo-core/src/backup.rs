//! Backup and restore. Guarantees:
//!
//! - a backup never replaces an existing file, and is verified before it is
//!   given its final name;
//! - a chosen file is copied aside and fully validated before anything changes;
//! - the current archive is saved before it is replaced, and nothing that was
//!   in it is deleted if a step fails;
//! - a file swap that is interrupted is finished at the next start.

use crate::cipher::{self, Lock};
use crate::item::is_valid_date;
use crate::keys::{Envelope, Keys};
use crate::{Db, Error, Result, migrations, search};
use rusqlite::backup::{Backup, StepResult};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, ErrorCode, OpenFlags};
use serde::Serialize;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub(crate) const HEADER: &[u8; 16] = b"SQLite format 3\0";
/// An encrypted backup: this, the envelope length (u32, little endian), the
/// key envelope, then the SQLCipher database.
const MAGIC: &[u8; 8] = b"NOLIVOB1";
const MAX_ENVELOPE: usize = 16 * 1024;
/// Files SQLite keeps beside a database while it is in use.
pub(crate) const SIDECARS: [&str; 3] = ["-journal", "-wal", "-shm"];
/// A confirmed replacement waiting beside a damaged archive to take its name.
/// While this file exists, the restore is not finished.
const INCOMING: &str = ".incoming";
/// The `items` table as the unversioned P1 skeleton created it.
const P1_SCHEMA: &str = "CREATE TABLE items (
    id TEXT PRIMARY KEY, item_type TEXT NOT NULL DEFAULT 'journal', title TEXT NOT NULL,
    body TEXT NOT NULL, created_at INTEGER NOT NULL, modified_at INTEGER NOT NULL,
    deleted_at INTEGER)";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BackupInfo {
    pub entries: i64,
    pub trashed: i64,
    pub attachments: i64,
    /// Unix milliseconds of the newest change, if there are entries.
    pub latest_change: Option<i64>,
}

/// A validated private copy of a backup, ready to be restored.
/// The copy is removed when this value is dropped.
#[derive(Debug)]
pub struct StagedBackup {
    pub(crate) path: PathBuf,
    pub info: BackupInfo,
    /// How the staged copy, and so the restored archive, is opened.
    pub(crate) lock: Option<Lock>,
}

impl Drop for StagedBackup {
    fn drop(&mut self) {
        remove_database(&self.path);
    }
}

/// Removes a temporary database file when it goes out of scope.
struct Temporary(PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        remove_database(&self.0);
    }
}

pub(crate) fn remove_database(path: &Path) {
    let _ = fs::remove_file(path);
    for suffix in SIDECARS {
        let _ = fs::remove_file(sidecar(path, suffix));
    }
}

pub(crate) fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

/// Copies to a file that must not exist yet, and flushes it to disk.
pub(crate) fn copy_new(from: &Path, to: &Path) -> Result<()> {
    let mut source = File::open(from)?;
    let mut target = match OpenOptions::new().write(true).create_new(true).open(to) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            return Err(Error::Backup("backup_exists"));
        }
        Err(e) => return Err(e.into()),
    };
    let copied = io::copy(&mut source, &mut target)
        .and_then(|_| target.flush())
        .and_then(|_| target.sync_all());
    if let Err(e) = copied {
        // Safe to remove: `create_new` proved that this call made the file.
        drop(target);
        let _ = fs::remove_file(to);
        return Err(e.into());
    }
    Ok(())
}

/// Gives a finished temporary file its final name without replacing anything.
pub(crate) fn publish(temporary: &Path, destination: &Path) -> Result<()> {
    match fs::hard_link(temporary, destination) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(Error::Backup("backup_exists")),
        // FAT and exFAT drives, among others, have no hard links.
        Err(_) => publish_by_rename(temporary, destination),
    }
}

/// Claims the name with an empty file, then renames over that file only. An
/// interruption leaves an empty file or a complete one, never a partial one.
pub(crate) fn publish_by_rename(temporary: &Path, destination: &Path) -> Result<()> {
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
    {
        Ok(claim) => drop(claim),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            return Err(Error::Backup("backup_exists"));
        }
        Err(e) => return Err(e.into()),
    }
    if let Err(e) = fs::rename(temporary, destination) {
        let _ = fs::remove_file(destination);
        return Err(e.into());
    }
    Ok(())
}

/// Makes a new name in a directory durable. Only Unix allows opening one.
pub(crate) fn sync_directory(dir: &Path) {
    if cfg!(unix)
        && let Ok(dir) = File::open(dir)
    {
        let _ = dir.sync_all();
    }
}

pub(crate) fn open_existing(path: &Path, keys: Option<&Keys>) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags)?;
    cipher::configure(&conn, keys)?;
    // The file may come from anywhere: its schema gets no special powers.
    conn.execute_batch(
        "PRAGMA trusted_schema = OFF; PRAGMA cell_size_check = ON; PRAGMA foreign_keys = ON;",
    )?;
    Ok(conn)
}

/// Removes whitespace outside quoted text, so only layout is ignored.
fn without_layout(sql: &str) -> String {
    let mut quote = None;
    sql.chars()
        .filter(|&c| {
            match quote {
                Some(open) if c == open => quote = None,
                None if c == '\'' || c == '"' => quote = Some(c),
                _ => {}
            }
            quote.is_some() || !c.is_whitespace()
        })
        .collect()
}

/// Every schema object, ignoring layout.
fn schema_of(conn: &Connection) -> Result<Vec<(String, String, String)>> {
    let mut stmt = conn
        .prepare("SELECT type, name, COALESCE(sql, '') FROM sqlite_master ORDER BY type, name")?;
    let rows = stmt
        .query_map([], |r| {
            let sql: String = r.get(2)?;
            Ok((r.get(0)?, r.get(1)?, without_layout(&sql)))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

fn expected_schema(version: i64) -> Result<Vec<(String, String, String)>> {
    let conn = Connection::open_in_memory()?;
    if version == 0 {
        conn.execute_batch(P1_SCHEMA)?;
    } else {
        migrations::create_schema(&conn, version)?;
    }
    schema_of(&conn)
}

fn exists(conn: &Connection, sql: &str) -> Result<bool> {
    Ok(conn.query_row(&format!("SELECT EXISTS ({sql})"), [], |r| r.get(0))?)
}

const MAX_TIME_MS: i64 = 253_402_214_400_000;

/// Every value must have the type, encoding and range the app relies on.
/// SQLite itself accepts any type in any column.
fn check_values(conn: &Connection) -> Result<()> {
    for table in [
        "items",
        "tags",
        "item_tags",
        "relations",
        "resurfacing_feedback",
        "attachments",
        "attachment_data",
        "web_captures",
        "web_resources",
        "library_meta",
        "item_activity",
    ] {
        if !exists(
            conn,
            &format!("SELECT 1 FROM sqlite_master WHERE name = '{table}'"),
        )? {
            continue;
        }
        let names: Vec<String> = conn
            .prepare(&format!("SELECT * FROM {table}"))?
            .column_names()
            .iter()
            .map(|n| n.to_string())
            .collect();
        // Only the type of a file is looked at here, so that it is not loaded.
        let columns: Vec<String> = names
            .iter()
            .map(|n| match n.as_str() {
                "data" => "CASE typeof(data) WHEN 'blob' THEN x'' WHEN 'null' THEN NULL \
                           ELSE 0.5 END"
                    .to_string(),
                other => format!("\"{other}\""),
            })
            .collect();
        let mut stmt = conn.prepare(&format!("SELECT {} FROM {table}", columns.join(", ")))?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            for (i, name) in names.iter().enumerate() {
                let is_time = matches!(
                    name.as_str(),
                    "created_at"
                        | "modified_at"
                        | "deleted_at"
                        | "captured_at"
                        | "decided_at"
                        | "last_opened"
                        | "last_reviewed"
                );
                let is_date = matches!(name.as_str(), "event_date" | "snoozed_until");
                let valid = match row.get_ref(i)? {
                    ValueRef::Null => true,
                    ValueRef::Integer(t) => {
                        (is_time
                            || matches!(name.as_str(), "size" | "seq" | "times" | "open_count"))
                            && (0..=MAX_TIME_MS).contains(&t)
                    }
                    ValueRef::Blob(_) => {
                        matches!(table, "attachment_data" | "web_resources") && name == "data"
                    }
                    ValueRef::Text(bytes) => {
                        !is_time
                            && std::str::from_utf8(bytes)
                                .is_ok_and(|s| !is_date || is_valid_date(s))
                    }
                    _ => false,
                };
                if !valid {
                    return Err(Error::Backup("backup_damaged"));
                }
            }
        }
    }
    Ok(())
}

/// Rejects anything Nolivo could not have written. Returns the schema version.
pub(crate) fn validate(conn: &Connection) -> Result<i64> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > migrations::LATEST {
        return Err(Error::NewerSchema(version));
    }
    // A UTF-16 file cannot be copied into a UTF-8 archive.
    let encoding: String = conn.query_row("PRAGMA encoding", [], |r| r.get(0))?;
    // An extra trigger, view or table is not accepted.
    if encoding != "UTF-8" || version < 0 || schema_of(conn)? != expected_schema(version)? {
        return Err(Error::Backup("not_a_backup"));
    }

    let damaged = Err(Error::Backup("backup_damaged"));
    let verdict: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if verdict != "ok" || exists(conn, "SELECT 1 FROM pragma_foreign_key_check")? {
        return damaged;
    }
    check_values(conn)?;
    if version >= 2 && !crate::attachments::damaged(conn)?.is_empty() {
        return damaged;
    }
    if version >= 3 && crate::web::damaged(conn)? {
        return damaged;
    }
    if version >= 1
        && exists(
            conn,
            "SELECT 1 FROM items WHERE (event_date IS NULL) <> (event_precision IS NULL)",
        )?
    {
        return damaged;
    }
    Ok(version)
}

pub(crate) fn info(conn: &Connection) -> Result<BackupInfo> {
    // Older files have no attachment table yet.
    let has_attachments = exists(
        conn,
        "SELECT 1 FROM sqlite_master WHERE name = 'attachments'",
    )?;
    let attachments = if has_attachments {
        conn.query_row("SELECT count(*) FROM attachments", [], |r| r.get(0))?
    } else {
        0
    };
    Ok(conn.query_row(
        "SELECT count(*) FILTER (WHERE deleted_at IS NULL),
                count(*) FILTER (WHERE deleted_at IS NOT NULL),
                max(modified_at) FROM items",
        [],
        |r| {
            Ok(BackupInfo {
                entries: r.get(0)?,
                trashed: r.get(1)?,
                attachments,
                latest_change: r.get(2)?,
            })
        },
    )?)
}

fn is_busy(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
    )
}

pub(crate) fn is_corruption(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    )
}

/// Why the archive could not be opened at startup, as a code for the UI.
pub fn open_problem(error: &Error) -> &'static str {
    match error {
        Error::NewerSchema(_) => "newer_schema",
        Error::Backup("archive_damaged") => "archive_damaged",
        Error::Backup("archive_busy") => "archive_busy",
        Error::Backup("restore_pending") => "restore_pending",
        Error::Db(e) if is_busy(e) => "archive_busy",
        Error::Db(e) if is_corruption(e) => "archive_damaged",
        _ => "archive_unopened",
    }
}

/// True if `path` would be created inside `dir` or one of its subfolders.
pub fn is_inside(path: &Path, dir: &Path) -> bool {
    let parent = path.parent().and_then(|p| p.canonicalize().ok());
    match (parent, dir.canonicalize()) {
        (Some(parent), Ok(dir)) => parent.starts_with(dir),
        _ => false,
    }
}

/// SQLite reports an unreadable or malformed file in several ways.
fn as_damaged(error: Error) -> Error {
    match error {
        Error::Db(_) => Error::Backup("backup_damaged"),
        other => other,
    }
}

/// What a chosen file is, read from its first bytes.
enum Kind {
    /// An unencrypted database, as made by Nolivo 0.3 and earlier.
    Plain,
    Sealed {
        envelope: Envelope,
        offset: u64,
    },
}

fn kind_of(source: &Path) -> Result<Kind> {
    let unreadable = |e: io::Error| {
        Error::Backup(if e.kind() == io::ErrorKind::UnexpectedEof {
            "not_a_backup"
        } else {
            "backup_unreadable"
        })
    };
    let mut file = File::open(source).map_err(unreadable)?;
    let mut header = [0u8; 16];
    file.read_exact(&mut header).map_err(unreadable)?;
    if &header == HEADER {
        return Ok(Kind::Plain);
    }
    if !header.starts_with(MAGIC) {
        return Err(Error::Backup("not_a_backup"));
    }
    let length = u32::from_le_bytes(header[8..12].try_into().expect("four bytes")) as usize;
    if !(4..=MAX_ENVELOPE).contains(&length) {
        return Err(Error::Backup("backup_damaged"));
    }
    let mut envelope = header[12..].to_vec();
    envelope.resize(length, 0);
    file.read_exact(&mut envelope[4..])
        .map_err(|_| Error::Backup("backup_damaged"))?;
    let envelope = Envelope::parse(&envelope).map_err(|e| match e {
        Error::Backup("newer_format") => e,
        _ => Error::Backup("backup_damaged"),
    })?;
    Ok(Kind::Sealed {
        envelope,
        offset: 12 + length as u64,
    })
}

/// Writes `database` into a new file, preceded by the envelope.
pub(crate) fn write_sealed(database: &Path, envelope: &Envelope, to: &Path) -> Result<()> {
    let envelope = envelope.to_bytes()?;
    let mut source = File::open(database)?;
    let mut target = OpenOptions::new().write(true).create_new(true).open(to)?;
    target.write_all(MAGIC)?;
    target.write_all(&(envelope.len() as u32).to_le_bytes())?;
    target.write_all(&envelope)?;
    io::copy(&mut source, &mut target)?;
    target.sync_all()?;
    Ok(())
}

fn new_staged(staging_dir: &Path, lock: Option<Lock>) -> StagedBackup {
    StagedBackup {
        path: staging_dir.join(format!("{}.staged", uuid::Uuid::new_v4())),
        info: BackupInfo {
            entries: 0,
            trashed: 0,
            attachments: 0,
            latest_change: None,
        },
        lock,
    }
}

/// Copies an unencrypted backup into `staging_dir`, then validates and
/// upgrades the copy. The chosen file itself is only ever read.
pub fn stage_backup(source: &Path, staging_dir: &Path) -> Result<StagedBackup> {
    stage(source, staging_dir, None, None)
}

/// Like `stage_backup`, for any backup. `current` is how the archive being
/// restored over is locked: the staged copy is re-encrypted to match it.
/// Without it, the backup's own keys and envelope are adopted. `secret` is the
/// password or recovery key of a backup the current keys cannot open.
pub(crate) fn stage(
    source: &Path,
    staging_dir: &Path,
    current: Option<&Lock>,
    secret: Option<&str>,
) -> Result<StagedBackup> {
    if !fs::metadata(source).is_ok_and(|m| m.is_file()) {
        return Err(Error::Backup("backup_unreadable"));
    }
    // A journal or WAL means the file alone does not hold the whole database.
    for suffix in ["-journal", "-wal"] {
        if fs::metadata(sidecar(source, suffix)).is_ok_and(|m| m.len() > 0) {
            return Err(Error::Backup("backup_incomplete"));
        }
    }
    let kind = kind_of(source)?;
    fs::create_dir_all(staging_dir)?;
    match kind {
        Kind::Plain => {
            let mut plain = new_staged(staging_dir, None);
            copy_new(source, &plain.path)?;
            plain.info = prepare(&plain.path, None).map_err(as_damaged)?;
            let Some(lock) = current else {
                return Ok(plain);
            };
            let mut staged = new_staged(staging_dir, Some(lock.clone()));
            cipher::encrypt_copy(&plain.path, &staged.path, &lock.keys)?;
            staged.info = prepare(&staged.path, Some(&lock.keys)).map_err(as_damaged)?;
            Ok(staged)
        }
        Kind::Sealed { envelope, offset } => {
            let mut staged = new_staged(staging_dir, None);
            let mut from = File::open(source)?;
            io::Seek::seek(&mut from, io::SeekFrom::Start(offset))?;
            let mut to = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&staged.path)?;
            io::copy(&mut from, &mut to)?;
            to.sync_all()?;
            drop(to);

            // The current keys open backups of this archive without asking.
            let own = current
                .map(|lock| &lock.keys)
                .filter(|keys| cipher::opens(&staged.path, keys));
            let keys = match (own, secret) {
                (Some(keys), _) => keys.clone(),
                (None, Some(secret)) => envelope.with_secret(secret)?,
                (None, None) => return Err(Error::Backup("backup_needs_password")),
            };
            if !cipher::opens(&staged.path, &keys) {
                return Err(Error::Backup("backup_damaged"));
            }
            let lock = match current {
                Some(lock) => {
                    if own.is_none() {
                        cipher::rekey(&staged.path, &keys, &lock.keys)?;
                    }
                    lock.clone()
                }
                None => Lock { keys, envelope },
            };
            staged.info = prepare(&staged.path, Some(&lock.keys)).map_err(as_damaged)?;
            staged.lock = Some(lock);
            Ok(staged)
        }
    }
}

fn prepare(path: &Path, keys: Option<&Keys>) -> Result<BackupInfo> {
    let mut conn = open_existing(path, keys)?;
    let version = validate(&conn)?;
    conn.query_row("PRAGMA journal_mode = DELETE", [], |_| Ok(()))?;
    if version < migrations::LATEST {
        migrations::migrate(&mut conn, None)?;
    } else {
        // The search index is derived data: rebuild it rather than trust it.
        let tx = conn.transaction()?;
        search::rebuild_index(&tx)?;
        tx.commit()?;
    }
    validate(&conn)?;
    if keys.is_some() {
        cipher::verify(&conn)?;
    }
    info(&conn)
}

impl Db {
    /// Local date and time for file names.
    pub fn file_stamp(&self) -> Result<String> {
        Ok(self.conn.query_row(
            "SELECT strftime('%Y-%m-%d-%H%M%S', 'now', 'localtime')",
            [],
            |r| r.get(0),
        )?)
    }

    pub fn info(&self) -> Result<BackupInfo> {
        info(&self.conn)
    }

    /// Writes a verified copy of the archive to a file that must not exist.
    pub fn backup_to(&self, destination: &Path) -> Result<BackupInfo> {
        // Checked early for a clear message; `publish` enforces it.
        if destination.symlink_metadata().is_ok() {
            return Err(Error::Backup("backup_exists"));
        }
        let parent = match destination.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        let temporary = Temporary(parent.join(format!(".nolivo-{}.partial", uuid::Uuid::new_v4())));
        // VACUUM INTO takes a consistent snapshot of the whole database.
        self.conn
            .execute("VACUUM INTO ?1", [temporary.0.to_string_lossy()])
            .map_err(|_| Error::Backup("backup_failed"))?;
        let keys = self.lock.as_ref().map(|l| &l.keys);
        let written = open_existing(&temporary.0, keys)
            .and_then(|conn| {
                validate(&conn)?;
                info(&conn)
            })
            .map_err(|_| Error::Backup("backup_failed"))?;
        File::open(&temporary.0).and_then(|f| {
            // Windows cannot flush a read-only handle; SQLite already synced it.
            if cfg!(unix) { f.sync_all() } else { Ok(()) }
        })?;
        match &self.lock {
            Some(lock) => {
                let sealed =
                    Temporary(parent.join(format!(".nolivo-{}.partial", uuid::Uuid::new_v4())));
                write_sealed(&temporary.0, &lock.envelope, &sealed.0)
                    .map_err(|_| Error::Backup("backup_failed"))?;
                publish(&sealed.0, destination)?;
            }
            None => publish(&temporary.0, destination)?,
        }
        sync_directory(parent);
        Ok(written)
    }

    /// Replaces the whole content with the staged copy, in one transaction.
    fn load(&mut self, staged: &StagedBackup) -> Result<()> {
        let keys = staged.lock.as_ref().map(|l| &l.keys);
        let source = open_existing(&staged.path, keys)?;
        let copy = Backup::new(&source, &mut self.conn)?;
        // All pages in one step: an interruption rolls back to the old content.
        match copy.step(-1)? {
            StepResult::Done => Ok(()),
            _ => Err(Error::Backup("restore_failed")),
        }
    }

    /// Only SQLite saying the content is wrong counts. A lock or a failing
    /// disk is an error, never a reason to replace the file.
    fn is_damaged(&self) -> Result<bool> {
        let check = self
            .conn
            .query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0));
        match check {
            Ok(verdict) => Ok(verdict != "ok"),
            Err(e) if is_corruption(&e) => Ok(true),
            Err(e) if is_busy(&e) => Err(Error::Backup("archive_busy")),
            Err(e) => Err(e.into()),
        }
    }

    /// `open`, plus a consistency check so damage is found at startup.
    pub fn open_checked(path: &Path) -> Result<Self> {
        Self::open_checked_as(path, None)
    }

    pub(crate) fn open_checked_as(path: &Path, lock: Option<&Lock>) -> Result<Self> {
        finish_interrupted_restore(path)?;
        let db = Self::open_as(path, lock)?;
        if db.is_damaged()? {
            return Err(Error::Backup("archive_damaged"));
        }
        Ok(db)
    }
}

/// SQLite could not get at the file. That says nothing about its content.
fn is_unreadable(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(
            ErrorCode::CannotOpen
                | ErrorCode::PermissionDenied
                | ErrorCode::SystemIoFailure
                | ErrorCode::DiskFull
                | ErrorCode::ReadOnly
        )
    )
}

/// Restores `staged` over the archive at `db_path` and returns where the
/// previous archive was saved, if there was one.
///
/// `archive` is `None` when the current file could not be opened. On failure
/// the previous archive is left in place, except for `restore_pending`: the
/// replacement is then on disk and takes over at the next start.
pub fn restore_archive(
    archive: &mut Option<Db>,
    db_path: &Path,
    staged: StagedBackup,
    safety_dir: &Path,
) -> Result<Option<PathBuf>> {
    fs::create_dir_all(safety_dir).map_err(|_| Error::Backup("safety_backup_failed"))?;
    let lock = staged.lock.as_ref();
    if archive.is_none() {
        finish_interrupted_restore(db_path)?;
    }
    // It failed to open earlier. Look again before treating it as damaged.
    // Opening a missing file would create an empty archive, so skip that.
    if archive.is_none() && db_path.exists() {
        match Db::open_as(db_path, lock) {
            Ok(db) => *archive = Some(db),
            Err(Error::NewerSchema(v)) => return Err(Error::NewerSchema(v)),
            Err(Error::Db(e)) if is_busy(&e) => return Err(Error::Backup("archive_busy")),
            // A permission or disk problem is no reason to replace the file.
            Err(Error::Db(e)) if is_unreadable(&e) => {
                return Err(Error::Backup("archive_unreadable"));
            }
            Err(_) => {}
        }
    }
    if let Some(db) = archive.as_mut() {
        let stamp = db.file_stamp()?;
        let safety = safety_dir.join(format!(
            "before-restore-{stamp}-{}.nolivo-backup",
            uuid::Uuid::new_v4().simple()
        ));
        match db.backup_to(&safety) {
            Ok(_) => match db.load(&staged) {
                Ok(()) => return Ok(Some(safety)),
                // The copy does not read index pages, so it can succeed on a
                // file too damaged to be written over. Replace the file then.
                Err(_) if db.is_damaged()? => {}
                Err(_) => return Err(Error::Backup("restore_failed")),
            },
            // A healthy, busy or unreadable archive is not replaced.
            Err(_) if !db.is_damaged()? => return Err(Error::Backup("safety_backup_failed")),
            Err(_) => {}
        }
    }
    // Close the file before swapping it, and reopen whatever is there after.
    *archive = None;
    match replace_file(db_path, &staged, safety_dir, |from, to| {
        fs::rename(from, to)
    }) {
        Ok(kept) => {
            // The file has been replaced: this is not a restore that did not happen.
            let db = Db::open_as(db_path, lock).map_err(|_| Error::Backup("restore_pending"))?;
            *archive = Some(db);
            Ok(kept)
        }
        // The old file has lost its journal and must not be opened again.
        Err(e @ Error::Backup("restore_pending")) => Err(e),
        Err(e) => {
            // Never let a failure create an empty archive.
            if db_path.exists() {
                *archive = Db::open_as(db_path, lock).ok();
            }
            Err(e)
        }
    }
}

/// Windows refuses to rename over a file that another program has open, often
/// only for a moment (virus scanners, indexers, sync clients).
pub(crate) fn retrying(mut action: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let mut attempts = 0;
    loop {
        match action() {
            // ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION
            Err(e)
                if cfg!(windows)
                    && attempts < 20
                    && matches!(e.raw_os_error(), Some(5 | 32 | 33)) =>
            {
                attempts += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            other => return other,
        }
    }
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match retrying(|| fs::remove_file(path)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Gives the incoming file the archive's name. Safe to repeat.
pub(crate) fn swap_in(
    db_path: &Path,
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    // A journal of the old file must not be applied to the new one.
    for suffix in SIDECARS {
        remove_if_present(&sidecar(db_path, suffix))?;
    }
    let incoming = sidecar(db_path, INCOMING);
    retrying(|| rename(&incoming, db_path))?;
    if let Some(parent) = db_path.parent() {
        sync_directory(parent);
    }
    Ok(())
}

/// Completes a swap that a crash or power cut interrupted. The old files were
/// copied to the safety folder before the incoming file was put in place.
pub(crate) fn finish_interrupted_restore(db_path: &Path) -> Result<()> {
    if !sidecar(db_path, INCOMING).try_exists()? {
        return Ok(());
    }
    swap_in(db_path, |from, to| fs::rename(from, to)).map_err(|_| Error::Backup("restore_pending"))
}

/// For an archive too damaged to snapshot: keep its exact bytes, then swap files.
pub(crate) fn replace_file(
    db_path: &Path,
    staged: &StagedBackup,
    safety_dir: &Path,
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> Result<Option<PathBuf>> {
    let folder = safety_dir.join(format!("damaged-{}", uuid::Uuid::new_v4().simple()));
    let mut kept = Vec::new();
    let present: Vec<PathBuf> = std::iter::once(db_path.to_path_buf())
        .chain(SIDECARS.iter().map(|s| sidecar(db_path, s)))
        .filter(|p| p.exists())
        .collect();
    if !present.is_empty() {
        fs::create_dir_all(&folder).map_err(|_| Error::Backup("safety_backup_failed"))?;
        for original in present {
            let Some(name) = original.file_name() else {
                continue;
            };
            let copy = folder.join(name);
            copy_new(&original, &copy).map_err(|_| Error::Backup("safety_backup_failed"))?;
            kept.push((original, copy));
        }
        sync_directory(&folder);
        sync_directory(safety_dir);
    }

    // Same folder tree, so this is atomic. Nothing old has been touched yet.
    let incoming = sidecar(db_path, INCOMING);
    retrying(|| rename(&staged.path, &incoming)).map_err(|_| Error::Backup("restore_failed"))?;
    if let Some(parent) = db_path.parent() {
        sync_directory(parent);
    }

    if swap_in(db_path, &rename).is_err() {
        // Withdraw the replacement first, so a failed restore stays failed.
        if remove_if_present(&incoming).is_err() {
            return Err(Error::Backup("restore_pending"));
        }
        for (original, copy) in &kept {
            if !original.exists() {
                copy_new(copy, original).map_err(|_| Error::Backup("restore_failed"))?;
            }
        }
        return Err(Error::Backup("restore_failed"));
    }
    Ok((!kept.is_empty()).then_some(folder))
}

/// An unguessable value that ties a confirmation to what the user was shown.
pub fn new_token() -> String {
    uuid::Uuid::new_v4().to_string()
}
