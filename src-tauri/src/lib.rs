mod commands;
#[cfg_attr(target_os = "android", path = "keychain_none.rs")]
mod keychain;
mod mobile_files;

use nolivo_core::{Cancel, Profiles, Vault};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use tauri::Manager;
use tauri_plugin_dialog::FilePath;

pub struct AppState {
    /// Writes are transactional, so a panic does not leave it inconsistent.
    vault: Mutex<Vault>,
    /// The backup or import file the user picked, kept while its password is asked for.
    pub chosen: Mutex<Option<FilePath>>,
    /// Incoming URL or text shared from another app via the OS Share Sheet.
    pub shared: Mutex<Option<commands::share::SharedItem>>,
    /// The app data folder. Every profile's files are inside it.
    pub root: PathBuf,
    profiles: Mutex<Profiles>,
    /// Set to stop the page capture or file import that is running.
    pub cancel: Mutex<Cancel>,
    /// Held while the app runs, so only one copy uses the archive.
    pub instance_lock: Option<File>,
}

impl AppState {
    /// A fresh stop signal for a long operation that is about to start.
    pub fn new_task(&self) -> Cancel {
        let cancel = Cancel::default();
        *self.cancel.lock().unwrap_or_else(PoisonError::into_inner) = cancel.clone();
        cancel
    }

    /// The archive, unless another copy of the app has it.
    pub fn vault(&self) -> Result<MutexGuard<'_, Vault>, &'static str> {
        if self.instance_lock.is_none() {
            return Err("archive_busy");
        }
        Ok(self.vault.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// A profile's archive as it is at the start: leftovers removed, and unlocked
/// only if its keys were remembered.
fn open_profile(dir: &Path) -> Vault {
    let mut vault = Vault::new(dir);
    vault.tidy();
    commands::library::clear_opened(dir);
    // Only here, so that locking by hand stays locked.
    if vault.status() == "locked"
        && let keychain::Stored::Keys(keys) = keychain::load(dir)
    {
        // On failure the password is asked for.
        let _ = vault.unlock_with_keys(keys);
    }
    vault
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Native file pickers, used from Rust only: the web view gets no file access.
        .plugin(tauri_plugin_dialog::init())
        // Rust-only access to Android content:// URIs and iOS security-scoped URLs.
        // No fs capability is granted to the web view.
        .plugin(tauri_plugin_fs::init())
        // Opens a file in another application, from Rust only and when asked.
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // Platform-specific part: where the archive lives.
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            mobile_files::clear_staging(&dir);
            // A phone runs one copy of an app, and not every Android version
            // supports the file lock, which would then keep the archive closed.
            let lock = File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join("nolivo.lock"))?;
            let instance_lock = (cfg!(mobile) || lock.try_lock().is_ok()).then_some(lock);
            let profiles = Profiles::open(&dir)?;
            let vault = if instance_lock.is_some() {
                // No profile keeps a half-made readable copy until it is opened.
                for profile in profiles.list() {
                    let folder = profiles.folder(&profile.id)?;
                    Vault::new(&folder).tidy();
                    commands::library::clear_opened(&folder);
                }
                open_profile(&profiles.folder(profiles.active())?)
            } else {
                Vault::new(&dir)
            };
            app.manage(AppState {
                vault: Mutex::new(vault),
                chosen: Mutex::new(None),
                shared: Mutex::new(None),
                root: dir,
                profiles: Mutex::new(profiles),
                cancel: Mutex::default(),
                instance_lock,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::library::list_library,
            commands::library::add_library_files,
            commands::library::add_library_link,
            commands::library::download_to_library,
            commands::library::describe_library,
            commands::library::storage_use,
            commands::library::read_library_file,
            commands::library::verify_library_file,
            commands::library::open_book,
            commands::library::book_chapter,
            commands::library::open_externally,
            commands::web::capture_page,
            commands::web::cancel_task,
            commands::web::list_captures,
            commands::web::view_capture,
            commands::web::remove_capture,
            commands::items::create_item,
            commands::items::update_item,
            commands::items::list_items,
            commands::items::recent_items,
            commands::items::list_trash,
            commands::items::delete_item,
            commands::items::restore_item,
            commands::items::purge_item,
            commands::items::search_items,
            commands::items::item_relations,
            commands::items::link_items,
            commands::items::unlink_items,
            commands::items::related_items,
            commands::items::home_cards,
            commands::items::snooze_suggestion,
            commands::items::hide_suggestion,
            commands::items::undo_suggestion,
            commands::items::record_open,
            commands::items::mark_reviewed,
            commands::items::memory_page,
            commands::items::memory_topics,
            commands::items::dismiss_suggestion,
            commands::backup::create_backup,
            commands::backup::choose_backup,
            commands::backup::open_chosen_backup,
            commands::backup::confirm_restore,
            commands::backup::cancel_restore,
            commands::transfer::export_package,
            commands::transfer::choose_import,
            commands::transfer::open_chosen_import,
            commands::transfer::confirm_import,
            commands::transfer::cancel_import,
            commands::transfer::list_attachments,
            commands::transfer::add_attachments,
            commands::transfer::preview_attachment,
            commands::transfer::save_attachment,
            commands::transfer::remove_attachment,
            commands::profiles::list_profiles,
            commands::profiles::create_profile,
            commands::profiles::rename_profile,
            commands::profiles::delete_profile,
            commands::profiles::switch_profile,
            commands::profiles::archive_info,
            commands::profiles::setup_plain,
            commands::profiles::disable_encryption,
            commands::profiles::open_link,
            commands::window::set_window_theme,
            commands::window::toggle_fullscreen,
            commands::share::take_shared_item,
            commands::security::archive_status,
            commands::security::setup_begin,
            commands::security::setup_confirm,
            commands::security::unlock,
            commands::security::recover,
            commands::security::lock_archive,
            commands::security::change_password,
            commands::security::recovery_begin,
            commands::security::recovery_confirm,
            commands::security::keychain_status,
            commands::security::set_remember,
            commands::security::set_aside,
            commands::security::plaintext_files,
            commands::security::delete_plaintext_files,
            commands::security::drafts,
            commands::security::set_draft,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
