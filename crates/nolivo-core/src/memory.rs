//! What the user has looked at, "forgotten but relevant", and topics.
//! Everything is a count over the local archive: no model, no guessing.

use crate::db::{COLUMNS, now_ms};
use crate::resurface::{NOT_HIDDEN, keywords, words};
use crate::search::fts_quote;
use crate::{Db, Item, Reason, Result, Suggestion, normalize};
use rusqlite::OptionalExtension;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

const DAY_MS: i64 = 86_400_000;
/// An entry written, opened or reviewed within this is not "forgotten".
const RECENT_DAYS: i64 = 30;
/// Opening again within this is the same visit.
const SAME_VISIT_MS: i64 = 3_600_000;
/// Evidence needed before an old entry is brought back.
const THRESHOLD: u32 = 3;
const LINK_WEIGHT: u32 = 2;
const MAX_LINK_SCORE: u32 = 4;
const TAG_WEIGHT: u32 = 2;
const MAX_TAG_SCORE: u32 = 4;
const MAX_WORD_SCORE: u32 = 3;
const OFTEN_OPENED: u32 = 3;
const OFTEN_SCORE: u32 = 2;
/// Each earlier "not now" lowers an entry, up to this.
const MAX_PENALTY: u32 = 3;
/// Entries whose tags and words stand for "what you are doing now".
const RECENT_SAMPLE: usize = 10;
const RECENT_WORDS: usize = 12;
/// Topics are counted over at most this many of the latest entries.
pub(crate) const TOPIC_SAMPLE: usize = 500;
const TOPIC_LIMIT: usize = 20;
const MIN_TOPIC_ENTRIES: u32 = 3;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TopicCount {
    pub name: String,
    /// Entries that have the tag or word.
    pub count: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Topics {
    pub tags: Vec<TopicCount>,
    pub words: Vec<TopicCount>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HiddenSuggestion {
    pub item: Item,
    /// "snoozed", "dismissed" or "hidden".
    pub kind: String,
    /// `None` means until the user allows it again.
    pub until: Option<String>,
}

impl Db {
    /// Remembers that the user looked at an entry. The entry is not changed.
    pub fn record_open(&self, id: &str) -> Result<()> {
        self.get(id)?;
        let now = now_ms();
        self.conn.execute(
            "INSERT INTO item_activity (item_id, last_opened, open_count)
             VALUES (?1, ?2, 1)
             ON CONFLICT (item_id) DO UPDATE SET
                 open_count = open_count
                     + (last_opened IS NULL OR last_opened < ?2 - ?3),
                 last_opened = ?2",
            rusqlite::params![id, now, SAME_VISIT_MS],
        )?;
        Ok(())
    }

    /// The user says they have gone over this entry.
    pub fn mark_reviewed(&self, id: &str) -> Result<()> {
        self.get(id)?;
        self.conn.execute(
            "INSERT INTO item_activity (item_id, last_reviewed) VALUES (?1, ?2)
             ON CONFLICT (item_id) DO UPDATE SET last_reviewed = ?2",
            rusqlite::params![id, now_ms()],
        )?;
        Ok(())
    }

    /// Entries not seen for a month that something current points back to.
    pub fn forgotten(&self, today: &str, limit: usize) -> Result<Vec<Suggestion>> {
        Self::check_date(today)?;
        // The end of `today`, in milliseconds.
        let now: i64 = self.conn.query_row(
            "SELECT CAST(strftime('%s', ?1) AS INTEGER) * 1000",
            [today],
            |r| r.get::<_, i64>(0),
        )? + DAY_MS;
        let cutoff = now - RECENT_DAYS * DAY_MS;

        // Candidates come from the signals, so no pass over every entry's text.
        let mut found: HashMap<String, (u32, Vec<Reason>)> = HashMap::new();
        self.signal_links(&mut found)?;
        self.signal_often_opened(&mut found)?;
        self.signal_recent(cutoff, &mut found)?;
        found.retain(|_, (score, _)| *score >= THRESHOLD);

        let mut look = self.conn.prepare(&format!(
            "SELECT max(i.created_at, i.modified_at,
                        COALESCE(a.last_opened, 0), COALESCE(a.last_reviewed, 0)),
                    COALESCE((SELECT times FROM resurfacing_feedback f
                              WHERE f.item_id = i.id), 0)
             FROM items i LEFT JOIN item_activity a ON a.item_id = i.id
             WHERE i.id = ?2 AND {NOT_HIDDEN}"
        ))?;
        let mut ranked = Vec::new();
        for (id, (score, mut reasons)) in found {
            let seen: Option<(i64, u32)> = look
                .query_row([today, &id], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let Some((seen, times)) = seen else { continue };
            let score = score.saturating_sub(times.min(MAX_PENALTY));
            if seen >= cutoff || score < THRESHOLD {
                continue;
            }
            reasons.push(Reason::NotSeen {
                days: ((now - seen) / DAY_MS) as u32,
            });
            ranked.push((score, seen, id, reasons));
        }
        // Strongest evidence first, then the longest unseen.
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        ranked
            .into_iter()
            .take(limit)
            .map(|(_, _, id, reasons)| {
                Ok(Suggestion {
                    item: self.get(&id)?,
                    reasons,
                })
            })
            .collect()
    }

    fn signal_links(&self, found: &mut Signals) -> Result<()> {
        let mut stmt = self.conn.prepare(
            "SELECT here, count(DISTINCT there) FROM (
                 SELECT source_id AS here, target_id AS there FROM relations
                 UNION ALL SELECT target_id, source_id FROM relations
             ) JOIN items o ON o.id = there AND o.deleted_at IS NULL
             GROUP BY here",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)))?;
        for row in rows {
            let (id, count) = row?;
            let score = (LINK_WEIGHT * count).min(MAX_LINK_SCORE);
            signal(found, id, score, Reason::Linked { count });
        }
        Ok(())
    }

    fn signal_often_opened(&self, found: &mut Signals) -> Result<()> {
        let mut stmt = self
            .conn
            .prepare("SELECT item_id, open_count FROM item_activity WHERE open_count >= ?1")?;
        let rows = stmt.query_map([OFTEN_OPENED], |r| Ok((r.get(0)?, r.get(1)?)))?;
        for row in rows {
            let (id, times): (String, u32) = row?;
            signal(found, id, OFTEN_SCORE, Reason::OftenOpened { times });
        }
        Ok(())
    }

    /// Tags and words shared with the entries used in the last month.
    fn signal_recent(&self, cutoff: i64, found: &mut Signals) -> Result<()> {
        let recent = self.query(
            &format!(
                "SELECT {COLUMNS} FROM items i
                 LEFT JOIN item_activity a ON a.item_id = i.id
                 WHERE i.deleted_at IS NULL
                   AND max(i.modified_at, COALESCE(a.last_opened, 0)) >= ?1
                 ORDER BY max(i.modified_at, COALESCE(a.last_opened, 0)) DESC, i.id
                 LIMIT {RECENT_SAMPLE}"
            ),
            [cutoff],
        )?;
        if recent.is_empty() {
            return Ok(());
        }
        let common = self.common_tags()?;
        let tags: HashSet<&String> = recent
            .iter()
            .flat_map(|i| &i.tags)
            .filter(|t| !common.contains(*t))
            .collect();
        let mut by_tag = self.conn.prepare(
            "SELECT it.item_id FROM item_tags it JOIN tags t ON t.id = it.tag_id
             WHERE t.name = ?1",
        )?;
        let mut shared: HashMap<String, Vec<String>> = HashMap::new();
        let mut tags: Vec<&String> = tags.into_iter().collect();
        tags.sort();
        for tag in tags {
            let ids = by_tag.query_map([tag], |r| r.get::<_, String>(0))?;
            for id in ids {
                shared.entry(id?).or_default().push(tag.clone());
            }
        }
        for (id, tags) in shared {
            let score = (TAG_WEIGHT * tags.len() as u32).min(MAX_TAG_SCORE);
            signal(found, id, score, Reason::RecentTags { tags });
        }

        let text: String = recent
            .iter()
            .map(|i| format!("{} {}\n", i.title, i.body))
            .collect();
        let keywords = keywords(&text, RECENT_WORDS);
        if keywords.is_empty() {
            return Ok(());
        }
        let query = keywords
            .iter()
            .map(|(k, _)| fts_quote(k))
            .collect::<Vec<_>>()
            .join(" OR ");
        let mut stmt = self.conn.prepare(
            "SELECT item_id, title || ' ' || body FROM items_fts
             WHERE items_fts MATCH ?1 ORDER BY rank LIMIT 200",
        )?;
        let rows = stmt.query_map([query], |r| Ok((r.get(0)?, r.get(1)?)))?;
        for row in rows {
            let (id, text): (String, String) = row?;
            let theirs: HashSet<&str> = words(&text).collect();
            let shared: Vec<String> = keywords
                .iter()
                .filter(|(k, _)| theirs.contains(k.as_str()))
                .map(|(_, original)| original.clone())
                .collect();
            // One shared word is too little to mention.
            if shared.len() >= 2 {
                let score = (shared.len() as u32).min(MAX_WORD_SCORE);
                signal(found, id, score, Reason::RecentWords { words: shared });
            }
        }
        Ok(())
    }

    /// The most used tags, and the words found in the most entries. A word
    /// count, not an understanding of what entries are about.
    pub fn topics(&self) -> Result<Topics> {
        let mut stmt = self.conn.prepare(
            "SELECT t.name, count(*) AS n FROM item_tags it
             JOIN tags t ON t.id = it.tag_id
             JOIN items i ON i.id = it.item_id AND i.deleted_at IS NULL
             GROUP BY it.tag_id HAVING n >= 2
             ORDER BY n DESC, t.name_key LIMIT ?1",
        )?;
        let tags = stmt
            .query_map([TOPIC_LIMIT as i64], |r| {
                Ok(TopicCount {
                    name: r.get(0)?,
                    count: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        let mut stmt = self.conn.prepare(&format!(
            "SELECT title, substr(body, 1, 4000) FROM items WHERE deleted_at IS NULL
             ORDER BY modified_at DESC, rowid DESC LIMIT {TOPIC_SAMPLE}"
        ))?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut counts: HashMap<String, (u32, String)> = HashMap::new();
        let mut sampled = 0u32;
        for row in rows {
            let (title, body) = row?;
            sampled += 1;
            // Each entry counts a word once.
            for (key, written) in keywords(&format!("{title}\n{body}"), 30) {
                counts.entry(key).or_insert((0, written)).0 += 1;
            }
        }
        // A word in most entries names no topic.
        let most = (sampled / 2).max(MIN_TOPIC_ENTRIES);
        let tag_keys: HashSet<String> = self
            .conn
            .prepare("SELECT name_key FROM tags")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut found: Vec<(String, (u32, String))> = counts
            .into_iter()
            .filter(|(key, (n, _))| {
                *n >= MIN_TOPIC_ENTRIES && *n <= most && !tag_keys.contains(&normalize(key))
            })
            .collect();
        found.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(&b.0)));
        let words = found
            .into_iter()
            .take(TOPIC_LIMIT)
            .map(|(_, (count, name))| TopicCount { name, count })
            .collect();
        Ok(Topics { tags, words })
    }

    /// Entries the user has asked not to be shown for now, latest choice first.
    pub fn hidden_suggestions(&self, today: &str) -> Result<Vec<HiddenSuggestion>> {
        Self::check_date(today)?;
        let mut stmt = self.conn.prepare(
            "SELECT f.item_id, COALESCE(f.kind,
                        CASE WHEN f.snoozed_until IS NULL THEN 'hidden' ELSE 'snoozed' END),
                    f.snoozed_until
             FROM resurfacing_feedback f
             JOIN items i ON i.id = f.item_id AND i.deleted_at IS NULL
             WHERE f.snoozed_until IS NULL OR f.snoozed_until > ?1
             ORDER BY f.decided_at DESC, f.item_id LIMIT 200",
        )?;
        let rows: Vec<(String, String, Option<String>)> = stmt
            .query_map([today], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        rows.into_iter()
            .map(|(id, kind, until)| {
                Ok(HiddenSuggestion {
                    item: self.get(&id)?,
                    kind,
                    until,
                })
            })
            .collect()
    }
}

type Signals = HashMap<String, (u32, Vec<Reason>)>;

fn signal(found: &mut Signals, item: String, score: u32, reason: Reason) {
    let entry = found.entry(item).or_default();
    entry.0 += score;
    entry.1.push(reason);
}
