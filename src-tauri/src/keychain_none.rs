//! Android: `keyring` has no Android backend (it falls back to an in-memory mock),
//! so we never use it here. Keys are not remembered in plaintext or memory mocks;
//! the password is asked for unless a native Android Keystore plugin is bridged.
//! Same interface as keychain.rs.
//!
//! See `src-tauri/mobile/android/NolivoKeystore.kt` for the optional native
//! Keystore bridge (AES-GCM, hardware-backed where available, separate from
//! SQLCipher archive encryption).

use nolivo_core::Keys;
use std::path::Path;

#[allow(dead_code)]
pub enum Stored {
    Keys(Keys),
    Nothing,
    Unavailable,
}

pub fn load(_data_dir: &Path) -> Stored {
    Stored::Unavailable
}

pub fn store(_data_dir: &Path, _keys: &Keys) -> Result<(), &'static str> {
    Err("keychain_unavailable")
}

pub fn forget(_data_dir: &Path) -> Result<(), &'static str> {
    Ok(())
}
