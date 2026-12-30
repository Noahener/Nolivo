//! Export, import and attachments. As with backups, every path comes from a
//! native file picker opened here.

use crate::{AppState, mobile_files};
use base64::Engine;
use nolivo_core::{Attachment, Error, ImportSummary, MAX_ATTACHMENT_BYTES};
use serde::Serialize;
use std::io::Read;
use std::sync::PoisonError;
use std::sync::atomic::AtomicBool;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, FilePath};
use zeroize::Zeroizing;

type CommandResult<T> = Result<T, &'static str>;

/// Images larger than this are not previewed.
const MAX_PREVIEW_BYTES: i64 = 10 * 1024 * 1024;

fn code(error: Error) -> &'static str {
    error.code()
}

#[derive(Serialize)]
pub struct Exported {
    path: String,
    entries: usize,
}

/// Unencrypted. The interface warns before calling this.
#[tauri::command]
pub async fn export_package(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<Option<Exported>> {
    let stamp = state
        .vault()?
        .db()
        .ok_or("archive_unavailable")?
        .file_stamp()
        .map_err(code)?;
    let Some(chosen) = app
        .dialog()
        .file()
        .set_file_name(format!("nolivo-export-{stamp}.zip"))
        .add_filter("Zip", &["zip"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let mut entries = 0usize;
    let shown = mobile_files::write_destination(&app, &state.root, &chosen, Some("zip"), |path| {
        entries = state.vault()?.export_package(path).map_err(code)?;
        Ok(())
    })?;
    Ok(Some(Exported {
        path: shown,
        entries,
    }))
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ImportChoice {
    Ready {
        token: String,
        path: String,
        summary: ImportSummary,
    },
    NeedsPassword {
        path: String,
    },
}

fn preview(
    app: &AppHandle,
    state: &State<AppState>,
    chosen: &FilePath,
    secret: Option<&str>,
) -> CommandResult<ImportChoice> {
    let staged = mobile_files::stage_input(app, &state.root, chosen, None)?;
    let shown = match chosen {
        FilePath::Url(_) => staged.name.clone(),
        FilePath::Path(_) => staged.path.display().to_string(),
    };
    match state.vault()?.stage_import(&staged.path, secret) {
        Ok((token, summary)) => Ok(ImportChoice::Ready {
            token,
            path: shown,
            summary,
        }),
        Err(e) if e.code() == "backup_needs_password" => Ok(ImportChoice::NeedsPassword { path: shown }),
        Err(e) => Err(code(e)),
    }
}

/// Picks and checks a package or backup. Nothing is changed.
#[tauri::command]
pub async fn choose_import(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<Option<ImportChoice>> {
    let Some(chosen) = app
        .dialog()
        .file()
        .add_filter("Nolivo export or backup", &["zip", "nolivo-backup"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let choice = preview(&app, &state, &chosen, None)?;
    *state.chosen.lock().unwrap_or_else(PoisonError::into_inner) = Some(chosen);
    Ok(Some(choice))
}

#[tauri::command(async)]
pub fn open_chosen_import(
    app: AppHandle,
    state: State<AppState>,
    secret: String,
) -> CommandResult<ImportChoice> {
    let secret = Zeroizing::new(secret);
    let chosen = state
        .chosen
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .ok_or("no_pending_restore")?;
    preview(&app, &state, &chosen, Some(&secret))
}

#[tauri::command(async)]
pub fn confirm_import(
    state: State<AppState>,
    token: String,
    copy_conflicts: bool,
) -> CommandResult<ImportSummary> {
    state.vault()?.import(&token, copy_conflicts).map_err(code)
}

#[tauri::command(async)]
pub fn cancel_import(state: State<AppState>) -> CommandResult<()> {
    state.vault()?.cancel_import();
    Ok(())
}

#[tauri::command(async)]
pub fn list_attachments(state: State<AppState>, item_id: String) -> CommandResult<Vec<Attachment>> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    db.attachments(&item_id).map_err(code)
}

/// Picks files and adds them. Returns how many were added.
#[tauri::command]
pub async fn add_attachments(
    app: AppHandle,
    state: State<'_, AppState>,
    item_id: String,
) -> CommandResult<usize> {
    let Some(chosen) = app.dialog().file().blocking_pick_files() else {
        return Ok(0);
    };
    let mut added = 0;
    for file in chosen {
        let staged = mobile_files::stage_input(
            &app,
            &state.root,
            &file,
            Some(MAX_ATTACHMENT_BYTES as u64),
        )?;
        let mut bytes = Vec::new();
        std::fs::File::open(&staged.path)
            .and_then(|f| {
                f.take(MAX_ATTACHMENT_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)
            })
            .map_err(|_| "file_error")?;
        let mut vault = state.vault()?;
        let db = vault.db().ok_or("archive_unavailable")?;
        db.attach(&item_id, &staged.name, &bytes).map_err(code)?;
        added += 1;
    }
    Ok(added)
}

/// An image as a data URL, so no decrypted file is ever written to show it.
#[tauri::command(async)]
pub fn preview_attachment(state: State<AppState>, id: String) -> CommandResult<Option<String>> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    let info = db.attachment(&id).map_err(code)?;
    if !info.media_type.starts_with("image/") || info.size > MAX_PREVIEW_BYTES {
        return Ok(None);
    }
    let data = db.attachment_data(&id).map_err(code)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(data);
    Ok(Some(format!("data:{};base64,{encoded}", info.media_type)))
}

/// Streams a stored file to a path that must not exist, and removes it again if
/// it cannot be written whole and checked.
pub(crate) fn write_copy(state: &AppState, id: &str, path: &std::path::Path) -> CommandResult<()> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    // Never over an existing file.
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => "backup_exists",
            _ => "file_error",
        })?;
    let written = db
        .copy_attachment(id, &mut file, &AtomicBool::new(false), &mut |_| {})
        .map_err(code)
        .and_then(|_| file.sync_all().map_err(|_| "file_error"));
    if written.is_err() {
        drop(file);
        let _ = std::fs::remove_file(path);
    }
    written
}

/// Writes an **unencrypted** copy where the user chooses.
#[tauri::command]
pub async fn save_attachment(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> CommandResult<Option<String>> {
    let name = state
        .vault()?
        .db()
        .ok_or("archive_unavailable")?
        .attachment(&id)
        .map_err(code)?
        .name;
    let Some(chosen) = app.dialog().file().set_file_name(name).blocking_save_file() else {
        return Ok(None);
    };
    let shown = mobile_files::write_destination(&app, &state.root, &chosen, None, |path| {
        write_copy(&state, &id, path)
    })?;
    Ok(Some(shown))
}

#[tauri::command(async)]
pub fn remove_attachment(state: State<AppState>, id: String) -> CommandResult<()> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    db.remove_attachment(&id).map_err(code)
}
