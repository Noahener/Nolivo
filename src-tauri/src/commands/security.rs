//! Setup, unlock, lock, recovery and drafts. Secrets arrive as arguments and
//! are wiped when the command ends; nothing here logs or returns them, except
//! a new recovery key, which the user has to see once.
//!
//! Deriving a key takes a moment, so those commands are async.

use crate::{AppState, keychain};
use nolivo_core::{Drafts, Error};
use serde::Serialize;
use tauri::State;
use zeroize::Zeroizing;

type CommandResult<T> = Result<T, &'static str>;

fn code(error: Error) -> &'static str {
    error.code()
}

#[tauri::command(async)]
pub fn archive_status(state: State<AppState>) -> &'static str {
    match state.vault() {
        Ok(mut vault) => vault.status(),
        Err(busy) => busy,
    }
}

#[tauri::command(async)]
pub fn setup_begin(state: State<AppState>) -> CommandResult<String> {
    let recovery = state.vault()?.setup_begin().map_err(code)?;
    Ok(recovery.to_string())
}

#[tauri::command(async)]
pub fn setup_confirm(
    state: State<AppState>,
    password: String,
    confirmation: String,
) -> CommandResult<()> {
    let password = Zeroizing::new(password);
    // A new archive: keys remembered for an earlier one are useless.
    let _ = keychain::forget(&state.data_dir());
    state
        .vault()?
        .setup_confirm(&password, &confirmation)
        .map_err(code)
}

/// `remember` keeps the keys in the secret store for the next start. Returns
/// `false` if that was asked for and could not be done.
#[tauri::command(async)]
pub fn unlock(state: State<AppState>, password: String, remember: bool) -> CommandResult<bool> {
    let password = Zeroizing::new(password);
    let mut vault = state.vault()?;
    vault.unlock(&password).map_err(code)?;
    if !remember {
        let _ = keychain::forget(&state.data_dir());
        return Ok(true);
    }
    Ok(vault
        .keys()
        .is_some_and(|keys| keychain::store(&state.data_dir(), keys).is_ok()))
}

#[tauri::command(async)]
pub fn recover(state: State<AppState>, recovery: String, password: String) -> CommandResult<()> {
    let (recovery, password) = (Zeroizing::new(recovery), Zeroizing::new(password));
    state.vault()?.recover(&recovery, &password).map_err(code)
}

#[tauri::command(async)]
pub fn lock_archive(state: State<AppState>) -> CommandResult<()> {
    state.vault()?.lock();
    super::library::clear_opened(&state.data_dir());
    crate::mobile_files::clear_staging(&state.root);
    *state.chosen.lock().unwrap_or_else(|e| e.into_inner()) = None;
    Ok(())
}

#[tauri::command(async)]
pub fn change_password(state: State<AppState>, current: String, new: String) -> CommandResult<()> {
    let (current, new) = (Zeroizing::new(current), Zeroizing::new(new));
    state.vault()?.change_password(&current, &new).map_err(code)
}

#[tauri::command(async)]
pub fn recovery_begin(state: State<AppState>, password: String) -> CommandResult<String> {
    let password = Zeroizing::new(password);
    let recovery = state.vault()?.recovery_begin(&password).map_err(code)?;
    Ok(recovery.to_string())
}

#[tauri::command(async)]
pub fn recovery_confirm(state: State<AppState>, confirmation: String) -> CommandResult<()> {
    state.vault()?.recovery_confirm(&confirmation).map_err(code)
}

#[derive(Serialize)]
pub struct Keychain {
    available: bool,
    remembered: bool,
}

#[tauri::command(async)]
pub fn keychain_status(state: State<AppState>) -> Keychain {
    let stored = keychain::load(&state.data_dir());
    Keychain {
        available: !matches!(stored, keychain::Stored::Unavailable),
        remembered: matches!(stored, keychain::Stored::Keys(_)),
    }
}

#[tauri::command(async)]
pub fn set_remember(state: State<AppState>, enabled: bool) -> CommandResult<()> {
    if !enabled {
        return keychain::forget(&state.data_dir());
    }
    let vault = state.vault()?;
    let keys = vault.keys().ok_or("archive_unavailable")?;
    keychain::store(&state.data_dir(), keys)
}

/// Moves an unusable archive into the safety folder and returns where.
#[tauri::command(async)]
pub fn set_aside(state: State<AppState>) -> CommandResult<String> {
    let folder = state.vault()?.set_aside().map_err(code)?;
    let _ = keychain::forget(&state.data_dir());
    Ok(folder.display().to_string())
}

#[tauri::command(async)]
pub fn plaintext_files(state: State<AppState>) -> CommandResult<Vec<String>> {
    let files = state.vault()?.plaintext_files();
    Ok(files.iter().map(|p| p.display().to_string()).collect())
}

/// Returns how many could not be deleted.
#[tauri::command(async)]
pub fn delete_plaintext_files(state: State<AppState>) -> CommandResult<usize> {
    state.vault()?.delete_plaintext_files().map_err(code)
}

#[tauri::command(async)]
pub fn drafts(state: State<AppState>) -> CommandResult<Drafts> {
    state.vault()?.drafts().map_err(code)
}

// Not async: writes must happen in the order the text was typed.
#[tauri::command(async)]
pub fn set_draft(state: State<AppState>, name: String, value: Option<String>) -> CommandResult<()> {
    state
        .vault()?
        .set_draft(&name, value.as_deref())
        .map_err(code)
}
