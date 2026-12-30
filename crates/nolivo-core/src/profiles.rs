//! Local profiles: independent archives on this computer. No accounts.
//!
//! The first ("default") profile is the app data folder itself, so an archive
//! made before profiles existed stays where it is. Every other profile is a
//! folder of its own under `profiles/`, with its own database, keys, drafts
//! and safety copies. `profiles.json` only holds names and which one is open.

use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub const DEFAULT_PROFILE: &str = "default";
pub(crate) const FOLDER: &str = "profiles";
const REGISTRY: &str = "profiles.json";
const REMOVING: &str = ".removing-";
const MAX_NAME: usize = 60;
const MAX_PROFILES: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    /// `default`, or 32 hexadecimal characters. Also the folder name.
    pub id: String,
    /// Empty only for a default profile the user has not named.
    pub name: String,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    version: u32,
    active: String,
    profiles: Vec<Profile>,
}

/// Only this user may enter the data folder, and so reach anything in it,
/// encrypted or not. Windows keeps the profile's app data private already.
fn keep_private(root: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(root, fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(not(unix))]
    let _ = root;
    Ok(())
}

pub struct Profiles {
    root: PathBuf,
    stored: Stored,
}

fn valid_id(id: &str) -> bool {
    id == DEFAULT_PROFILE || (id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl Profiles {
    /// Reads the list. A missing or damaged list is rebuilt from the folders,
    /// so no archive is ever lost with it.
    pub fn open(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)?;
        keep_private(root)?;
        let read = match fs::read(root.join(REGISTRY)) {
            Ok(bytes) => serde_json::from_slice::<Stored>(&bytes)
                .ok()
                .filter(|s| s.version == 1 && s.profiles.iter().all(|p| valid_id(&p.id))),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        let damaged = read.is_none() && root.join(REGISTRY).exists();
        let mut stored = read.unwrap_or(Stored {
            version: 1,
            active: DEFAULT_PROFILE.into(),
            profiles: Vec::new(),
        });
        if damaged {
            // Kept for inspection.
            let _ = fs::copy(root.join(REGISTRY), root.join("profiles.json.damaged"));
        }
        if !stored.profiles.iter().any(|p| p.id == DEFAULT_PROFILE) {
            stored.profiles.insert(
                0,
                Profile {
                    id: DEFAULT_PROFILE.into(),
                    name: String::new(),
                },
            );
        }
        // Folders the list does not know about are archives all the same.
        if let Ok(entries) = fs::read_dir(root.join(FOLDER)) {
            let mut unknown: Vec<String> = entries
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| valid_id(n) && !stored.profiles.iter().any(|p| p.id == *n))
                .collect();
            unknown.sort();
            for id in unknown {
                let name = format!("Recovered {}", &id[..6.min(id.len())]);
                stored.profiles.push(Profile { id, name });
            }
        }
        if !stored.profiles.iter().any(|p| p.id == stored.active) {
            stored.active = DEFAULT_PROFILE.into();
        }
        let profiles = Self {
            root: root.to_path_buf(),
            stored,
        };
        if damaged {
            profiles.save()?;
        }
        profiles.finish_removals();
        Ok(profiles)
    }

    pub fn list(&self) -> &[Profile] {
        &self.stored.profiles
    }

    pub fn active(&self) -> &str {
        &self.stored.active
    }

    /// Where a profile keeps its archive.
    pub fn folder(&self, id: &str) -> Result<PathBuf> {
        if !self.stored.profiles.iter().any(|p| p.id == id) {
            return Err(Error::NotFound("profile".into()));
        }
        Ok(self.folder_of(id))
    }

    fn folder_of(&self, id: &str) -> PathBuf {
        if id == DEFAULT_PROFILE {
            self.root.clone()
        } else {
            self.root.join(FOLDER).join(id)
        }
    }

    fn check_name(&self, name: &str, except: Option<&str>) -> Result<String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME || name.chars().any(char::is_control)
        {
            return Err(Error::Invalid("profile_name"));
        }
        let lower = name.to_lowercase();
        if self
            .stored
            .profiles
            .iter()
            .any(|p| Some(p.id.as_str()) != except && p.name.to_lowercase() == lower)
        {
            return Err(Error::Invalid("profile_name_taken"));
        }
        Ok(name.to_string())
    }

    pub fn create(&mut self, name: &str) -> Result<Profile> {
        if self.stored.profiles.len() >= MAX_PROFILES {
            return Err(Error::Invalid("too_many_profiles"));
        }
        let profile = Profile {
            id: uuid::Uuid::new_v4().simple().to_string(),
            name: self.check_name(name, None)?,
        };
        fs::create_dir_all(self.folder_of(&profile.id))?;
        self.stored.profiles.push(profile.clone());
        self.save()?;
        Ok(profile)
    }

    pub fn rename(&mut self, id: &str, name: &str) -> Result<()> {
        let name = self.check_name(name, Some(id))?;
        let profile = self
            .stored
            .profiles
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| Error::NotFound("profile".into()))?;
        profile.name = name;
        self.save()
    }

    pub fn set_active(&mut self, id: &str) -> Result<()> {
        self.folder(id)?;
        self.stored.active = id.to_string();
        self.save()
    }

    /// Permanently removes a profile and its archive. Not the default one, not
    /// the open one, and only when `confirmation` is its exact name.
    pub fn delete(&mut self, id: &str, confirmation: &str) -> Result<()> {
        let index = self
            .stored
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| Error::NotFound("profile".into()))?;
        if id == DEFAULT_PROFILE || id == self.stored.active {
            return Err(Error::Invalid("not_allowed_now"));
        }
        if confirmation != self.stored.profiles[index].name {
            return Err(Error::Invalid("confirmation_mismatch"));
        }
        // Renamed first: from here the profile is gone even if removal stops.
        let folder = self.folder_of(id);
        if folder.exists() {
            let removing = self.root.join(FOLDER).join(format!("{REMOVING}{id}"));
            crate::backup::retrying(|| fs::rename(&folder, &removing))?;
        }
        self.stored.profiles.remove(index);
        self.save()?;
        self.finish_removals();
        Ok(())
    }

    fn finish_removals(&self) {
        let Ok(entries) = fs::read_dir(self.root.join(FOLDER)) else {
            return;
        };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(REMOVING) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }

    fn save(&self) -> Result<()> {
        let bytes =
            serde_json::to_vec_pretty(&self.stored).map_err(|_| Error::Backup("file_error"))?;
        let path = self.root.join(REGISTRY);
        let temporary = self.root.join("profiles.json.new");
        let mut file = fs::File::create(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        crate::backup::retrying(|| fs::rename(&temporary, &path))?;
        crate::backup::sync_directory(&self.root);
        Ok(())
    }
}
