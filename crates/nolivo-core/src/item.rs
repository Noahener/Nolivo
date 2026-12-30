use crate::{Error, Result};
use serde::{Deserialize, Serialize};

pub const MAX_TITLE_CHARS: usize = 500;
pub const MAX_BODY_BYTES: usize = 1_000_000;
pub const MAX_TAGS: usize = 20;
pub const MAX_TAG_CHARS: usize = 50;

/// How precisely the user knows when something happened.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DatePrecision {
    Day,
    Month,
    Year,
}

impl DatePrecision {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Month => "month",
            Self::Year => "year",
        }
    }

    pub(crate) fn parse(s: &str) -> Option<Self> {
        match s {
            "day" => Some(Self::Day),
            "month" => Some(Self::Month),
            "year" => Some(Self::Year),
            _ => None,
        }
    }
}

/// Any entry: journal, note, saved web page or library item.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Item {
    pub id: String,
    pub item_type: String,
    pub title: String,
    pub body: String,
    /// Unix milliseconds.
    pub created_at: i64,
    pub modified_at: i64,
    /// `YYYY-MM-DD`, when the event happened. `None` means unknown.
    pub event_date: Option<String>,
    pub event_precision: Option<DatePrecision>,
    /// Date used for ordering: `event_date`, else the local creation date.
    pub timeline_date: String,
    pub deleted_at: Option<i64>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ItemInput {
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub event_date: Option<String>,
    #[serde(default)]
    pub event_precision: Option<DatePrecision>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// "journal" (the default) or "note". Set when created, never changed.
    #[serde(default)]
    pub item_type: Option<String>,
}

impl ItemInput {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.title.trim().is_empty() && self.body.trim().is_empty() {
            return Err(Error::Invalid("empty_entry"));
        }
        if self.title.chars().count() > MAX_TITLE_CHARS {
            return Err(Error::Invalid("title_too_long"));
        }
        if self.body.len() > MAX_BODY_BYTES {
            return Err(Error::Invalid("body_too_long"));
        }
        if self.tags.len() > MAX_TAGS {
            return Err(Error::Invalid("too_many_tags"));
        }
        if self
            .tags
            .iter()
            .any(|t| t.trim().chars().count() > MAX_TAG_CHARS)
        {
            return Err(Error::Invalid("tag_too_long"));
        }
        match self.item_type.as_deref() {
            None | Some("journal") => {}
            // A note is not tied to a date.
            Some("note") if self.event_date.is_none() => {}
            _ => return Err(Error::Invalid("bad_type")),
        }
        match (&self.event_date, self.event_precision) {
            (None, None) => Ok(()),
            (Some(date), Some(_)) if is_valid_date(date) => Ok(()),
            _ => Err(Error::Invalid("bad_date")),
        }
    }
}

/// Strict `YYYY-MM-DD` check, including month lengths and leap years.
pub(crate) fn is_valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    let shape = b.len() == 10
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        });
    if !shape {
        return false;
    }
    let num = |r: std::ops::Range<usize>| s[r].parse::<u32>().unwrap_or(0);
    let (y, m, d) = (num(0..4), num(5..7), num(8..10));
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => return false,
    };
    y >= 1 && (1..=days).contains(&d)
}

pub(crate) fn is_leap(y: u32) -> bool {
    (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400)
}
