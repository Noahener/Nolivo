//! "Keep unlocked on this device": the archive keys in the operating system's
//! secret store (Windows Credential Manager, macOS Keychain, Linux Secret
//! Service). Off unless the user turns it on. Without a secret store the app
//! simply asks for the password.

use keyring::{Entry, Error};
use nolivo_core::Keys;
use std::path::Path;
use zeroize::Zeroizing;

const SERVICE: &str = "com.nolivo.app";

/// One entry per archive folder.
fn entry(data_dir: &Path) -> keyring::Result<Entry> {
    Entry::new(SERVICE, &data_dir.to_string_lossy())
}

pub enum Stored {
    Keys(Keys),
    Nothing,
    Unavailable,
}

pub fn load(data_dir: &Path) -> Stored {
    match entry(data_dir).and_then(|e| e.get_password().map(Zeroizing::new)) {
        Ok(text) => Keys::import(&text).map_or(Stored::Nothing, Stored::Keys),
        Err(Error::NoEntry) => Stored::Nothing,
        Err(_) => Stored::Unavailable,
    }
}

pub fn store(data_dir: &Path, keys: &Keys) -> Result<(), &'static str> {
    entry(data_dir)
        .and_then(|e| e.set_password(&keys.export()))
        .map_err(|_| "keychain_unavailable")
}

pub fn forget(data_dir: &Path) -> Result<(), &'static str> {
    match entry(data_dir).and_then(|e| e.delete_credential()) {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(_) => Err("keychain_unavailable"),
    }
}
