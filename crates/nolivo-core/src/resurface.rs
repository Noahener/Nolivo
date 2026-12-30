//! Rule-based, explainable resurfacing. Everything runs locally and every
//! suggestion carries the reasons it was chosen.

use crate::db::{COLUMNS, TIMELINE_ORDER, now_ms};
use crate::item::is_leap;
use crate::search::fts_quote;
use crate::{Db, Item, Result, normalize};
use rusqlite::OptionalExtension;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

// Provisional weights (Phase 0 P4 will tune them on real data).
const TAG_WEIGHT: u32 = 2;
const NEIGHBOR_WEIGHT: u32 = 2;
const WORD_WEIGHT: u32 = 1;
const MAX_WORD_SCORE: u32 = 3;
/// A single shared tag (2) is deliberately not enough on its own.
const THRESHOLD: u32 = 3;
const MAX_KEYWORDS: usize = 8;
/// A tag on more than one entry in five (and more than this many) says little
/// about any two of them.
const COMMON_TAG_FLOOR: i64 = 20;
/// Saved pages and library items shown beside journal entries "on this day".
const MAX_OTHER_ON_THIS_DAY: usize = 2;
pub(crate) const DISMISS_DAYS: u16 = 90;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Reason {
    OnThisDay {
        years: u32,
    },
    /// A saved page or library item added on this day in an earlier year.
    AddedOnThisDay {
        years: u32,
    },
    SharedTags {
        tags: Vec<String>,
    },
    SharedWords {
        words: Vec<String>,
    },
    NearLink,
    /// The user linked it to other entries.
    Linked {
        count: u32,
    },
    /// Its tags are on entries used lately.
    RecentTags {
        tags: Vec<String>,
    },
    /// Its words appear in entries used lately.
    RecentWords {
        words: Vec<String>,
    },
    OftenOpened {
        times: u32,
    },
    /// How long since it was written, opened or reviewed. Never a reason alone.
    NotSeen {
        days: u32,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct Suggestion {
    pub item: Item,
    pub reasons: Vec<Reason>,
}

/// Entries the user has not dismissed or snoozed past `?1` (today).
pub(crate) const NOT_HIDDEN: &str = "i.deleted_at IS NULL AND NOT EXISTS (
    SELECT 1 FROM resurfacing_feedback f WHERE f.item_id = i.id
    AND (f.snoozed_until IS NULL OR f.snoozed_until > ?1))";

impl Db {
    /// Entries from the same calendar day in earlier years: journal entries
    /// with a day-precise date (or their creation day), then up to two saved
    /// pages or library items. Notes have no date and are left out.
    pub fn on_this_day(&self, today: &str) -> Result<Vec<Suggestion>> {
        Self::check_date(today)?;
        let year: u32 = today[..4].parse().unwrap_or(0);
        let month_day = &today[5..];
        // Show 29 February entries on the 28th in non-leap years.
        let leap_fallback = if month_day == "02-28" && !is_leap(year) {
            "02-29"
        } else {
            month_day
        };
        let items = self.query(
            &format!(
                "SELECT {COLUMNS} FROM items i WHERE {NOT_HIDDEN}
                 AND i.item_type IN ('journal', 'web', 'library')
                 AND COALESCE(i.event_precision, 'day') = 'day'
                 AND substr(COALESCE(i.event_date,
                       date(i.created_at / 1000, 'unixepoch', 'localtime')), 6) IN (?2, ?3)
                 AND substr(COALESCE(i.event_date,
                       date(i.created_at / 1000, 'unixepoch', 'localtime')), 1, 4) < ?4
                 {TIMELINE_ORDER}"
            ),
            [today, month_day, leap_fallback, &today[..4]],
        )?;
        let (mut found, others): (Vec<Item>, Vec<Item>) =
            items.into_iter().partition(|i| i.item_type == "journal");
        found.extend(others.into_iter().take(MAX_OTHER_ON_THIS_DAY));
        Ok(found
            .into_iter()
            .map(|item| {
                let then: u32 = item.timeline_date[..4].parse().unwrap_or(year);
                let years = year.saturating_sub(then);
                let reasons = vec![if item.item_type == "journal" {
                    Reason::OnThisDay { years }
                } else {
                    Reason::AddedOnThisDay { years }
                }];
                Suggestion { item, reasons }
            })
            .collect())
    }

    /// Entries connected to `id` by tags, words or a shared neighbor,
    /// excluding ones already linked, dismissed or snoozed.
    pub fn related(&self, id: &str, today: &str, limit: usize) -> Result<Vec<Suggestion>> {
        self.related_where(id, today, None, limit)
    }

    /// Home card: entries older than the most recently written one that relate to it.
    pub fn related_from_past(&self, today: &str, limit: usize) -> Result<Vec<Suggestion>> {
        let latest = self.query(
            &format!(
                "SELECT {COLUMNS} FROM items i WHERE i.deleted_at IS NULL
                 ORDER BY i.modified_at DESC, i.rowid DESC LIMIT 1"
            ),
            [],
        )?;
        match latest.first() {
            Some(latest) => {
                self.related_where(&latest.id, today, Some(&latest.timeline_date), limit)
            }
            None => Ok(Vec::new()),
        }
    }

    fn related_where(
        &self,
        id: &str,
        today: &str,
        older_than: Option<&str>,
        limit: usize,
    ) -> Result<Vec<Suggestion>> {
        Self::check_date(today)?;
        let source = self.get(id)?;
        let linked: HashSet<String> = self
            .relations(id)?
            .into_iter()
            .map(|r| r.other.id)
            .collect();

        let mut found = Scores::new();
        self.score_tags(&source, &mut found)?;
        self.score_words(&source, &mut found)?;
        self.score_neighbors(&linked, &mut found)?;
        found.retain(|other, (score, _)| {
            *score >= THRESHOLD && *other != source.id && !linked.contains(other)
        });

        // Rank on dates alone, then load only the entries that will be shown.
        let mut visible = self.conn.prepare(&format!(
            "SELECT COALESCE(i.event_date, date(i.created_at / 1000, 'unixepoch', 'localtime'))
             FROM items i WHERE i.id = ?2 AND {NOT_HIDDEN}"
        ))?;
        let mut ranked = Vec::new();
        for (other, (score, reasons)) in found {
            let date: Option<String> = visible
                .query_row([today, &other], |r| r.get(0))
                .optional()?;
            if let Some(date) = date
                && older_than.is_none_or(|limit| date.as_str() < limit)
            {
                ranked.push((score, date, other, reasons));
            }
        }
        ranked.sort_by(|a, b| (b.0, &b.1, &b.2).cmp(&(a.0, &a.1, &a.2)));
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

    /// Hides an entry from suggestions until `until`, or forever when `None`.
    pub fn hide_suggestion(&self, id: &str, until: Option<&str>) -> Result<()> {
        if let Some(until) = until {
            Self::check_date(until)?;
        }
        let kind = if until.is_some() { "snoozed" } else { "hidden" };
        self.set_feedback(id, until, kind)
    }

    /// Hides an entry for `days` days counted from `today`.
    pub fn snooze_suggestion(&self, id: &str, today: &str, days: u16) -> Result<()> {
        let until = self.date_after(today, days)?;
        self.set_feedback(id, Some(&until), "snoozed")
    }

    /// "Not relevant now": hidden for three months.
    pub fn dismiss_suggestion(&self, id: &str, today: &str) -> Result<()> {
        let until = self.date_after(today, DISMISS_DAYS)?;
        self.set_feedback(id, Some(&until), "dismissed")
    }

    /// Takes back the last snooze, dismissal or hiding. The entry itself is
    /// never touched.
    pub fn undo_suggestion(&self, id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM resurfacing_feedback WHERE item_id = ?1 AND times <= 1",
            [id],
        )?;
        self.conn.execute(
            "UPDATE resurfacing_feedback
             SET times = times - 1, snoozed_until = '0001-01-01', kind = NULL
             WHERE item_id = ?1",
            [id],
        )?;
        Ok(())
    }

    fn date_after(&self, today: &str, days: u16) -> Result<String> {
        Self::check_date(today)?;
        Ok(self.conn.query_row(
            "SELECT date(?1, ?2)",
            [today, &format!("+{days} days")],
            |r| r.get(0),
        )?)
    }

    fn set_feedback(&self, id: &str, until: Option<&str>, kind: &str) -> Result<()> {
        self.get(id)?;
        self.conn.execute(
            "INSERT INTO resurfacing_feedback (item_id, snoozed_until, kind, decided_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (item_id) DO UPDATE
             SET snoozed_until = ?2, kind = ?3, decided_at = ?4, times = times + 1",
            rusqlite::params![id, until, kind, now_ms()],
        )?;
        Ok(())
    }

    fn score_tags(&self, source: &Item, found: &mut Scores) -> Result<()> {
        let mut stmt = self.conn.prepare(
            "SELECT other.item_id, t.name FROM item_tags mine
             JOIN item_tags other ON other.tag_id = mine.tag_id AND other.item_id <> mine.item_id
             JOIN tags t ON t.id = mine.tag_id
             WHERE mine.item_id = ?1 ORDER BY t.name_key",
        )?;
        let mut shared: HashMap<String, Vec<String>> = HashMap::new();
        let rows = stmt.query_map([&source.id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        for row in rows {
            let (item, tag): (String, String) = row?;
            shared.entry(item).or_default().push(tag);
        }
        let common = self.common_tags()?;
        for (item, tags) in shared {
            let score = tags
                .iter()
                .map(|t| if common.contains(t) { 1 } else { TAG_WEIGHT })
                .sum();
            add(found, item, score, Reason::SharedTags { tags });
        }
        Ok(())
    }

    pub(crate) fn common_tags(&self) -> Result<HashSet<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT t.name FROM item_tags it JOIN tags t ON t.id = it.tag_id
             GROUP BY it.tag_id HAVING count(*) > ?1
             AND count(*) * 5 > (SELECT count(*) FROM items WHERE deleted_at IS NULL)",
        )?;
        let names = stmt.query_map([COMMON_TAG_FLOOR], |r| r.get(0))?;
        Ok(names.collect::<rusqlite::Result<_>>()?)
    }

    fn score_words(&self, source: &Item, found: &mut Scores) -> Result<()> {
        let mut stmt = self.conn.prepare(
            "SELECT item_id, title || ' ' || body FROM items_fts
             WHERE items_fts MATCH ?1 ORDER BY rank LIMIT 100",
        )?;
        let keywords = keywords(&format!("{} {}", source.title, source.body), MAX_KEYWORDS);
        if keywords.is_empty() {
            return Ok(());
        }
        let query = keywords
            .iter()
            .map(|(k, _)| fts_quote(k))
            .collect::<Vec<_>>()
            .join(" OR ");
        let rows = stmt.query_map([query], |r| Ok((r.get(0)?, r.get(1)?)))?;
        for row in rows {
            let (item, text): (String, String) = row?;
            // FTS matches substrings; only whole words count as shared.
            let theirs: HashSet<&str> = words(&text).collect();
            let shared: Vec<String> = keywords
                .iter()
                .filter(|(k, _)| theirs.contains(k.as_str()))
                .map(|(_, original)| original.clone())
                .collect();
            if !shared.is_empty() {
                let score = (WORD_WEIGHT * shared.len() as u32).min(MAX_WORD_SCORE);
                add(found, item, score, Reason::SharedWords { words: shared });
            }
        }
        Ok(())
    }

    fn score_neighbors(&self, linked: &HashSet<String>, found: &mut Scores) -> Result<()> {
        let mut two_away = HashSet::new();
        for id in linked {
            two_away.extend(self.relations(id)?.into_iter().map(|r| r.other.id));
        }
        for item in two_away {
            add(found, item, NEIGHBOR_WEIGHT, Reason::NearLink);
        }
        Ok(())
    }
}

type Scores = HashMap<String, (u32, Vec<Reason>)>;

fn add(found: &mut Scores, item: String, score: u32, reason: Reason) {
    let entry = found.entry(item).or_default();
    entry.0 += score;
    entry.1.push(reason);
}

pub(crate) fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

const STOP_WORDS: &str = "the and for that this with was were are but not you have has had from
    they them their there then than what when where which while will would could should been
    being into about after before over under some such only also just very more most much
    today yesterday tomorrow your his her our its all any can did does how who why
    في من على الى إلى عن مع هذا هذه ذلك تلك التي الذي الذين كان كانت يكون لكن لأن لان
    ثم قد لقد كل بعض غير بين حتى عند عندما بعد قبل أنا انا انت أنت هو هي هم نحن ما لا لم
    لن إن أن ان او أو ولا وما وكان وفي ومن اليوم امبارح النهارده النهاردة بكرة بكره
    مش عشان علشان كده كدا دي ده اللي لما بس برضه برضو حاجة حاجه اوي أوي خالص جدا جداً
    ليه ازاي إزاي فين امتى يعني طيب كمان شوية شويه";

/// Most frequent meaningful words as (normalized, as written).
pub(crate) fn keywords(text: &str, limit: usize) -> Vec<(String, String)> {
    let stop_words = normalize(STOP_WORDS);
    let stop: HashSet<&str> = stop_words.split_whitespace().collect();
    let mut counts: HashMap<String, (usize, usize, String)> = HashMap::new();
    let written =
        text.split(|c: char| !c.is_alphanumeric() && !('\u{064B}'..='\u{065F}').contains(&c));
    for (position, original) in written.enumerate() {
        let key = normalize(original);
        if key.chars().count() < 3
            || stop.contains(key.as_str())
            || key.chars().all(|c| c.is_numeric())
        {
            continue;
        }
        counts
            .entry(key)
            .or_insert_with(|| (0, position, original.to_string()))
            .0 += 1;
    }
    let mut ranked: Vec<_> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.1.1.cmp(&b.1.1)));
    ranked
        .into_iter()
        .take(limit)
        .map(|(key, (_, _, original))| (key, original))
        .collect()
}
