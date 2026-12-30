//! Safe file staging for mobile and desktop file pickers.
//!
//! On desktop, pickers yield regular filesystem paths.
//! On Android, pickers yield `content://` URIs that must be resolved via
//! `tauri-plugin-fs` (`ContentResolver.openFileDescriptor`) without broad
//! storage permissions. On iOS, pickers yield security-scoped `file://` URLs.
//!
//! Any staged copy lives inside app-private `mobile-staging/` and is deleted
//! on drop, on lock, on profile switch, and at startup.

use nolivo_core::is_inside;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use tauri_plugin_dialog::FilePath;
use tauri_plugin_fs::{FsExt, OpenOptions as FsOpenOptions};
use uuid::Uuid;

pub const STAGING_DIR: &str = "mobile-staging";

/// Removes any temporary staged copies left behind by an interrupted operation.
pub fn clear_staging(root: &Path) {
    let _ = fs::remove_dir_all(root.join(STAGING_DIR));
}

/// A readable local file path obtained from a picker. Temporary staged copies
/// are removed automatically when this value is dropped.
pub struct StagedInput {
    pub path: PathBuf,
    pub name: String,
    temp: Option<PathBuf>,
}

impl Drop for StagedInput {
    fn drop(&mut self) {
        if let Some(temp) = &self.temp {
            let _ = fs::remove_file(temp);
        }
    }
}

fn ensure_staging_dir(root: &Path) -> Result<PathBuf, &'static str> {
    let dir = root.join(STAGING_DIR);
    fs::create_dir_all(&dir).map_err(|_| "file_error")?;
    Ok(dir)
}

/// Best-effort filename extracted from a `content://` or `file://` URL.
pub fn url_display_name(raw: &str) -> String {
    let without_query = raw.split(['?', '#']).next().unwrap_or(raw);
    let last = without_query.rsplit('/').next().unwrap_or("");
    let decoded = percent_decode(last);
    // Android document URIs often encode a colon prefix like `primary:Docs/note.pdf`.
    let clean = decoded.rsplit([':', '/']).next().unwrap_or(&decoded);
    let sanitized: String = clean
        .chars()
        .filter(|c| !c.is_control() && *c != '\0')
        .take(200)
        .collect();
    if sanitized.trim().is_empty() {
        "file".to_string()
    } else {
        sanitized.trim().to_string()
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push((h << 4) | l);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn safe_temp_ext(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext)
        .filter(|ext| {
            !ext.is_empty()
                && ext.len() <= 16
                && ext
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
        .map(|ext| format!(".{}", ext.to_ascii_lowercase()))
        .unwrap_or_default()
}

/// Resolves a picker result into a local readable path. Regular paths are used
/// in place; `content://` and security-scoped URLs are streamed into private staging.
pub fn stage_input(
    app: &AppHandle,
    root: &Path,
    chosen: &FilePath,
    max_bytes: Option<u64>,
) -> Result<StagedInput, &'static str> {
    match chosen {
        FilePath::Path(path) => {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "file".to_string());
            Ok(StagedInput {
                path: path.clone(),
                name,
                temp: None,
            })
        }
        FilePath::Url(url) if url.scheme() == "file" && !cfg!(target_os = "ios") => {
            let path = url.to_file_path().map_err(|_| "file_error")?;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "file".to_string());
            Ok(StagedInput {
                path,
                name,
                temp: None,
            })
        }
        FilePath::Url(url) => {
            let name = url_display_name(url.as_str());
            let mut opts = FsOpenOptions::new();
            opts.read(true);
            let mut source = app.fs().open(chosen.clone(), opts).map_err(|_| "file_error")?;
            let dir = ensure_staging_dir(root)?;
            let temp_path = dir.join(format!("{}{}", Uuid::new_v4(), safe_temp_ext(&name)));
            let copied = (|| -> Result<(), &'static str> {
                let mut target = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&temp_path)
                    .map_err(|_| "file_error")?;
                if let Some(limit) = max_bytes {
                    let written = io::copy(&mut (&mut source).take(limit + 1), &mut target)
                        .map_err(|_| "file_error")?;
                    if written > limit {
                        return Err("file_too_large");
                    }
                } else {
                    io::copy(&mut source, &mut target).map_err(|_| "file_error")?;
                }
                target.sync_all().map_err(|_| "file_error")?;
                Ok(())
            })();
            drop(source);
            #[cfg(target_os = "ios")]
            {
                let _ = app.fs().stop_accessing_security_scoped_resource(chosen.clone());
            }
            if let Err(err) = copied {
                let _ = fs::remove_file(&temp_path);
                return Err(err);
            }
            Ok(StagedInput {
                path: temp_path.clone(),
                name,
                temp: Some(temp_path),
            })
        }
    }
}

/// Calls `writer` with a local file path to populate, then either leaves the
/// desktop file in place or streams the staged output to a mobile URI.
/// Refuses destinations inside the app data folder.
pub fn write_destination(
    app: &AppHandle,
    root: &Path,
    chosen: &FilePath,
    default_ext: Option<&str>,
    writer: impl FnOnce(&Path) -> Result<(), &'static str>,
) -> Result<String, &'static str> {
    match chosen {
        FilePath::Path(raw) => {
            let mut path = raw.clone();
            if path.extension().is_none()
                && let Some(ext) = default_ext
            {
                path.set_extension(ext);
            }
            if is_inside(&path, root) {
                return Err("backup_location");
            }
            writer(&path)?;
            Ok(path.display().to_string())
        }
        FilePath::Url(url) if url.scheme() == "file" && !cfg!(target_os = "ios") => {
            let mut path = url.to_file_path().map_err(|_| "file_error")?;
            if path.extension().is_none()
                && let Some(ext) = default_ext
            {
                path.set_extension(ext);
            }
            if is_inside(&path, root) {
                return Err("backup_location");
            }
            writer(&path)?;
            Ok(path.display().to_string())
        }
        FilePath::Url(url) => {
            let shown = url_display_name(url.as_str());
            let dir = ensure_staging_dir(root)?;
            let ext = default_ext.map(|e| format!(".{e}")).unwrap_or_default();
            let temp_path = dir.join(format!("{}{ext}", Uuid::new_v4()));
            let result = writer(&temp_path).and_then(|()| {
                let mut opts = FsOpenOptions::new();
                opts.read(false).write(true).create(true).truncate(true);
                let mut target = app.fs().open(chosen.clone(), opts).map_err(|_| "file_error")?;
                let mut source = File::open(&temp_path).map_err(|_| "file_error")?;
                io::copy(&mut source, &mut target).map_err(|_| "file_error")?;
                target.sync_all().map_err(|_| "file_error")?;
                Ok(())
            });
            let _ = fs::remove_file(&temp_path);
            #[cfg(target_os = "ios")]
            {
                let _ = app.fs().stop_accessing_security_scoped_resource(chosen.clone());
            }
            result?;
            Ok(shown)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{percent_decode, safe_temp_ext, url_display_name};

    #[test]
    fn extracts_clean_names_from_content_and_file_uris() {
        assert_eq!(
            url_display_name("content://com.android.externalstorage.documents/document/primary%3ADocuments%2Fnotes.pdf"),
            "notes.pdf"
        );
        assert_eq!(
            url_display_name("content://provider/item/42?mode=r"),
            "42"
        );
        assert_eq!(url_display_name("file:///tmp/my%20backup.nolivo-backup"), "my backup.nolivo-backup");
        assert_eq!(url_display_name(""), "file");
        assert_eq!(percent_decode("hello%20world"), "hello world");
        assert_eq!(safe_temp_ext("archive.NOLIVO-BACKUP"), ".nolivo-backup");
        assert_eq!(safe_temp_ext("noext"), "");
    }
}
