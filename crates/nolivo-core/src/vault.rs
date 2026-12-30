//! The archive folder as a whole: which state it is in, and every step that
//! touches keys (first run, migration, unlock, lock, recovery, restore).
//!
//! Files in the folder:
//! - `nolivo.db`: the archive (SQLCipher);
//! - `nolivo.keys`, `nolivo.keys.bak`: the key envelope and its copy;
//! - `drafts.enc`: unsaved text;
//! - `safety-backups/`, `restore-staging/`.

use crate::backup::{self, HEADER, sidecar, stage, swap_in, sync_directory};
use crate::cipher::{self, Lock};
use crate::keys::{self, Cost, Envelope, Keys};
use crate::transfer::{self, Records, Source};
use crate::{BackupInfo, Db, Error, ImportSummary, Result, StagedBackup, migrations, open_problem};
use rusqlite::Connection;
use rusqlite::types::Value;
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

const DATABASE: &str = "nolivo.db";
const KEY_FILE: &str = "nolivo.keys";
const KEY_COPY: &str = "nolivo.keys.bak";
const DRAFTS: &str = "drafts.enc";
/// A migration in progress. Always safe to delete: the original is untouched.
const ENCRYPTING: &str = ".encrypting";
/// The unencrypted original, kept until the encrypted archive has been
/// unlocked and opened.
const ORIGINAL: &str = ".original";
/// Present when the user chose not to encrypt this archive. Without it, an
/// unencrypted database is one from an old version, to be asked about.
const PLAIN: &str = "nolivo.plain";
const PLAIN_DRAFTS: &str = "drafts.json";
/// A readable copy being made while encryption is turned off. Never kept.
const DECRYPTING: &str = ".decrypting";
const MAX_DRAFTS_BYTES: usize = 32 * 1024 * 1024;

pub type Drafts = BTreeMap<String, String>;

/// A temporary file that goes when the import is done or dropped.
struct Removed(PathBuf);

impl Drop for Removed {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

struct Import {
    records: Records,
    // Declared before the files it reads, so it is closed first.
    source: Source,
    _copy: Option<Removed>,
    _staged: Option<StagedBackup>,
}

/// A recovery key that was shown but not yet confirmed. Nothing is written yet.
struct Pending {
    recovery: Zeroizing<String>,
}

pub struct Vault {
    dir: PathBuf,
    cost: Cost,
    db: Option<Db>,
    /// Present while unlocked, even if the database itself cannot be opened.
    lock: Option<Lock>,
    /// Why opening failed with keys that are right.
    problem: Option<&'static str>,
    pending: Option<Pending>,
    staged: Option<(String, StagedBackup)>,
    importing: Option<(String, Import)>,
}

/// Writes `bytes` so that a crash leaves the old file or the new one.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let temporary = sidecar(path, ".new");
    let _ = fs::remove_file(&temporary);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    backup::retrying(|| fs::rename(&temporary, path))?;
    if let Some(parent) = path.parent() {
        sync_directory(parent);
    }
    Ok(())
}

/// The first bytes, or `None` for a missing or empty file.
fn header(path: &Path) -> Result<Option<[u8; 16]>> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if file.metadata()?.len() == 0 {
        return Ok(None);
    }
    let mut bytes = [0u8; 16];
    match file.read_exact(&mut bytes) {
        Ok(()) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(Some(bytes)),
        Err(e) => Err(e.into()),
    }
}

/// Every table of `original` must be present in `copy` with the same values.
/// Rows are read side by side, so large files are not held twice over. The
/// search index is left out when `index` is false (an upgrade may rebuild it).
fn same_content(original: &Connection, copy: &Connection, index: bool) -> Result<bool> {
    let tables: Vec<String> = original
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table'
             AND name NOT LIKE 'sqlite~_%' ESCAPE '~'
             AND name NOT LIKE 'items~_fts~_%' ESCAPE '~'",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for table in tables {
        if table == "items_fts" && !index {
            continue;
        }
        let columns: Vec<(String, String)> = original
            .prepare(&format!("PRAGMA table_info({table})"))?
            .query_map([], |r| Ok((r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let list: Vec<&str> = columns.iter().map(|c| c.0.as_str()).collect();
        let order: Vec<&str> = columns
            .iter()
            .filter(|c| !c.1.eq_ignore_ascii_case("BLOB"))
            .map(|c| c.0.as_str())
            .collect();
        let sql = format!(
            "SELECT {} FROM {table} ORDER BY {}",
            list.join(", "),
            order.join(", ")
        );
        let mut first = original.prepare(&sql)?;
        let mut second = copy.prepare(&sql)?;
        let mut first = first.query([])?;
        let mut second = second.query([])?;
        loop {
            match (first.next()?, second.next()?) {
                (None, None) => break,
                (Some(a), Some(b)) => {
                    for i in 0..list.len() {
                        if a.get::<_, Value>(i)? != b.get::<_, Value>(i)? {
                            return Ok(false);
                        }
                    }
                }
                _ => return Ok(false),
            }
        }
    }
    Ok(true)
}

impl Vault {
    pub fn new(dir: &Path) -> Self {
        Self::with_cost(dir, Cost::STANDARD)
    }

    /// Tests use a small derivation cost; the app always uses the standard one.
    pub fn with_cost(dir: &Path, cost: Cost) -> Self {
        Self {
            dir: dir.to_path_buf(),
            cost,
            db: None,
            lock: None,
            problem: None,
            pending: None,
            staged: None,
            importing: None,
        }
    }

    pub fn db_path(&self) -> PathBuf {
        self.dir.join(DATABASE)
    }
    fn safety_dir(&self) -> PathBuf {
        self.dir.join("safety-backups")
    }
    fn staging_dir(&self) -> PathBuf {
        self.dir.join("restore-staging")
    }

    /// Removes what an interrupted run may have left. Call once, holding the
    /// instance lock.
    pub fn tidy(&self) {
        let _ = fs::remove_dir_all(self.staging_dir());
        // A readable copy must never outlive the run that was making it.
        backup::remove_database(&sidecar(&self.db_path(), DECRYPTING));
        // Without an archive, this file marks a first run that was interrupted.
        if self.db_path().exists() {
            backup::remove_database(&sidecar(&self.db_path(), ENCRYPTING));
        }
    }

    pub fn db(&mut self) -> Option<&mut Db> {
        self.db.as_mut()
    }

    /// The keys, for the operating system's secret store only.
    pub fn keys(&self) -> Option<&Keys> {
        self.lock.as_ref().map(|l| &l.keys)
    }

    fn envelope(&self) -> Result<Option<Envelope>> {
        let primary = self.dir.join(KEY_FILE);
        let copy = self.dir.join(KEY_COPY);
        let read = |path: &Path| -> Result<Option<Envelope>> {
            match fs::read(path) {
                Ok(bytes) => Envelope::parse(&bytes).map(Some),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
        };
        match read(&primary) {
            Ok(Some(envelope)) => Ok(Some(envelope)),
            Err(e @ Error::Backup("newer_format")) => Err(e),
            first => match read(&copy) {
                Ok(Some(envelope)) => {
                    write_atomic(&primary, &envelope.to_bytes()?)?;
                    Ok(Some(envelope))
                }
                Ok(None) => first,
                Err(e) => Err(e),
            },
        }
    }

    /// The new envelope must open with what made it before anything is replaced.
    fn write_envelope(&self, envelope: &Envelope) -> Result<()> {
        let bytes = envelope.to_bytes()?;
        if Envelope::parse(&bytes)? != *envelope {
            return Err(Error::Backup("keys_damaged"));
        }
        write_atomic(&self.dir.join(KEY_FILE), &bytes)?;
        // The change has happened. If the copy cannot follow, a stale one must
        // not stay behind to bring the old secrets back.
        let copy = self.dir.join(KEY_COPY);
        if write_atomic(&copy, &bytes).is_err() {
            let _ = fs::remove_file(copy);
        }
        Ok(())
    }

    /// One of: `ready`, `new`, `plaintext`, `locked`, or why nothing can be
    /// opened (`keys_missing`, `keys_damaged`, `archive_missing`,
    /// `archive_damaged`, `archive_unopened`, `archive_busy`, `newer_schema`,
    /// `restore_pending`).
    pub fn status(&mut self) -> &'static str {
        if self.db.is_some() {
            return "ready";
        }
        if let Some(problem) = self.problem {
            return problem;
        }
        match self.detect() {
            // Nothing to unlock: an archive the user keeps unencrypted.
            Ok("plaintext") if self.chose_plain() => match self.open_plain() {
                Ok(()) => "ready",
                Err(e) => open_problem(&e),
            },
            Ok(state) => state,
            Err(e) => open_problem(&e),
        }
    }

    /// Whether the open archive is encrypted.
    pub fn encrypted(&self) -> bool {
        self.lock.is_some()
    }

    fn chose_plain(&self) -> bool {
        self.dir.join(PLAIN).exists()
    }

    fn open_plain(&mut self) -> Result<()> {
        let db = Db::open_checked_as(&self.db_path(), None)?;
        self.db = Some(db);
        // Left by a change that stopped after the archive was replaced.
        for name in [KEY_FILE, KEY_COPY, DRAFTS] {
            let _ = fs::remove_file(self.dir.join(name));
        }
        Ok(())
    }

    fn mark_plain(&self) -> Result<()> {
        write_atomic(&self.dir.join(PLAIN), b"unencrypted by choice\n")
    }

    fn detect(&self) -> Result<&'static str> {
        backup::finish_interrupted_restore(&self.db_path())?;
        let head = header(&self.db_path())?;
        if head.as_ref() == Some(HEADER) {
            return Ok("plaintext");
        }
        // A first run that stopped half way: nothing was ever stored.
        if !self.db_path().exists() && sidecar(&self.db_path(), ENCRYPTING).exists() {
            return Ok("new");
        }
        Ok(match (head, self.envelope()) {
            (_, Err(Error::Backup("newer_format"))) => "newer_schema",
            (Some(_), Ok(Some(_))) => "locked",
            (Some(_), Ok(None)) => "keys_missing",
            (Some(_), Err(Error::Backup("keys_damaged"))) => "keys_damaged",
            (None, Ok(Some(_)) | Err(Error::Backup("keys_damaged"))) => "archive_missing",
            (None, Ok(None)) if self.chose_plain() => "archive_missing",
            (None, Ok(None)) => "new",
            (_, Err(e)) => return Err(e),
        })
    }

    // ----- first run and migration -----

    /// Returns a new recovery key to show. Nothing is written until
    /// `setup_confirm`.
    pub fn setup_begin(&mut self) -> Result<Zeroizing<String>> {
        if !self.can_encrypt() {
            return Err(Error::Invalid("not_allowed_now"));
        }
        let recovery = keys::new_recovery_key()?;
        self.pending = Some(Pending {
            recovery: recovery.clone(),
        });
        Ok(recovery)
    }

    fn can_encrypt(&mut self) -> bool {
        match self.status() {
            "new" | "plaintext" => true,
            "ready" => self.lock.is_none(),
            _ => false,
        }
    }

    /// Starts, or keeps, an archive without encryption: the user's explicit
    /// choice. Anyone who can read the files can then read the archive.
    pub fn setup_plain(&mut self) -> Result<()> {
        match self.status() {
            "new" => {
                fs::create_dir_all(&self.dir)?;
                let db_path = self.db_path();
                // Under another name first, so stopping half way is recognisable.
                let temporary = sidecar(&db_path, ENCRYPTING);
                backup::remove_database(&temporary);
                drop(Db::open_as(&temporary, None)?);
                self.mark_plain()?;
                backup::retrying(|| fs::rename(&temporary, &db_path))?;
                sync_directory(&self.dir);
            }
            "plaintext" => self.mark_plain()?,
            _ => return Err(Error::Invalid("not_allowed_now")),
        }
        self.pending = None;
        self.open_plain()
    }

    /// The last group of the pending recovery key proves it was written down.
    fn confirmed(&self, last_group: &str) -> Result<Zeroizing<String>> {
        let pending = self
            .pending
            .as_ref()
            .ok_or(Error::Invalid("not_allowed_now"))?;
        let expected = pending.recovery.rsplit('-').next().unwrap_or_default();
        if !keys::same_recovery(expected, last_group) {
            return Err(Error::Invalid("recovery_not_confirmed"));
        }
        Ok(pending.recovery.clone())
    }

    /// Creates the encrypted archive, converting an unencrypted one if there is
    /// one, and leaves it open.
    pub fn setup_confirm(&mut self, password: &str, last_group: &str) -> Result<()> {
        if !self.can_encrypt() {
            return Err(Error::Invalid("not_allowed_now"));
        }
        let state = if self.db_path().exists() {
            "plaintext"
        } else {
            "new"
        };
        let recovery = self.confirmed(last_group)?;
        keys::check_new_password(password)?;
        fs::create_dir_all(&self.dir)?;
        let keys = Keys::generate()?;
        let envelope = Envelope::create(&keys, password, &recovery, self.cost)?;
        let lock = Lock { keys, envelope };
        // Unsaved text of an unencrypted archive moves into the encrypted file.
        let drafts = if self.db.is_some() {
            self.drafts()?
        } else {
            Drafts::new()
        };
        if state == "plaintext" {
            self.db = None;
            self.migrate(&lock)?;
        } else {
            self.create(&lock)?;
        }
        self.pending = None;
        // Unlock the way the user will: from the key file on disk.
        let envelope = self.stored_envelope()?;
        let keys = envelope.with_password(password)?;
        self.open_with(Lock { keys, envelope })?;
        for (name, value) in &drafts {
            self.set_draft(name, Some(value))?;
        }
        Ok(())
    }

    /// Turns encryption off: writes a readable copy of the archive, checks it
    /// value by value, and puts it in place. An encrypted safety copy of the
    /// archive as it was is kept, and nothing readable is left beside it.
    pub fn decrypt(&mut self, password: &str) -> Result<()> {
        let keys = self.check_password(password)?;
        let lock = self.lock.clone().ok_or(Error::Invalid("not_allowed_now"))?;
        let drafts = self.drafts()?;
        let safety = self.safety_dir();
        fs::create_dir_all(&safety).map_err(|_| Error::Backup("safety_backup_failed"))?;
        let saved = safety.join(format!(
            "before-decryption-{}.nolivo-backup",
            uuid::Uuid::new_v4().simple()
        ));
        self.db
            .as_ref()
            .ok_or(Error::Invalid("archive_unavailable"))?
            .backup_to(&saved)
            .map_err(|_| Error::Backup("safety_backup_failed"))?;
        self.db = None;

        let db_path = self.db_path();
        let readable = sidecar(&db_path, DECRYPTING);
        backup::remove_database(&readable);
        let replaced = self.replace_with_readable(&readable, &keys);
        backup::remove_database(&readable);
        if let Err(e) = replaced {
            if e.code() != "restore_pending" {
                // Still encrypted: carry on as before.
                let _ = fs::remove_file(self.dir.join(PLAIN));
                self.open_with(lock)?;
            } else {
                self.lock = None;
                self.problem = Some("restore_pending");
            }
            return Err(e);
        }
        self.lock = None;
        if !drafts.is_empty() {
            let text = serde_json::to_vec(&drafts).map_err(|_| Error::Backup("file_error"))?;
            write_atomic(&self.dir.join(PLAIN_DRAFTS), &text)?;
        }
        self.open_plain()
    }

    fn replace_with_readable(&self, readable: &Path, keys: &Keys) -> Result<()> {
        let db_path = self.db_path();
        cipher::decrypt_copy(&db_path, readable, keys)?;
        let original = backup::open_existing(&db_path, Some(keys))?;
        let copy = backup::open_existing(readable, None)?;
        backup::validate(&copy)?;
        if !same_content(&original, &copy, true)? {
            return Err(Error::Backup("migration_failed"));
        }
        drop(copy);
        drop(original);
        File::options().write(true).open(readable)?.sync_all()?;
        // Before the swap: if it is interrupted, the next start must know that
        // the readable archive was asked for.
        self.mark_plain()?;
        backup::retrying(|| fs::rename(readable, sidecar(&db_path, ".incoming")))?;
        sync_directory(&self.dir);
        swap_in(&db_path, |from, to| fs::rename(from, to))
            .map_err(|_| Error::Backup("restore_pending"))
    }

    /// Makes the empty archive under another name, so that stopping half way
    /// is recognisable. It never exists without its envelope.
    fn create(&self, lock: &Lock) -> Result<()> {
        let db_path = self.db_path();
        let temporary = sidecar(&db_path, ENCRYPTING);
        backup::remove_database(&temporary);
        drop(Db::open_as(&temporary, Some(lock))?);
        self.write_envelope(&lock.envelope)?;
        backup::retrying(|| fs::rename(&temporary, &db_path))?;
        sync_directory(&self.dir);
        Ok(())
    }

    /// Converts the unencrypted archive. The original is replaced only after an
    /// encrypted copy, and an encrypted safety backup of it, are verified.
    fn migrate(&self, lock: &Lock) -> Result<()> {
        let db_path = self.db_path();
        let encrypting = sidecar(&db_path, ENCRYPTING);
        backup::remove_database(&encrypting);
        let result = self.convert(&db_path, &encrypting, lock);
        if result.is_err() {
            backup::remove_database(&encrypting);
        }
        result
    }

    fn convert(&self, db_path: &Path, encrypting: &Path, lock: &Lock) -> Result<()> {
        let original = backup::open_existing(db_path, None)?;
        let damaged = |e: Error| match e {
            Error::Db(e) if backup::is_corruption(&e) => Error::Backup("archive_damaged"),
            Error::Backup("backup_damaged" | "not_a_backup") => Error::Backup("archive_damaged"),
            other => other,
        };
        backup::validate(&original).map_err(damaged)?;
        cipher::encrypt_copy(db_path, encrypting, &lock.keys).map_err(damaged)?;

        // Checked before upgrading too, so an upgrade cannot hide a bad copy.
        let mut copy = backup::open_existing(encrypting, Some(&lock.keys))?;
        if !same_content(&original, &copy, true)? {
            return Err(Error::Backup("migration_failed"));
        }
        migrations::migrate(&mut copy, None)?;
        backup::validate(&copy)?;
        cipher::verify(&copy)?;
        if !same_content(&original, &copy, false)? {
            return Err(Error::Backup("migration_failed"));
        }
        drop(copy);
        drop(original);
        File::options().write(true).open(encrypting)?.sync_all()?;

        let safety = self.safety_dir();
        fs::create_dir_all(&safety).map_err(|_| Error::Backup("safety_backup_failed"))?;
        let saved = safety.join(format!(
            "before-encryption-{}.nolivo-backup",
            uuid::Uuid::new_v4().simple()
        ));
        backup::write_sealed(encrypting, &lock.envelope, &saved)
            .map_err(|_| Error::Backup("safety_backup_failed"))?;
        sync_directory(&safety);

        // Keep the original until the new archive has proved usable.
        let original = sidecar(db_path, ORIGINAL);
        if original.exists() {
            // From an earlier attempt that never replaced the archive.
            fs::remove_file(&original)?;
        }
        backup::copy_new(db_path, &original)?;
        self.write_envelope(&lock.envelope)?;
        // From here an interruption is finished at the next start.
        backup::retrying(|| fs::rename(encrypting, sidecar(db_path, ".incoming")))?;
        sync_directory(&self.dir);
        swap_in(db_path, |from, to| fs::rename(from, to))
            .map_err(|_| Error::Backup("restore_pending"))
    }

    // ----- unlock and lock -----

    fn open_with(&mut self, lock: Lock) -> Result<()> {
        let path = self.db_path();
        self.lock = Some(lock);
        self.problem = None;
        let opened = match header(&path) {
            // Only a brand new archive may be created here (see `unlock`).
            Ok(_) => Db::open_checked_as(&path, self.lock.as_ref()),
            Err(e) => Err(e),
        };
        match opened {
            Ok(db) => {
                self.db = Some(db);
                // Unlocking and opening worked, so the original can go.
                backup::remove_database(&sidecar(&path, ORIGINAL));
                // Encrypted now, whatever was chosen before.
                for name in [PLAIN, PLAIN_DRAFTS] {
                    let _ = fs::remove_file(self.dir.join(name));
                }
                Ok(())
            }
            Err(e) => {
                let problem = open_problem(&e);
                self.problem = Some(problem);
                Err(Error::Backup(problem))
            }
        }
    }

    fn stored_envelope(&self) -> Result<Envelope> {
        self.envelope()?.ok_or(Error::Backup("keys_missing"))
    }

    fn require_locked(&mut self) -> Result<Envelope> {
        match self.status() {
            "locked" => self.stored_envelope(),
            _ => Err(Error::Invalid("not_allowed_now")),
        }
    }

    pub fn unlock(&mut self, password: &str) -> Result<()> {
        let envelope = self.require_locked()?;
        let keys = envelope.with_password(password)?;
        self.open_with(Lock { keys, envelope })
    }

    /// With keys remembered by the operating system.
    pub fn unlock_with_keys(&mut self, keys: Keys) -> Result<()> {
        let envelope = self.require_locked()?;
        if !cipher::opens(&self.db_path(), &keys) {
            return Err(Error::Invalid("wrong_password"));
        }
        self.open_with(Lock { keys, envelope })
    }

    /// For a forgotten password: the recovery key sets a new one.
    pub fn recover(&mut self, recovery: &str, new_password: &str) -> Result<()> {
        keys::check_new_password(new_password)?;
        let envelope = self.require_locked()?;
        let keys = envelope.with_recovery(recovery)?;
        let envelope = envelope.change_password(&keys, new_password)?;
        self.write_envelope(&envelope)?;
        self.open_with(Lock { keys, envelope })
    }

    pub fn lock(&mut self) {
        self.db = None;
        self.lock = None;
        self.problem = None;
        self.pending = None;
        self.staged = None;
        self.importing = None;
        let _ = fs::remove_dir_all(self.staging_dir());
    }

    // ----- changing secrets -----

    fn replace_envelope(&mut self, envelope: Envelope) -> Result<()> {
        self.write_envelope(&envelope)?;
        if let Some(lock) = &mut self.lock {
            lock.envelope = envelope;
        }
        if let Some(db) = &mut self.db {
            db.lock = self.lock.clone();
        }
        Ok(())
    }

    /// Proves the person at the keyboard knows the password.
    fn check_password(&self, password: &str) -> Result<Keys> {
        if self.db.is_none() {
            return Err(Error::Invalid("not_allowed_now"));
        }
        self.stored_envelope()?.with_password(password)
    }

    pub fn change_password(&mut self, current: &str, new: &str) -> Result<()> {
        keys::check_new_password(new)?;
        let keys = self.check_password(current)?;
        let envelope = self.stored_envelope()?.change_password(&keys, new)?;
        self.replace_envelope(envelope)
    }

    pub fn recovery_begin(&mut self, password: &str) -> Result<Zeroizing<String>> {
        self.check_password(password)?;
        let recovery = keys::new_recovery_key()?;
        self.pending = Some(Pending {
            recovery: recovery.clone(),
        });
        Ok(recovery)
    }

    pub fn recovery_confirm(&mut self, last_group: &str) -> Result<()> {
        let recovery = self.confirmed(last_group)?;
        let keys = self
            .lock
            .as_ref()
            .ok_or(Error::Invalid("not_allowed_now"))?;
        let envelope = self
            .stored_envelope()?
            .change_recovery(&keys.keys, &recovery)?;
        self.pending = None;
        self.replace_envelope(envelope)
    }

    // ----- backup and restore -----

    pub fn backup(&mut self, destination: &Path) -> Result<BackupInfo> {
        let db = self
            .db
            .as_ref()
            .ok_or(Error::Invalid("archive_unavailable"))?;
        db.backup_to(destination)
    }

    /// Whether a restore can be offered in the current state.
    fn check_restorable(&mut self) -> Result<()> {
        match self.status() {
            "ready" | "new" | "keys_missing" | "keys_damaged" => Ok(()),
            "archive_damaged" | "archive_unopened" => Ok(()),
            "archive_missing" => Ok(()),
            "locked" | "plaintext" => Err(Error::Invalid("not_allowed_now")),
            "newer_schema" => Err(Error::Invalid("newer_schema")),
            "archive_busy" => Err(Error::Invalid("archive_busy")),
            _ => Err(Error::Invalid("not_allowed_now")),
        }
    }

    /// Copies and validates a backup. Nothing is changed. Returns a token for
    /// `restore`, what the backup holds and what the archive holds now.
    pub fn stage_restore(
        &mut self,
        source: &Path,
        secret: Option<&str>,
    ) -> Result<(String, BackupInfo, Option<BackupInfo>)> {
        self.staged = None;
        self.check_restorable()?;
        let unencrypted = self.db.is_some() && self.lock.is_none();
        if unencrypted && header(source).ok().flatten().as_ref() != Some(HEADER) {
            // Loading it would need keys this archive does not have.
            return Err(Error::Backup("backup_is_encrypted"));
        }
        let staged = stage(source, &self.staging_dir(), self.lock.as_ref(), secret)?;
        // Without any keys, an unencrypted backup would be restored unencrypted.
        if staged.lock.is_none() && !unencrypted {
            return Err(Error::Backup("backup_needs_setup"));
        }
        let token = crate::new_token();
        let info = staged.info.clone();
        let current = self.db.as_ref().and_then(|db| db.info().ok());
        self.staged = Some((token.clone(), staged));
        Ok((token, info, current))
    }

    pub fn cancel_restore(&mut self) {
        self.staged = None;
    }

    /// Replaces the archive with the staged backup and returns where the
    /// previous one was saved.
    pub fn restore(&mut self, token: &str) -> Result<Option<PathBuf>> {
        let staged = match self.staged.take() {
            Some((expected, staged)) if expected == token => staged,
            _ => return Err(Error::Invalid("no_pending_restore")),
        };
        self.check_restorable()?;
        let lock = staged.lock.clone();
        let unencrypted = self.db.is_some() && self.lock.is_none();
        if lock.is_none() && !unencrypted {
            return Err(Error::Invalid("not_allowed_now"));
        }
        fs::create_dir_all(&self.dir)?;

        // With no usable keys, the backup's envelope takes over. The old key
        // files are kept, and put back if the restore does not happen.
        let adopting = self.lock.is_none() && lock.is_some();
        let previous = [KEY_FILE, KEY_COPY].map(|name| fs::read(self.dir.join(name)).ok());
        if adopting {
            if previous.iter().any(Option::is_some) {
                let folder = self
                    .safety_dir()
                    .join(format!("keys-{}", uuid::Uuid::new_v4().simple()));
                fs::create_dir_all(&folder).map_err(|_| Error::Backup("safety_backup_failed"))?;
                for (name, bytes) in [KEY_FILE, KEY_COPY].into_iter().zip(&previous) {
                    if let Some(bytes) = bytes {
                        write_atomic(&folder.join(name), bytes)
                            .map_err(|_| Error::Backup("safety_backup_failed"))?;
                    }
                }
            }
            if let Some(lock) = &lock {
                self.write_envelope(&lock.envelope)?;
            }
        }

        let (db_path, safety) = (self.db_path(), self.safety_dir());
        // A migration's original must not be deleted on behalf of the archive
        // that replaces this one.
        let original = sidecar(&db_path, ORIGINAL);
        if original.exists() {
            fs::create_dir_all(&safety).map_err(|_| Error::Backup("safety_backup_failed"))?;
            let kept = safety.join(format!("original-{}.db", uuid::Uuid::new_v4().simple()));
            fs::rename(original, kept).map_err(|_| Error::Backup("safety_backup_failed"))?;
        }
        let restored = backup::restore_archive(&mut self.db, &db_path, staged, &safety);
        match restored {
            Ok(kept) => {
                self.lock = lock;
                self.problem = None;
                Ok(kept)
            }
            Err(e) => {
                if adopting && e.code() != "restore_pending" {
                    for (name, bytes) in [KEY_FILE, KEY_COPY].into_iter().zip(previous) {
                        let path = self.dir.join(name);
                        match bytes {
                            Some(bytes) => write_atomic(&path, &bytes)?,
                            None => fs::remove_file(path)?,
                        }
                    }
                }
                if self.db.is_none() && self.lock.is_some() {
                    self.problem = Some(match e.code() {
                        "restore_pending" => "restore_pending",
                        _ => "archive_unopened",
                    });
                }
                Err(e)
            }
        }
    }

    // ----- export and import -----

    /// Writes everything **unencrypted**. Only on the user's explicit request.
    pub fn export_package(&mut self, destination: &Path) -> Result<usize> {
        let db = self
            .db
            .as_ref()
            .ok_or(Error::Invalid("archive_unavailable"))?;
        db.export_package(destination)
    }

    /// Reads an export package or a backup and says what merging it would do.
    /// Nothing is changed.
    pub fn stage_import(
        &mut self,
        source: &Path,
        secret: Option<&str>,
    ) -> Result<(String, ImportSummary)> {
        self.importing = None;
        if self.db.is_none() {
            return Err(Error::Invalid("archive_unavailable"));
        }
        let mut head = [0u8; 4];
        File::open(source)
            .and_then(|mut f| f.read_exact(&mut head))
            .map_err(|_| Error::Backup("backup_unreadable"))?;
        let mut import = if head.starts_with(b"PK") {
            // Our own copy, so what was checked is what gets imported.
            fs::create_dir_all(self.staging_dir())?;
            let copy = Removed(
                self.staging_dir()
                    .join(format!("{}.import", uuid::Uuid::new_v4())),
            );
            backup::copy_new(source, &copy.0)?;
            Import {
                records: transfer::read_package(&copy.0)?,
                source: Source::Package(copy.0.clone()),
                _copy: Some(copy),
                _staged: None,
            }
        } else {
            let staged = stage(source, &self.staging_dir(), self.lock.as_ref(), secret)?;
            let db = Db::open_as(&staged.path, staged.lock.as_ref())?;
            Import {
                records: db.records()?,
                source: Source::Archive(Box::new(db)),
                _copy: None,
                _staged: Some(staged),
            }
        };
        let db = self
            .db
            .as_mut()
            .ok_or(Error::Invalid("archive_unavailable"))?;
        let summary = db.merge(&import.records, &mut import.source, true, false)?;
        let token = crate::new_token();
        self.importing = Some((token.clone(), import));
        Ok((token, summary))
    }

    pub fn cancel_import(&mut self) {
        self.importing = None;
    }

    /// Merges what was staged, after saving a copy of the archive as it is.
    pub fn import(&mut self, token: &str, copy_conflicts: bool) -> Result<ImportSummary> {
        let mut import = match self.importing.take() {
            Some((expected, import)) if expected == token => import,
            _ => return Err(Error::Invalid("no_pending_restore")),
        };
        let safety = self.safety_dir();
        let db = self
            .db
            .as_mut()
            .ok_or(Error::Invalid("archive_unavailable"))?;
        fs::create_dir_all(&safety).map_err(|_| Error::Backup("safety_backup_failed"))?;
        let name = format!(
            "before-import-{}.nolivo-backup",
            uuid::Uuid::new_v4().simple()
        );
        db.backup_to(&safety.join(name))
            .map_err(|_| Error::Backup("safety_backup_failed"))?;
        db.merge(&import.records, &mut import.source, copy_conflicts, true)
    }

    /// Moves an archive that cannot be used into the safety folder, so that the
    /// app can start again. Nothing is deleted.
    pub fn set_aside(&mut self) -> Result<PathBuf> {
        let state = self.status();
        let unreadable_plain = self.chose_plain() && state.starts_with("archive_");
        if !unreadable_plain
            && !matches!(
                state,
                "plaintext"
                    | "locked"
                    | "keys_missing"
                    | "keys_damaged"
                    | "archive_damaged"
                    | "archive_missing"
            )
        {
            return Err(Error::Invalid("not_allowed_now"));
        }
        let folder = self
            .safety_dir()
            .join(format!("set-aside-{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&folder)?;
        let db_path = self.db_path();
        self.lock();
        let mut files = vec![db_path.clone()];
        files.extend(backup::SIDECARS.iter().map(|s| sidecar(&db_path, s)));
        // Everything that belongs to this archive leaves with it.
        files.extend([ORIGINAL, ".incoming", ENCRYPTING].map(|s| sidecar(&db_path, s)));
        // Keys last: if this stops half way, the archive is still explainable.
        files.extend(
            [KEY_FILE, KEY_COPY, DRAFTS, PLAIN, PLAIN_DRAFTS].map(|name| self.dir.join(name)),
        );
        for file in files {
            if let Some(name) = file.file_name()
                && file.exists()
            {
                backup::retrying(|| fs::rename(&file, folder.join(name)))?;
            }
        }
        sync_directory(&folder);
        sync_directory(&self.dir);
        Ok(folder)
    }

    // ----- unencrypted files left from before -----

    /// Unencrypted databases still in the folder: copies made by Nolivo 0.3 and
    /// earlier. The app never removes them on its own.
    pub fn plaintext_files(&self) -> Vec<PathBuf> {
        if self.db.is_some() && self.lock.is_none() {
            return Vec::new();
        }
        fn walk(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
            let Ok(entries) = fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                match entry.file_type() {
                    // Other profiles keep their own files to themselves.
                    Ok(kind)
                        if kind.is_dir()
                            && depth < 3
                            && !(depth == 0 && entry.file_name() == crate::profiles::FOLDER) =>
                    {
                        walk(&path, depth + 1, found)
                    }
                    Ok(kind)
                        if kind.is_file()
                            && header(&path).ok().flatten().as_ref() == Some(HEADER) =>
                    {
                        found.push(path);
                    }
                    _ => {}
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.dir, 0, &mut found);
        // The archive itself is converted, never deleted from here.
        found.retain(|p| *p != self.db_path());
        // A migration's original is removed by the next successful unlock.
        found.sort();
        found
    }

    /// Deletes those files and their journals. Returns how many could not be.
    pub fn delete_plaintext_files(&mut self) -> Result<usize> {
        if self.db.is_none() {
            return Err(Error::Invalid("not_allowed_now"));
        }
        let mut failed = 0;
        for path in self.plaintext_files() {
            for suffix in backup::SIDECARS {
                let _ = fs::remove_file(sidecar(&path, suffix));
            }
            if fs::remove_file(&path).is_err() {
                failed += 1;
            }
        }
        Ok(failed)
    }

    // ----- unsaved text -----

    pub fn drafts(&self) -> Result<Drafts> {
        if self.db.is_some() && self.lock.is_none() {
            return match fs::read(self.dir.join(PLAIN_DRAFTS)) {
                Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Drafts::new()),
                Err(e) => Err(e.into()),
            };
        }
        let keys = self.keys().ok_or(Error::Invalid("archive_unavailable"))?;
        let path = self.dir.join(DRAFTS);
        let sealed = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Drafts::new()),
            Err(e) => return Err(e.into()),
        };
        let parsed = keys
            .open_sealed("drafts", &sealed)
            .and_then(|plain| serde_json::from_slice(&plain).ok());
        match parsed {
            Some(drafts) => Ok(drafts),
            None => {
                // Kept for inspection rather than overwritten by the next keystroke.
                let kept = self.dir.join(format!(
                    "{DRAFTS}.unreadable-{}",
                    uuid::Uuid::new_v4().simple()
                ));
                fs::rename(&path, kept)?;
                Ok(Drafts::new())
            }
        }
    }

    pub fn set_draft(&mut self, name: &str, value: Option<&str>) -> Result<()> {
        let mut drafts = self.drafts()?;
        match value {
            Some(value) => drafts.insert(name.to_string(), value.to_string()),
            None => drafts.remove(name),
        };
        let plain =
            Zeroizing::new(serde_json::to_vec(&drafts).map_err(|_| Error::Backup("file_error"))?);
        if plain.len() > MAX_DRAFTS_BYTES {
            return Err(Error::Invalid("draft_too_large"));
        }
        if self.db.is_some() && self.lock.is_none() {
            return write_atomic(&self.dir.join(PLAIN_DRAFTS), &plain);
        }
        let keys = self.keys().ok_or(Error::Invalid("archive_unavailable"))?;
        let sealed = keys.seal("drafts", &plain)?;
        // Flushed: a power cut must not leave an empty file in its place.
        write_atomic(&self.dir.join(DRAFTS), &sealed)
    }
}
