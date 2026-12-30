//! Nolivo core: the local archive (items, tags, relations, search, resurfacing).
//!
//! Rules: no Tauri, no UI, no OS-specific code here. Platform details
//! (paths, keychain, lifecycle) are passed in from the outside.

mod attachments;
mod backup;
mod cipher;
mod db;
mod epub;
mod error;
mod html;
mod item;
mod keys;
mod library;
mod memory;
mod migrations;
mod net;
mod normalize;
mod profiles;
mod relations;
mod resurface;
mod search;
mod transfer;
mod vault;
mod web;

pub use attachments::{Attachment, MAX_ATTACHMENT_BYTES};
pub use backup::{
    BackupInfo, StagedBackup, is_inside, new_token, open_problem, restore_archive, stage_backup,
};
pub use db::Db;
pub use epub::Book;
pub use error::{Error, Result};
pub use item::{DatePrecision, Item, ItemInput};
pub use keys::{Cost, Keys, MIN_PASSWORD_CHARS};
pub use library::{Download, LibraryEntry, MAX_LIBRARY_BYTES, StorageUse, download, link_details};
pub use memory::{HiddenSuggestion, TopicCount, Topics};
pub use net::{Cancel, NetPolicy, normalize_url};
pub use normalize::normalize;
pub use profiles::{DEFAULT_PROFILE, Profile, Profiles};
pub use relations::{Relation, RelationKind};
pub use resurface::{Reason, Suggestion};
pub use transfer::ImportSummary;
pub use vault::{Drafts, Vault};
pub use web::{Capture, CaptureInfo, CaptureProgress, CaptureView, MissingResource, capture};

#[cfg(test)]
mod backup_tests;
#[cfg(test)]
mod cross_tests;
#[cfg(test)]
mod library_tests;
#[cfg(test)]
mod memory_tests;
#[cfg(test)]
mod profile_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod transfer_tests;
#[cfg(test)]
mod vault_tests;
#[cfg(test)]
mod web_tests;
