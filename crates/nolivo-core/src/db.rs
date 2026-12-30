use crate::cipher::{self, Lock};
use crate::item::is_valid_date;
use crate::{DatePrecision, Error, Item, ItemInput, Result, migrations, normalize, search};
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Db {
    pub(crate) conn: Connection,
    /// Set for an encrypted archive: its backups carry the key envelope.
    pub(crate) lock: Option<Lock>,
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Columns read by `row_to_item`. Queries must alias `items` as `i`.
pub(crate) const COLUMNS: &str = "i.id, i.item_type, i.title, i.body, i.created_at,
    i.modified_at, i.event_date, i.event_precision,
    COALESCE(i.event_date, date(i.created_at / 1000, 'unixepoch', 'localtime')),
    i.deleted_at";

pub(crate) const TIMELINE_ORDER: &str = "ORDER BY
    COALESCE(i.event_date, date(i.created_at / 1000, 'unixepoch', 'localtime')) DESC,
    i.created_at DESC, i.rowid DESC";

const RECENT_ORDER: &str = "ORDER BY i.modified_at DESC,
    COALESCE(i.event_date, date(i.created_at / 1000, 'unixepoch', 'localtime')) DESC,
    i.created_at DESC, i.rowid DESC";

/// The most `recent` will return, whatever is asked for.
const MAX_RECENT: usize = 50;

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?, Some(path), None)
    }

    pub(crate) fn open_as(path: &Path, lock: Option<&Lock>) -> Result<Self> {
        Self::init(Connection::open(path)?, Some(path), lock.cloned())
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?, None, None)
    }

    fn init(conn: Connection, path: Option<&Path>, lock: Option<Lock>) -> Result<Self> {
        cipher::configure(&conn, lock.as_ref().map(|l| &l.keys))?;
        // secure_delete overwrites removed content instead of leaving it in free pages.
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON;")?;
        let mut db = Self { conn, lock };
        match (path, &db.lock) {
            (Some(path), Some(_)) => {
                db.keep_before_upgrade(path)?;
                migrations::migrate(&mut db.conn, None)?;
            }
            _ => migrations::migrate(&mut db.conn, path)?,
        }
        Ok(db)
    }

    /// A self-contained encrypted backup of an archive about to be upgraded.
    fn keep_before_upgrade(&self, path: &Path) -> Result<()> {
        let version: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version == 0 || version >= migrations::LATEST {
            return Ok(());
        }
        let folder = path.with_file_name("safety-backups");
        std::fs::create_dir_all(&folder)?;
        let name = format!(
            "before-upgrade-{}.nolivo-backup",
            uuid::Uuid::new_v4().simple()
        );
        self.backup_to(&folder.join(name))?;
        Ok(())
    }

    /// Today's date in the user's local time zone, `YYYY-MM-DD`.
    pub fn today(&self) -> Result<String> {
        Ok(self
            .conn
            .query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?)
    }

    pub fn create(&mut self, input: &ItemInput) -> Result<Item> {
        input.validate()?;
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO items (id, item_type, title, body, created_at, modified_at,
                                event_date, event_precision)
             VALUES (?1, ?7, ?2, ?3, ?4, ?4, ?5, ?6)",
            params![
                id,
                input.title,
                input.body,
                now,
                input.event_date,
                input.event_precision.map(DatePrecision::as_str),
                input.item_type.as_deref().unwrap_or("journal")
            ],
        )?;
        set_tags(&tx, &id, &input.tags)?;
        search::index_item(&tx, &id)?;
        tx.commit()?;
        self.get(&id)
    }

    pub fn update(&mut self, id: &str, input: &ItemInput) -> Result<Item> {
        input.validate()?;
        let tx = self.conn.transaction()?;
        // Only journal entries are dated, and a saved page's text is the page's.
        let kind: Option<(String, String)> = tx
            .query_row(
                "SELECT item_type, body FROM items WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if input.event_date.is_some() && kind.as_ref().is_some_and(|(k, _)| k != "journal") {
            return Err(Error::Invalid("bad_type"));
        }
        let body = match &kind {
            Some((k, body)) if k == "web" => body,
            _ => &input.body,
        };
        let changed = tx.execute(
            "UPDATE items SET title = ?2, body = ?3, modified_at = ?4,
                              event_date = ?5, event_precision = ?6
             WHERE id = ?1 AND deleted_at IS NULL",
            params![
                id,
                input.title,
                body,
                now_ms(),
                input.event_date,
                input.event_precision.map(DatePrecision::as_str)
            ],
        )?;
        if changed == 0 {
            return Err(Error::NotFound(id.into()));
        }
        set_tags(&tx, id, &input.tags)?;
        search::index_item(&tx, id)?;
        tx.commit()?;
        self.get(id)
    }

    /// Moves an entry to the trash. Its relations and tags are kept.
    pub fn delete(&self, id: &str) -> Result<()> {
        self.expect_one(
            "UPDATE items SET deleted_at = ?2 WHERE id = ?1 AND deleted_at IS NULL",
            params![id, now_ms()],
            id,
        )
    }

    pub fn restore(&self, id: &str) -> Result<()> {
        self.expect_one(
            "UPDATE items SET deleted_at = NULL WHERE id = ?1 AND deleted_at IS NOT NULL",
            params![id],
            id,
        )
    }

    /// Permanently deletes one entry that is already in the trash.
    pub fn purge(&mut self, id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "DELETE FROM items WHERE id = ?1 AND deleted_at IS NOT NULL",
            [id],
        )?;
        if changed == 0 {
            return Err(Error::NotFound(id.into()));
        }
        tx.execute("DELETE FROM items_fts WHERE item_id = ?1", [id])?;
        remove_unused_tags(&tx)?;
        tx.commit()?;
        Ok(())
    }

    fn expect_one(&self, sql: &str, params: impl rusqlite::Params, id: &str) -> Result<()> {
        match self.conn.execute(sql, params)? {
            0 => Err(Error::NotFound(id.into())),
            _ => Ok(()),
        }
    }

    pub fn get(&self, id: &str) -> Result<Item> {
        self.query(
            &format!("SELECT {COLUMNS} FROM items i WHERE i.id = ?1 AND i.deleted_at IS NULL"),
            [id],
        )?
        .pop()
        .ok_or_else(|| Error::NotFound(id.into()))
    }

    /// Timeline order: newest event first.
    pub fn list(&self) -> Result<Vec<Item>> {
        self.query(
            &format!("SELECT {COLUMNS} FROM items i WHERE i.deleted_at IS NULL {TIMELINE_ORDER}"),
            [],
        )
    }

    /// The most recently edited entries, newest first. Entries edited in the
    /// same millisecond keep their timeline order.
    pub fn recent(&self, limit: usize) -> Result<Vec<Item>> {
        // Pick the rows before reading any text, so only `limit` entries load.
        let limit = limit.min(MAX_RECENT) as i64;
        self.query(
            &format!(
                "SELECT {COLUMNS} FROM items i WHERE i.rowid IN (
                     SELECT i.rowid FROM items i WHERE i.deleted_at IS NULL
                     {RECENT_ORDER} LIMIT ?1
                 ) {RECENT_ORDER}"
            ),
            [limit],
        )
    }

    pub fn list_trash(&self) -> Result<Vec<Item>> {
        self.query(
            &format!(
                "SELECT {COLUMNS} FROM items i WHERE i.deleted_at IS NOT NULL
                 ORDER BY i.deleted_at DESC"
            ),
            [],
        )
    }

    pub(crate) fn query(&self, sql: &str, params: impl rusqlite::Params) -> Result<Vec<Item>> {
        let mut stmt = self.conn.prepare(sql)?;
        let mut items = stmt
            .query_map(params, row_to_item)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut tags = self.conn.prepare_cached(
            "SELECT t.name FROM item_tags it JOIN tags t ON t.id = it.tag_id
             WHERE it.item_id = ?1 ORDER BY t.name_key",
        )?;
        for item in &mut items {
            item.tags = tags
                .query_map([&item.id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
        }
        Ok(items)
    }

    pub(crate) fn check_date(date: &str) -> Result<()> {
        if is_valid_date(date) {
            Ok(())
        } else {
            Err(Error::Invalid("bad_date"))
        }
    }
}

pub(crate) fn set_tags(conn: &Connection, item_id: &str, names: &[String]) -> Result<()> {
    conn.execute("DELETE FROM item_tags WHERE item_id = ?1", [item_id])?;
    let mut seen = HashSet::new();
    for name in names {
        let name = name.trim().trim_start_matches('#').trim();
        let key = normalize(name);
        if key.is_empty() || !seen.insert(key.clone()) {
            continue;
        }
        conn.execute(
            "INSERT INTO tags (id, name, name_key) VALUES (?1, ?2, ?3)
             ON CONFLICT (name_key) DO NOTHING",
            params![uuid::Uuid::new_v4().to_string(), name, key],
        )?;
        conn.execute(
            "INSERT INTO item_tags (item_id, tag_id)
             SELECT ?1, id FROM tags WHERE name_key = ?2",
            params![item_id, key],
        )?;
    }
    remove_unused_tags(conn)
}

fn remove_unused_tags(conn: &Connection) -> Result<()> {
    conn.execute(
        "DELETE FROM tags WHERE id NOT IN (SELECT tag_id FROM item_tags)",
        [],
    )?;
    Ok(())
}

fn row_to_item(r: &Row) -> rusqlite::Result<Item> {
    Ok(Item {
        id: r.get(0)?,
        item_type: r.get(1)?,
        title: r.get(2)?,
        body: r.get(3)?,
        created_at: r.get(4)?,
        modified_at: r.get(5)?,
        event_date: r.get(6)?,
        event_precision: r
            .get::<_, Option<String>>(7)?
            .and_then(|s| DatePrecision::parse(&s)),
        timeline_date: r.get(8)?,
        deleted_at: r.get(9)?,
        tags: Vec::new(),
    })
}
