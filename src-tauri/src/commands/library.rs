//! The library. Files are picked and read in Rust; long work runs off the
//! interface thread, reports progress and can be cancelled.

use super::web::net_policy;
use crate::{AppState, mobile_files};
use nolivo_core::{Book, Error, Item, LibraryEntry, MAX_LIBRARY_BYTES, StorageUse};
use serde::Serialize;
use std::fs::File;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

type CommandResult<T> = Result<T, &'static str>;

/// Larger files are not loaded into the window; they can be saved or opened.
const MAX_VIEW_BYTES: i64 = 200 * 1024 * 1024;
/// Unencrypted copies made for other applications, inside the app's folder.
const OPENED: &str = "opened";

fn code(error: Error) -> &'static str {
    error.code()
}

#[derive(Clone, Serialize)]
struct Progress {
    resources: usize,
    bytes: u64,
    total: u64,
}

/// At most ten reports a second.
fn reporter(app: AppHandle, resources: usize) -> impl FnMut(u64, u64) {
    let mut last = Instant::now();
    move |bytes, total| {
        if last.elapsed() > Duration::from_millis(100) {
            last = Instant::now();
            let _ = app.emit(
                "task-progress",
                Progress {
                    resources,
                    bytes,
                    total,
                },
            );
        }
    }
}

async fn background<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce(AppHandle) -> CommandResult<T> + Send + 'static,
) -> CommandResult<T> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || work(app))
        .await
        .map_err(|_| "file_error")?
}

#[derive(Serialize)]
pub struct Added {
    added: usize,
    /// Already in the library with the same content.
    duplicates: usize,
    first: Option<String>,
    /// Why it stopped before the last file, if it did.
    problem: Option<&'static str>,
}

#[tauri::command(async)]
pub fn list_library(state: State<AppState>) -> CommandResult<Vec<LibraryEntry>> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    db.library().map_err(code)
}

/// Picks files and adds each as an entry. Files already added stay if a later
/// one fails or is cancelled.
#[tauri::command]
pub async fn add_library_files(app: AppHandle) -> CommandResult<Option<Added>> {
    background(&app, |app| {
        let Some(chosen) = app.dialog().file().blocking_pick_files() else {
            return Ok(None);
        };
        let state = app.state::<AppState>();
        let cancel = state.new_task();
        let mut done = Added {
            added: 0,
            duplicates: 0,
            first: None,
            problem: None,
        };
        for (index, file) in chosen.into_iter().enumerate() {
            let add = || -> CommandResult<(Item, bool)> {
                let staged = mobile_files::stage_input(
                    &app,
                    &state.root,
                    &file,
                    Some(MAX_LIBRARY_BYTES),
                )?;
                let mut source = File::open(&staged.path).map_err(|_| "file_error")?;
                let info = source.metadata().map_err(|_| "file_error")?;
                if !info.is_file() {
                    return Err("file_error");
                }
                if info.len() > MAX_LIBRARY_BYTES {
                    return Err("file_too_large");
                }
                let mut vault = state.vault()?;
                let db = vault.db().ok_or("archive_unavailable")?;
                db.add_library_file(
                    &mut source,
                    &staged.name,
                    "",
                    &cancel,
                    &mut reporter(app.clone(), index + 1),
                )
                .map_err(code)
            };
            match add() {
                Ok((item, duplicate)) => {
                    if duplicate {
                        done.duplicates += 1;
                    } else {
                        done.added += 1;
                    }
                    done.first.get_or_insert(item.id);
                }
                Err(problem) => {
                    done.problem = Some(problem);
                    break;
                }
            }
        }
        Ok(Some(done))
    })
    .await
}

#[derive(Serialize)]
pub struct Saved {
    item: Item,
    duplicate: bool,
}

/// Saves a link. For YouTube the title and channel are asked of the site.
#[tauri::command]
pub async fn add_library_link(app: AppHandle, url: String) -> CommandResult<Saved> {
    background(&app, move |app| {
        let state = app.state::<AppState>();
        state.vault()?.db().ok_or("archive_unavailable")?;
        let (title, author) = nolivo_core::link_details(&url, net_policy(), state.new_task());
        let mut vault = state.vault()?;
        let db = vault.db().ok_or("archive_unavailable")?;
        let (item, duplicate) = db.add_library_link(&url, &title, &author).map_err(code)?;
        Ok(Saved { item, duplicate })
    })
    .await
}

#[tauri::command]
pub async fn download_to_library(app: AppHandle, url: String) -> CommandResult<Saved> {
    background(&app, move |app| {
        let state = app.state::<AppState>();
        state.vault()?.db().ok_or("archive_unavailable")?;
        let cancel = state.new_task();
        let mut report = reporter(app.clone(), 1);
        let file = nolivo_core::download(&url, net_policy(), cancel.clone(), &mut |bytes| {
            report(bytes, 0)
        })
        .map_err(code)?;
        let mut vault = state.vault()?;
        let db = vault.db().ok_or("archive_unavailable")?;
        let (item, duplicate) = db
            .add_library_file(
                &mut Cursor::new(file.bytes),
                &file.name,
                &file.url,
                &cancel,
                &mut |_, _| {},
            )
            .map_err(code)?;
        Ok(Saved { item, duplicate })
    })
    .await
}

#[tauri::command(async)]
pub fn describe_library(
    state: State<AppState>,
    item_id: String,
    author: String,
    source_url: String,
) -> CommandResult<()> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    db.describe_library(&item_id, &author, &source_url)
        .map_err(code)
}

#[tauri::command(async)]
pub fn storage_use(state: State<AppState>) -> CommandResult<StorageUse> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    db.storage_use().map_err(code)
}

/// The bytes of a stored file, checked, for the built-in viewers.
#[tauri::command]
pub async fn read_library_file(app: AppHandle, id: String) -> CommandResult<tauri::ipc::Response> {
    background(&app, move |app| {
        let state = app.state::<AppState>();
        let mut vault = state.vault()?;
        let db = vault.db().ok_or("archive_unavailable")?;
        if db.attachment(&id).map_err(code)?.size > MAX_VIEW_BYTES {
            return Err("too_large_to_view");
        }
        let data = db.attachment_data(&id).map_err(code)?;
        Ok(tauri::ipc::Response::new(data))
    })
    .await
}

#[tauri::command]
pub async fn verify_library_file(app: AppHandle, id: String) -> CommandResult<bool> {
    background(&app, move |app| {
        let state = app.state::<AppState>();
        let mut vault = state.vault()?;
        let db = vault.db().ok_or("archive_unavailable")?;
        db.verify_attachment(&id).map_err(code)
    })
    .await
}

#[tauri::command(async)]
pub fn open_book(state: State<AppState>, id: String) -> CommandResult<Book> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    db.book(&id).map_err(code)
}

#[tauri::command(async)]
pub fn book_chapter(state: State<AppState>, id: String, index: usize) -> CommandResult<String> {
    let mut vault = state.vault()?;
    let db = vault.db().ok_or("archive_unavailable")?;
    db.book_chapter(&id, index).map_err(code)
}

/// The extension a file of this type is opened with. Types that another program
/// might run are not opened at all; they can still be saved by hand.
fn safe_extension(media_type: &str, name: &str) -> Option<String> {
    let known = match media_type {
        "application/pdf" => "pdf",
        "application/epub+zip" => "epub",
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "audio/mpeg" => "mp3",
        "audio/wav" => "wav",
        "audio/flac" => "flac",
        "audio/ogg" => "ogg",
        "audio/mp4" => "m4a",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "video/ogg" => "ogv",
        "video/quicktime" => "mov",
        "video/x-matroska" => "mkv",
        "text/plain" | "text/markdown" => "txt",
        "text/csv" => "csv",
        _ => "",
    };
    if !known.is_empty() {
        return Some(known.into());
    }
    // Office documents without macros.
    let (_, extension) = name.rsplit_once('.')?;
    let extension = extension.to_ascii_lowercase();
    ["docx", "xlsx", "pptx", "odt", "ods", "odp", "rtf"]
        .contains(&extension.as_str())
        .then_some(extension)
}

/// Removes the copies made for other applications. One that is still open may
/// stay until the next time.
pub fn clear_opened(data_dir: &Path) {
    let _ = std::fs::remove_dir_all(data_dir.join(OPENED));
}

fn opened_folder(data_dir: &Path) -> CommandResult<PathBuf> {
    let folder = data_dir.join(OPENED).join(nolivo_core::new_token());
    std::fs::create_dir_all(&folder).map_err(|_| "file_error")?;
    Ok(folder)
}

/// Writes an **unencrypted** copy and hands it to the system. The interface
/// warns before calling this.
#[tauri::command]
pub async fn open_externally(app: AppHandle, id: String) -> CommandResult<()> {
    if cfg!(mobile) {
        return Err("not_on_mobile");
    }
    background(&app, move |app| {
        let state = app.state::<AppState>();
        let file = state
            .vault()?
            .db()
            .ok_or("archive_unavailable")?
            .attachment(&id)
            .map_err(code)?;
        let extension = safe_extension(&file.media_type, &file.name).ok_or("cannot_open_type")?;
        let stem = file.name.rsplit_once('.').map_or(&*file.name, |(s, _)| s);
        let stem: String = stem
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            .take(80)
            .collect();
        let stem = if stem.trim().is_empty() {
            "file"
        } else {
            stem.trim()
        };
        let path = opened_folder(&state.data_dir())?.join(format!("{stem}.{extension}"));
        super::transfer::write_copy(&state, &id, &path)?;
        // Locked while the copy was made: it must not stay.
        if state.vault()?.db().is_none() {
            clear_opened(&state.data_dir());
            return Err("archive_unavailable");
        }
        app.opener()
            .open_path(path.to_string_lossy(), None::<&str>)
            .map_err(|_| "cannot_open")
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::safe_extension;

    #[test]
    fn nothing_that_could_run_is_opened() {
        for (kind, name) in [
            ("application/octet-stream", "a.exe"),
            ("application/octet-stream", "a.sh"),
            ("application/octet-stream", "a.desktop"),
            ("application/octet-stream", "a.html"),
            ("application/octet-stream", "a.docm"),
            ("application/octet-stream", "noextension"),
        ] {
            assert_eq!(safe_extension(kind, name), None, "{name}");
        }
        // The content decides the extension, whatever the name claims.
        assert_eq!(safe_extension("application/pdf", "a.exe").unwrap(), "pdf");
        assert_eq!(
            safe_extension("application/octet-stream", "a.DOCX").unwrap(),
            "docx"
        );
    }
}
