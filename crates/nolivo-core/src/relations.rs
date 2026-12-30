use crate::db::now_ms;
use crate::{Db, Error, Item, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    Related,
    Continues,
    InspiredBy,
    Mentions,
}

impl RelationKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Related => "related",
            Self::Continues => "continues",
            Self::InspiredBy => "inspired_by",
            Self::Mentions => "mentions",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "continues" => Self::Continues,
            "inspired_by" => Self::InspiredBy,
            "mentions" => Self::Mentions,
            _ => Self::Related,
        }
    }
}

/// A relation seen from one item. Backlinks are derived, never stored twice.
#[derive(Debug, Clone, Serialize)]
pub struct Relation {
    pub id: String,
    pub kind: RelationKind,
    /// True when the viewed item is the source.
    pub outgoing: bool,
    pub other: Item,
}

impl Db {
    pub fn link(&self, source: &str, target: &str, kind: RelationKind) -> Result<()> {
        if source == target {
            return Err(Error::Invalid("self_link"));
        }
        self.get(source)?;
        self.get(target)?;
        // "Related" has no direction, so the reverse pair is the same link.
        if kind == RelationKind::Related {
            let reversed: bool = self.conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM relations
                 WHERE source_id = ?1 AND target_id = ?2 AND kind = ?3)",
                [target, source, kind.as_str()],
                |r| r.get(0),
            )?;
            if reversed {
                return Err(Error::Invalid("already_linked"));
            }
        }
        let added = self.conn.execute(
            "INSERT INTO relations (id, source_id, target_id, kind, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (source_id, target_id, kind) DO NOTHING",
            params![
                uuid::Uuid::new_v4().to_string(),
                source,
                target,
                kind.as_str(),
                now_ms()
            ],
        )?;
        if added == 0 {
            return Err(Error::Invalid("already_linked"));
        }
        Ok(())
    }

    pub fn unlink(&self, relation_id: &str) -> Result<()> {
        match self
            .conn
            .execute("DELETE FROM relations WHERE id = ?1", [relation_id])?
        {
            0 => Err(Error::NotFound(relation_id.into())),
            _ => Ok(()),
        }
    }

    /// Relations in both directions, hiding entries that are in the trash.
    pub fn relations(&self, item_id: &str) -> Result<Vec<Relation>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.kind, r.source_id = ?1,
                    CASE WHEN r.source_id = ?1 THEN r.target_id ELSE r.source_id END
             FROM relations r
             JOIN items o ON o.id =
                  CASE WHEN r.source_id = ?1 THEN r.target_id ELSE r.source_id END
             WHERE (r.source_id = ?1 OR r.target_id = ?1) AND o.deleted_at IS NULL
             ORDER BY r.created_at, r.rowid",
        )?;
        let rows = stmt
            .query_map([item_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, bool>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(id, kind, outgoing, other)| {
                Ok(Relation {
                    id,
                    kind: RelationKind::parse(&kind),
                    outgoing,
                    other: self.get(&other)?,
                })
            })
            .collect()
    }
}
