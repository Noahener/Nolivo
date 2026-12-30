use crate::db::{COLUMNS, TIMELINE_ORDER};
use crate::{Db, Item, Result, normalize};
use rusqlite::{Connection, params_from_iter};

const MAX_TERMS: usize = 12;

/// Rewrites one item's row in the search index.
pub(crate) fn index_item(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM items_fts WHERE item_id = ?1", [id])?;
    insert_row(conn, id)
}

fn insert_row(conn: &Connection, id: &str) -> Result<()> {
    let (title, body, tags): (String, String, String) = conn.query_row(
        "SELECT i.title, i.body || COALESCE((
             SELECT ' ' || COALESCE(a.name, '') || ' ' || m.author || ' ' || m.source_url
             FROM library_meta m LEFT JOIN attachments a ON a.id = m.attachment_id
             WHERE m.item_id = i.id), ''), COALESCE((
             SELECT group_concat(t.name, ' ') FROM item_tags it
             JOIN tags t ON t.id = it.tag_id WHERE it.item_id = i.id), '')
         FROM items i WHERE i.id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    conn.execute(
        "INSERT INTO items_fts (item_id, title, body, tags) VALUES (?1, ?2, ?3, ?4)",
        [id, &normalize(&title), &normalize(&body), &normalize(&tags)],
    )?;
    Ok(())
}

pub(crate) fn rebuild_index(conn: &Connection) -> Result<()> {
    conn.execute("DELETE FROM items_fts", [])?;
    let mut stmt = conn.prepare("SELECT id FROM items")?;
    let ids = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in ids {
        insert_row(conn, &id)?;
    }
    Ok(())
}

/// Wraps a term as an FTS5 string literal, so it is never read as query syntax.
pub(crate) fn fts_quote(term: &str) -> String {
    format!("\"{}\"", term.replace('"', "\"\""))
}

fn like_pattern(term: &str) -> String {
    let escaped = term
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

impl Db {
    /// Entries containing every word of `query` (as a substring), best first.
    pub fn search(&self, query: &str) -> Result<Vec<Item>> {
        let normalized = normalize(&query.replace('\0', " "));
        // The trigram index needs 3+ characters; shorter words are scanned.
        let (long, short): (Vec<&str>, Vec<&str>) = normalized
            .split_whitespace()
            .take(MAX_TERMS)
            .partition(|t| t.chars().count() >= 3);
        if long.is_empty() && short.is_empty() {
            return Ok(Vec::new());
        }

        let mut clauses = vec!["i.deleted_at IS NULL".to_string()];
        let mut values = Vec::new();
        if !long.is_empty() {
            clauses.push("items_fts MATCH ?".into());
            values.push(
                long.iter()
                    .map(|t| fts_quote(t))
                    .collect::<Vec<_>>()
                    .join(" AND "),
            );
        }
        for term in &short {
            clauses.push(
                "(f.title LIKE ? ESCAPE '\\' OR f.body LIKE ? ESCAPE '\\'
                  OR f.tags LIKE ? ESCAPE '\\')"
                    .into(),
            );
            values.extend(std::iter::repeat_n(like_pattern(term), 3));
        }

        let order = if long.is_empty() {
            TIMELINE_ORDER
        } else {
            "ORDER BY bm25(items_fts, 0.0, 10.0, 1.0, 5.0), i.created_at DESC"
        };
        let sql = format!(
            "SELECT {COLUMNS} FROM items_fts f JOIN items i ON i.id = f.item_id
             WHERE {} {order}",
            clauses.join(" AND ")
        );
        self.query(&sql, params_from_iter(values))
    }
}
