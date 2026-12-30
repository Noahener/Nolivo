//! Forward-only schema migrations, tracked with `PRAGMA user_version`.
//! Never edit a released migration; add a new one.

use crate::{Error, Result, search};
use rusqlite::Connection;
use std::path::Path;

/// v0 is the unversioned P1 skeleton (an `items` table only).
const V1: &str = "
CREATE TABLE IF NOT EXISTS items (
    id          TEXT PRIMARY KEY,
    item_type   TEXT NOT NULL DEFAULT 'journal',
    title       TEXT NOT NULL,
    body        TEXT NOT NULL,
    created_at  INTEGER NOT NULL,
    modified_at INTEGER NOT NULL,
    deleted_at  INTEGER
);
ALTER TABLE items ADD COLUMN event_date TEXT;
ALTER TABLE items ADD COLUMN event_precision TEXT
    CHECK (event_precision IN ('day', 'month', 'year'));

CREATE TABLE tags (
    id       TEXT PRIMARY KEY,
    name     TEXT NOT NULL,
    name_key TEXT NOT NULL UNIQUE
);
CREATE TABLE item_tags (
    item_id TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    tag_id  TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (item_id, tag_id)
);
CREATE INDEX item_tags_tag ON item_tags(tag_id);

CREATE TABLE relations (
    id         TEXT PRIMARY KEY,
    source_id  TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    target_id  TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    kind       TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (source_id, target_id, kind),
    CHECK (source_id <> target_id)
);
CREATE INDEX relations_target ON relations(target_id);

-- A NULL snoozed_until means \"never suggest this\".
CREATE TABLE resurfacing_feedback (
    item_id       TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
    snoozed_until TEXT
);

-- Derived data: can always be rebuilt from the tables above.
CREATE VIRTUAL TABLE items_fts USING fts5(
    item_id UNINDEXED, title, body, tags, tokenize = 'trigram'
);
INSERT INTO items_fts (items_fts, rank) VALUES ('secure-delete', 1);
";

/// Attachments live inside the encrypted database: one transaction, one backup,
/// and no reference that can dangle.
const V2: &str = "
CREATE TABLE attachments (
    id         TEXT PRIMARY KEY,
    item_id    TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    media_type TEXT NOT NULL,
    size       INTEGER NOT NULL,
    sha256     TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX attachments_item ON attachments(item_id);
CREATE TABLE attachment_data (
    attachment_id TEXT PRIMARY KEY REFERENCES attachments(id) ON DELETE CASCADE,
    data          BLOB NOT NULL
);
";

/// Saved web pages. The page is an entry of type `web`; each capture of it is a
/// version with its own resources.
const V3: &str = "
CREATE TABLE web_captures (
    id          TEXT PRIMARY KEY,
    item_id     TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    url         TEXT NOT NULL,
    final_url   TEXT NOT NULL,
    captured_at INTEGER NOT NULL,
    status      TEXT NOT NULL CHECK (status IN ('complete', 'partial')),
    note        TEXT NOT NULL,
    page_title  TEXT NOT NULL,
    author      TEXT NOT NULL,
    publisher   TEXT NOT NULL,
    page_html   TEXT NOT NULL,
    reader_html TEXT NOT NULL
);
CREATE INDEX web_captures_item ON web_captures(item_id);
CREATE INDEX web_captures_url ON web_captures(url);
CREATE TABLE web_resources (
    capture_id TEXT NOT NULL REFERENCES web_captures(id) ON DELETE CASCADE,
    seq        INTEGER NOT NULL,
    url        TEXT NOT NULL,
    media_type TEXT NOT NULL,
    size       INTEGER NOT NULL,
    sha256     TEXT NOT NULL,
    error      TEXT NOT NULL,
    data       BLOB,
    PRIMARY KEY (capture_id, seq)
);
";

/// The library: an entry of type `library`, its own file and where it came from.
const V4: &str = "
CREATE TABLE library_meta (
    item_id       TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
    attachment_id TEXT REFERENCES attachments(id) ON DELETE SET NULL,
    format        TEXT NOT NULL,
    source_url    TEXT NOT NULL,
    author        TEXT NOT NULL
);
CREATE INDEX library_meta_file ON library_meta(attachment_id);
";

/// What the user has looked at, and what they said about suggestions.
const V5: &str = "
CREATE TABLE item_activity (
    item_id       TEXT PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
    last_opened   INTEGER,
    open_count    INTEGER NOT NULL DEFAULT 0,
    last_reviewed INTEGER
);
ALTER TABLE resurfacing_feedback ADD COLUMN kind TEXT
    CHECK (kind IN ('snoozed', 'dismissed', 'hidden'));
ALTER TABLE resurfacing_feedback ADD COLUMN decided_at INTEGER;
ALTER TABLE resurfacing_feedback ADD COLUMN times INTEGER NOT NULL DEFAULT 1;
";

const MIGRATIONS: &[&str] = &[V1, V2, V3, V4, V5];

pub(crate) const LATEST: i64 = MIGRATIONS.len() as i64;

pub(crate) fn migrate(conn: &mut Connection, path: Option<&Path>) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > LATEST {
        return Err(Error::NewerSchema(version));
    }
    if version == LATEST {
        return Ok(());
    }
    if let Some(path) = path {
        backup_before_upgrade(conn, path, version)?;
    }
    let tx = conn.transaction()?;
    for sql in &MIGRATIONS[version as usize..] {
        tx.execute_batch(sql)?;
    }
    search::rebuild_index(&tx)?;
    tx.pragma_update(None, "user_version", LATEST)?;
    tx.commit()?;
    Ok(())
}

/// The schema as it was at `version`, for checking older files.
pub(crate) fn create_schema(conn: &Connection, version: i64) -> Result<()> {
    for sql in &MIGRATIONS[..version as usize] {
        conn.execute_batch(sql)?;
    }
    Ok(())
}

/// Copies an existing archive aside before changing its schema.
fn backup_before_upgrade(conn: &Connection, path: &Path, version: i64) -> Result<()> {
    let has_data: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'items')",
        [],
        |r| r.get(0),
    )?;
    if !has_data {
        return Ok(());
    }
    // A unique name, so an earlier backup is never overwritten.
    let target = path.with_extension(format!("v{version}-{}.bak", uuid::Uuid::new_v4()));
    conn.execute("VACUUM INTO ?1", [target.to_string_lossy()])?;
    Ok(())
}
