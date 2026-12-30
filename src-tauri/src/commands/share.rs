//! Incoming items shared from other apps (Android Share Sheet / iOS Share Extension).
//!
//! Shared text is sanitized, length-bounded, and held in memory only until the
//! user chooses what to do with it (save as a web archive page or quick capture).
//! Nothing is saved automatically or sent over the network.

use crate::AppState;
use serde::Serialize;
use std::sync::PoisonError;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};

const MAX_SHARED_BYTES: usize = 128 * 1024;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct SharedItem {
    pub text: String,
    pub url: Option<String>,
    pub received_at: u64,
}

/// Extracts a valid `http://` or `https://` URL if present in shared text.
fn extract_url(text: &str) -> Option<String> {
    for token in text.split_whitespace() {
        let trimmed = token.trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | '[' | ']' | '"' | '\'' | ',' | ';'));
        let lower = trimmed.to_ascii_lowercase();
        if (lower.starts_with("https://") || lower.starts_with("http://"))
            && trimmed.len() <= 4096
            && trimmed.contains('.')
            && !trimmed.chars().any(char::is_whitespace)
        {
            return Some(trimmed.to_string());
        }
    }
    None
}

pub fn parse_shared(raw: &str) -> Option<SharedItem> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return None;
    }
    let bounded = if trimmed.len() > MAX_SHARED_BYTES {
        let mut end = MAX_SHARED_BYTES;
        while !trimmed.is_char_boundary(end) {
            end -= 1;
        }
        &trimmed[..end]
    } else {
        trimmed
    };
    let received_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    Some(SharedItem {
        url: extract_url(bounded),
        text: bounded.to_string(),
        received_at,
    })
}

/// Entry point for platform share intents (Android / iOS native code).
#[allow(dead_code)]
pub fn receive_shared(app: &AppHandle, raw: &str) {
    let Some(item) = parse_shared(raw) else {
        return;
    };
    if let Some(state) = app.try_state::<AppState>() {
        *state.shared.lock().unwrap_or_else(PoisonError::into_inner) = Some(item.clone());
    }
    let _ = app.emit("shared-item", item);
}

#[tauri::command(async)]
pub fn take_shared_item(state: State<AppState>) -> Option<SharedItem> {
    state
        .shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
}

#[cfg(test)]
mod tests {
    use super::parse_shared;

    #[test]
    fn parses_urls_and_plain_text_safely() {
        let link = parse_shared("Check this out: https://example.com/article?a=1\n").unwrap();
        assert_eq!(link.url.as_deref(), Some("https://example.com/article?a=1"));

        let note = parse_shared("Quick idea from another app").unwrap();
        assert_eq!(note.url, None);
        assert_eq!(note.text, "Quick idea from another app");

        assert!(parse_shared("   \n\t  ").is_none());
        assert!(parse_shared("\u{0000}\u{0007}").is_none());
    }

    #[test]
    fn rejects_non_http_schemes_as_urls() {
        let item = parse_shared("javascript:alert(1)").unwrap();
        assert_eq!(item.url, None);
        let file = parse_shared("file:///etc/passwd").unwrap();
        assert_eq!(file.url, None);
    }
}
