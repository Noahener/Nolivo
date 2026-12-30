//! The only place that talks to SQLCipher about keys.

use crate::keys::{Envelope, Keys};
use crate::{Error, Result};
use rusqlite::Connection;
use std::path::Path;

/// What an encrypted archive is opened with, and what its backups carry.
#[derive(Debug, Clone)]
pub(crate) struct Lock {
    pub keys: Keys,
    pub envelope: Envelope,
}

/// Must run before anything else touches the file.
pub(crate) fn configure(conn: &Connection, keys: Option<&Keys>) -> Result<()> {
    // SQLCipher would otherwise print its own diagnostics to stderr.
    conn.query_row("PRAGMA cipher_log_level = NONE", [], |_| Ok(()))?;
    if let Some(keys) = keys {
        conn.pragma_update(None, "key", keys.sql_key().as_str())?;
    }
    // Sorting and temporary tables stay in memory, never in a plaintext file.
    conn.execute_batch("PRAGMA temp_store = MEMORY;")?;
    Ok(())
}

/// Whether these are the file's keys. SQLite says "not a database" for wrong
/// keys; "corrupt" means the first page was read, so the keys are right and the
/// file is damaged.
pub(crate) fn opens(path: &Path, keys: &Keys) -> bool {
    let read = crate::backup::open_existing(path, Some(keys)).and_then(|conn| {
        conn.query_row("PRAGMA user_version", [], |_| Ok(()))?;
        Ok(())
    });
    match read {
        Ok(()) => true,
        Err(Error::Db(e)) => e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseCorrupt),
        Err(_) => false,
    }
}

/// Checks the authentication tag of every page.
pub(crate) fn verify(conn: &Connection) -> Result<()> {
    let mut statement = conn.prepare("PRAGMA cipher_integrity_check")?;
    // A healthy file gives no rows; every row is a problem.
    if statement.query([])?.next()?.is_some() {
        return Err(Error::Backup("backup_damaged"));
    }
    Ok(())
}

/// Writes an encrypted copy of a plaintext database to a file that must not exist.
pub(crate) fn encrypt_copy(plain: &Path, to: &Path, keys: &Keys) -> Result<()> {
    // The source is opened without permission to create files, and ATTACH
    // inherits that: make the empty destination first.
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)?;
    let conn = crate::backup::open_existing(plain, None)?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    conn.execute(
        "ATTACH DATABASE ?1 AS encrypted KEY ?2",
        [to.to_string_lossy().as_ref(), keys.sql_key().as_str()],
    )?;
    conn.query_row("SELECT sqlcipher_export('encrypted')", [], |_| Ok(()))?;
    conn.pragma_update(Some("encrypted"), "user_version", version)?;
    conn.execute_batch("DETACH DATABASE encrypted")?;
    Ok(())
}

/// Writes a readable copy of an encrypted database to a file that must not
/// exist. Only for the user turning encryption off.
pub(crate) fn decrypt_copy(encrypted: &Path, to: &Path, keys: &Keys) -> Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)?;
    let conn = crate::backup::open_existing(encrypted, Some(keys))?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    conn.execute(
        "ATTACH DATABASE ?1 AS plain KEY ''",
        [to.to_string_lossy().as_ref()],
    )?;
    conn.query_row("SELECT sqlcipher_export('plain')", [], |_| Ok(()))?;
    conn.pragma_update(Some("plain"), "user_version", version)?;
    conn.execute_batch("DETACH DATABASE plain")?;
    Ok(())
}

pub(crate) fn rekey(path: &Path, from: &Keys, to: &Keys) -> Result<()> {
    let conn = crate::backup::open_existing(path, Some(from))?;
    conn.query_row("PRAGMA journal_mode = DELETE", [], |_| Ok(()))?;
    conn.pragma_update(None, "rekey", to.sql_key().as_str())?;
    Ok(())
}
