//! Saved web pages. The download runs without holding the archive, so the app
//! stays usable and a stopped capture leaves nothing behind.

use crate::AppState;
use nolivo_core::{CaptureInfo, CaptureView, Item, NetPolicy};
use std::sync::PoisonError;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

type CommandResult<T> = Result<T, &'static str>;

/// The app reaches the public internet only. Debug builds can be told to reach
/// a local test server.
pub(crate) fn net_policy() -> NetPolicy {
    NetPolicy {
        allow_local: cfg!(debug_assertions) && std::env::var_os("NOLIVO_ALLOW_LOCAL").is_some(),
    }
}

#[tauri::command]
pub async fn capture_page(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    item_id: Option<String>,
) -> CommandResult<Item> {
    // Fail early if there is nowhere to save it.
    state.vault()?.db().ok_or("archive_unavailable")?;
    let cancel = state.new_task();
    let captured = tauri::async_runtime::spawn_blocking(move || {
        let mut last = Instant::now();
        nolivo_core::capture(&url, net_policy(), cancel, &mut |progress| {
            if last.elapsed() > Duration::from_millis(100) {
                last = Instant::now();
                let _ = app.emit("task-progress", progress);
            }
        })
    })
    .await
    .map_err(|_| "fetch_failed")?
    .map_err(|e| e.code())?;
    state
        .vault()?
        .db()
        .ok_or("archive_unavailable")?
        .save_capture(&captured, item_id.as_deref(), &[])
        .map_err(|e| e.code())
}

/// Stops the running capture or import. Does not wait for the archive.
#[tauri::command(async)]
pub fn cancel_task(state: State<AppState>) {
    state
        .cancel
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .store(true, Ordering::Relaxed);
}

#[tauri::command(async)]
pub fn list_captures(state: State<AppState>, item_id: String) -> CommandResult<Vec<CaptureInfo>> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    db.captures(&item_id).map_err(|e| e.code())
}

#[tauri::command(async)]
pub fn view_capture(
    state: State<AppState>,
    id: String,
    reading: bool,
) -> CommandResult<CaptureView> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    db.capture_view(&id, reading).map_err(|e| e.code())
}

#[tauri::command(async)]
pub fn remove_capture(state: State<AppState>, id: String) -> CommandResult<()> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    db.remove_capture(&id).map_err(|e| e.code())
}
