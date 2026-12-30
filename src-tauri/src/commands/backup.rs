//! Backup and restore commands. Paths come only from native file pickers
//! opened here; the web view never supplies one.

use crate::{AppState, keychain, mobile_files};
use nolivo_core::{BackupInfo, Error, Vault};
use serde::Serialize;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, FilePath};
use zeroize::Zeroizing;

type CommandResult<T> = Result<T, &'static str>;

const EXTENSION: &str = "nolivo-backup";

#[derive(Serialize)]
pub struct Created {
    path: String,
    info: BackupInfo,
}

#[derive(Serialize)]
pub struct Preview {
    token: String,
    path: String,
    /// Unix milliseconds.
    file_modified: Option<u64>,
    backup: BackupInfo,
    /// `None` when the current archive cannot be read.
    current: Option<BackupInfo>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Choice {
    Ready(Preview),
    /// The current keys cannot open it: ask for its password or recovery key.
    NeedsPassword {
        path: String,
    },
}

#[derive(Serialize)]
pub struct Restored {
    /// Where the replaced archive was saved.
    previous: Option<String>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn code(error: Error) -> &'static str {
    error.code()
}

/// Returns `None` if the user closes the file picker.
// Async, so the blocking dialog does not run on the main thread.
#[tauri::command]
pub async fn create_backup(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<Option<Created>> {
    let stamp = state
        .vault()?
        .db()
        .ok_or("archive_unavailable")?
        .file_stamp()
        .map_err(code)?;
    let Some(chosen) = app
        .dialog()
        .file()
        .set_file_name(format!("nolivo-{stamp}.{EXTENSION}"))
        .add_filter("Nolivo backup", &[EXTENSION])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let mut created_info = None;
    let shown = mobile_files::write_destination(
        &app,
        &state.root,
        &chosen,
        Some(EXTENSION),
        |path| {
            let info = state.vault()?.backup(path).map_err(code)?;
            created_info = Some(info);
            Ok(())
        },
    )?;
    let info = created_info.ok_or("backup_failed")?;
    Ok(Some(Created { path: shown, info }))
}

fn preview(
    vault: &mut Vault,
    path: &Path,
    shown: &str,
    secret: Option<&str>,
) -> CommandResult<Choice> {
    let (token, backup, current) = match vault.stage_restore(path, secret) {
        Ok(staged) => staged,
        Err(e) if e.code() == "backup_needs_password" => {
            return Ok(Choice::NeedsPassword {
                path: shown.to_string(),
            });
        }
        Err(e) => return Err(code(e)),
    };
    let file_modified = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64);
    Ok(Choice::Ready(Preview {
        token,
        path: shown.to_string(),
        file_modified,
        backup,
        current,
    }))
}

fn preview_chosen(
    app: &AppHandle,
    state: &State<'_, AppState>,
    chosen: &FilePath,
    secret: Option<&str>,
) -> CommandResult<Choice> {
    let staged = mobile_files::stage_input(app, &state.root, chosen, None)?;
    let shown = match chosen {
        FilePath::Url(_) => staged.name.clone(),
        FilePath::Path(_) => staged.path.display().to_string(),
    };
    preview(&mut *state.vault()?, &staged.path, &shown, secret)
}

/// Picks and validates a backup. Nothing is changed.
#[tauri::command]
pub async fn choose_backup(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CommandResult<Option<Choice>> {
    *lock(&state.chosen) = None;
    state.vault()?.cancel_restore();
    let Some(chosen) = app
        .dialog()
        .file()
        // `bak` covers the copies made before a schema upgrade.
        .add_filter("Nolivo backup", &[EXTENSION, "bak"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let choice = preview_chosen(&app, &state, &chosen, None)?;
    *lock(&state.chosen) = Some(chosen);
    Ok(Some(choice))
}

/// The picked backup, with its password or recovery key.
#[tauri::command(async)]
pub fn open_chosen_backup(
    app: AppHandle,
    state: State<AppState>,
    secret: String,
) -> CommandResult<Choice> {
    let secret = Zeroizing::new(secret);
    let chosen = lock(&state.chosen).clone().ok_or("no_pending_restore")?;
    preview_chosen(&app, &state, &chosen, Some(&secret))
}

/// Replaces the archive with the backup the user was shown.
#[tauri::command(async)]
pub fn confirm_restore(state: State<AppState>, token: String) -> CommandResult<Restored> {
    let mut vault = state.vault()?;
    let had_keys = vault.keys().is_some();
    let previous = vault.restore(&token).map_err(code)?;
    // Keys taken from the backup replace whatever was remembered.
    if !had_keys {
        let _ = keychain::forget(&state.data_dir());
    }
    *lock(&state.chosen) = None;
    Ok(Restored {
        previous: previous.map(|p| p.display().to_string()),
    })
}

#[tauri::command(async)]
pub fn cancel_restore(state: State<AppState>) -> CommandResult<()> {
    *lock(&state.chosen) = None;
    state.vault()?.cancel_restore();
    Ok(())
}
