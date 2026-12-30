//! Profiles, and what the interface needs to know about the app itself.
//! Paths are decided here; the web view names a profile by id only.

use crate::{AppState, keychain, open_profile};
use nolivo_core::{Error, Profile};
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::sync::{MutexGuard, PoisonError};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use zeroize::Zeroizing;

type CommandResult<T> = Result<T, &'static str>;

fn code(error: Error) -> &'static str {
    error.code()
}

impl AppState {
    pub fn profiles(&self) -> MutexGuard<'_, nolivo_core::Profiles> {
        self.profiles.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The folder of the open profile.
    pub fn data_dir(&self) -> std::path::PathBuf {
        let profiles = self.profiles();
        profiles
            .folder(profiles.active())
            .unwrap_or_else(|_| self.root.clone())
    }

    fn require_instance(&self) -> CommandResult<()> {
        self.instance_lock
            .as_ref()
            .map(|_| ())
            .ok_or("archive_busy")
    }
}

#[derive(Serialize)]
pub struct ProfileList {
    profiles: Vec<Profile>,
    active: String,
}

#[tauri::command(async)]
pub fn list_profiles(state: State<AppState>) -> ProfileList {
    let profiles = state.profiles();
    ProfileList {
        profiles: profiles.list().to_vec(),
        active: profiles.active().to_string(),
    }
}

#[tauri::command(async)]
pub fn create_profile(state: State<AppState>, name: String) -> CommandResult<Profile> {
    state.require_instance()?;
    state.profiles().create(&name).map_err(code)
}

#[tauri::command(async)]
pub fn rename_profile(state: State<AppState>, id: String, name: String) -> CommandResult<()> {
    state.require_instance()?;
    state.profiles().rename(&id, &name).map_err(code)
}

/// Permanent. The core refuses the default profile, the open one, and a name
/// that was not typed exactly.
#[tauri::command(async)]
pub fn delete_profile(
    state: State<AppState>,
    id: String,
    confirmation: String,
) -> CommandResult<()> {
    state.require_instance()?;
    let mut profiles = state.profiles();
    let folder = profiles.folder(&id).map_err(code)?;
    profiles.delete(&id, &confirmation).map_err(code)?;
    let _ = keychain::forget(&folder);
    Ok(())
}

/// Closes the open archive, with everything derived from it, then opens the
/// other one. The interface reloads afterwards.
#[tauri::command(async)]
pub fn switch_profile(state: State<AppState>, id: String) -> CommandResult<()> {
    state
        .cancel
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .store(true, Ordering::Relaxed);
    // Held throughout, so no command can run between the two archives.
    let mut vault = state.vault()?;
    let previous = state.data_dir();
    let next = {
        let mut profiles = state.profiles();
        let next = profiles.folder(&id).map_err(code)?;
        profiles.set_active(&id).map_err(code)?;
        next
    };
    vault.lock();
    super::library::clear_opened(&previous);
    *state.chosen.lock().unwrap_or_else(PoisonError::into_inner) = None;
    *vault = open_profile(&next);
    Ok(())
}

#[derive(Serialize)]
pub struct ArchiveInfo {
    encrypted: bool,
    /// Where this profile's archive is.
    folder: String,
}

#[tauri::command(async)]
pub fn archive_info(state: State<AppState>) -> CommandResult<ArchiveInfo> {
    let vault = state.vault()?;
    Ok(ArchiveInfo {
        encrypted: vault.encrypted(),
        folder: state.data_dir().display().to_string(),
    })
}

/// The user chose to keep this profile without encryption.
#[tauri::command(async)]
pub fn setup_plain(state: State<AppState>) -> CommandResult<()> {
    let _ = keychain::forget(&state.data_dir());
    state.vault()?.setup_plain().map_err(code)
}

#[tauri::command(async)]
pub fn disable_encryption(state: State<AppState>, password: String) -> CommandResult<()> {
    let password = Zeroizing::new(password);
    let mut vault = state.vault()?;
    vault.decrypt(&password).map_err(code)?;
    let _ = keychain::forget(&state.data_dir());
    Ok(())
}

/// A bug report starts with the version and the system, and nothing from the
/// archive: no names, paths or content.
fn bug_url(by_email: bool) -> String {
    let body = format!(
        "What happened?%0A%0AWhat did you expect?%0A%0ASteps to reproduce:%0A%0A---%0ANolivo {} on {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    )
    .replace(' ', "%20")
    .replace('?', "%3F");
    if by_email {
        format!("mailto:noahworks@proton.me?subject=Nolivo%20bug%20report&body={body}")
    } else {
        format!("https://github.com/Noahener/nolivo/issues/new?body={body}")
    }
}

/// The links of About: credits and bug reports. The web view cannot open any other.
#[tauri::command]
pub fn open_link(app: AppHandle, link: &str) -> CommandResult<()> {
    let bug;
    let url = match link {
        "bug" | "bug_email" => {
            bug = bug_url(link == "bug_email");
            bug.as_str()
        }
        "developer" => "https://github.com/Noahener",
        "repository" => "https://github.com/Noahener/nolivo",
        "email" => "mailto:noahworks@proton.me",
        _ => return Err("invalid_input"),
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| "cannot_open")
}

#[cfg(test)]
mod tests {
    #[test]
    fn bug_links_are_well_formed_and_carry_only_the_version_and_system() {
        for by_email in [false, true] {
            let url = super::bug_url(by_email);
            assert!(!url.contains([' ', '\n']), "{url}");
            assert_eq!(url.matches('?').count(), 1, "{url}");
            assert!(url.ends_with(&format!(
                "Nolivo%20{}%20on%20{}",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS
            )));
        }
    }
}
