//! Thin commands: parse input, call the core, return the result.
//! No business logic here.

use crate::AppState;
use nolivo_core::{
    Db, HiddenSuggestion, Item, ItemInput, Relation, RelationKind, Suggestion, Topics,
};
use serde::Serialize;
use tauri::State;

/// Cards per Home section, so resurfacing never becomes noise.
const CARD_LIMIT: usize = 3;
const PANEL_LIMIT: usize = 5;
const FORGOTTEN_LIMIT: usize = 6;
const SNOOZE_DAYS: u16 = 7;

/// A stable, content-free error code. Details are never sent or logged.
type CommandResult<T> = Result<T, &'static str>;

fn with_db<T>(
    state: State<AppState>,
    f: impl FnOnce(&mut Db) -> nolivo_core::Result<T>,
) -> CommandResult<T> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    f(db).map_err(|e| e.code())
}

#[derive(Serialize)]
pub struct Home {
    on_this_day: Vec<Suggestion>,
    related_from_past: Vec<Suggestion>,
}

#[tauri::command(async)]
pub fn create_item(state: State<AppState>, input: ItemInput) -> CommandResult<Item> {
    with_db(state, |db| db.create(&input))
}

#[tauri::command(async)]
pub fn update_item(state: State<AppState>, id: String, input: ItemInput) -> CommandResult<Item> {
    with_db(state, |db| db.update(&id, &input))
}

#[tauri::command(async)]
pub fn list_items(state: State<AppState>) -> CommandResult<Vec<Item>> {
    with_db(state, |db| db.list())
}

#[tauri::command(async)]
pub fn recent_items(state: State<AppState>, limit: usize) -> CommandResult<Vec<Item>> {
    with_db(state, |db| db.recent(limit))
}

#[tauri::command(async)]
pub fn list_trash(state: State<AppState>) -> CommandResult<Vec<Item>> {
    with_db(state, |db| db.list_trash())
}

#[tauri::command(async)]
pub fn delete_item(state: State<AppState>, id: String) -> CommandResult<()> {
    with_db(state, |db| db.delete(&id))
}

#[tauri::command(async)]
pub fn restore_item(state: State<AppState>, id: String) -> CommandResult<()> {
    with_db(state, |db| db.restore(&id))
}

#[tauri::command(async)]
pub fn purge_item(state: State<AppState>, id: String) -> CommandResult<()> {
    with_db(state, |db| db.purge(&id))
}

#[tauri::command(async)]
pub fn search_items(state: State<AppState>, query: String) -> CommandResult<Vec<Item>> {
    with_db(state, |db| db.search(&query))
}

#[tauri::command(async)]
pub fn item_relations(state: State<AppState>, id: String) -> CommandResult<Vec<Relation>> {
    with_db(state, |db| db.relations(&id))
}

#[tauri::command(async)]
pub fn link_items(
    state: State<AppState>,
    source: String,
    target: String,
    kind: RelationKind,
) -> CommandResult<()> {
    with_db(state, |db| db.link(&source, &target, kind))
}

#[tauri::command(async)]
pub fn unlink_items(state: State<AppState>, id: String) -> CommandResult<()> {
    with_db(state, |db| db.unlink(&id))
}

#[tauri::command(async)]
pub fn related_items(state: State<AppState>, id: String) -> CommandResult<Vec<Suggestion>> {
    with_db(state, |db| {
        let today = db.today()?;
        db.related(&id, &today, PANEL_LIMIT)
    })
}

#[tauri::command(async)]
pub fn home_cards(state: State<AppState>) -> CommandResult<Home> {
    with_db(state, |db| {
        let today = db.today()?;
        let mut on_this_day = db.on_this_day(&today)?;
        on_this_day.truncate(CARD_LIMIT);
        let related_from_past = db
            .related_from_past(&today, CARD_LIMIT * 2)?
            .into_iter()
            .filter(|s| on_this_day.iter().all(|o| o.item.id != s.item.id))
            .take(CARD_LIMIT)
            .collect();
        Ok(Home {
            on_this_day,
            related_from_past,
        })
    })
}

#[tauri::command(async)]
pub fn snooze_suggestion(state: State<AppState>, id: String) -> CommandResult<()> {
    with_db(state, |db| {
        let today = db.today()?;
        db.snooze_suggestion(&id, &today, SNOOZE_DAYS)
    })
}

#[tauri::command(async)]
pub fn dismiss_suggestion(state: State<AppState>, id: String) -> CommandResult<()> {
    with_db(state, |db| {
        let today = db.today()?;
        db.dismiss_suggestion(&id, &today)
    })
}

#[tauri::command(async)]
pub fn hide_suggestion(state: State<AppState>, id: String) -> CommandResult<()> {
    with_db(state, |db| db.hide_suggestion(&id, None))
}

#[tauri::command(async)]
pub fn undo_suggestion(state: State<AppState>, id: String) -> CommandResult<()> {
    with_db(state, |db| db.undo_suggestion(&id))
}

#[tauri::command(async)]
pub fn record_open(state: State<AppState>, id: String) -> CommandResult<()> {
    with_db(state, |db| db.record_open(&id))
}

#[tauri::command(async)]
pub fn mark_reviewed(state: State<AppState>, id: String) -> CommandResult<()> {
    with_db(state, |db| db.mark_reviewed(&id))
}

#[derive(Serialize)]
pub struct Memory {
    forgotten: Vec<Suggestion>,
    hidden: Vec<HiddenSuggestion>,
}

#[tauri::command(async)]
pub fn memory_page(state: State<AppState>) -> CommandResult<Memory> {
    with_db(state, |db| {
        let today = db.today()?;
        Ok(Memory {
            forgotten: db.forgotten(&today, FORGOTTEN_LIMIT)?,
            hidden: db.hidden_suggestions(&today)?,
        })
    })
}

#[tauri::command(async)]
pub fn memory_topics(state: State<AppState>) -> CommandResult<Topics> {
    with_db(state, |db| db.topics())
}
