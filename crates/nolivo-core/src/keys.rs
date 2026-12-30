//! Key material. Established primitives only:
//!
//! - two random 256-bit keys: one for the database (SQLCipher), one for other
//!   files;
//! - both are wrapped with XChaCha20-Poly1305, once under a key derived from
//!   the password and once under one derived from the recovery key;
//! - derivation is Argon2id.
//!
//! The wrapped form (the "envelope") is not secret. Losing both the password
//! and the recovery key makes the data unrecoverable, by design.

use crate::{Error, Result};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

pub const MIN_PASSWORD_CHARS: usize = 8;
const MAX_PASSWORD_BYTES: usize = 1024;
const FORMAT: u32 = 1;
const RECOVERY_BYTES: usize = 20;
/// Crockford base32: no I, L, O or U, so a written key is hard to misread.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The unlocked keys. Wiped from memory when dropped.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct Keys {
    database: [u8; 32],
    files: [u8; 32],
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Keys(hidden)")
    }
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|_| Error::Backup("no_randomness"))?;
    Ok(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

impl Keys {
    pub fn generate() -> Result<Self> {
        Ok(Self {
            database: random()?,
            files: random()?,
        })
    }

    /// The database key in SQLCipher's raw-key form, so it is not derived again.
    pub(crate) fn sql_key(&self) -> Zeroizing<String> {
        Zeroizing::new(format!("x'{}'", hex(&self.database)))
    }

    /// For the operating system's secret store only.
    pub fn export(&self) -> Zeroizing<String> {
        Zeroizing::new(format!("{}{}", hex(&self.database), hex(&self.files)))
    }

    pub fn import(text: &str) -> Option<Self> {
        let bytes = Zeroizing::new(unhex(text)?);
        Self::from_bytes(&bytes)
    }

    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        Some(Self {
            database: bytes.get(..32)?.try_into().ok()?,
            files: bytes.get(32..)?.try_into().ok()?,
        })
    }

    /// Encrypts a small file. `label` binds the result to its purpose.
    pub(crate) fn seal(&self, label: &str, plain: &[u8]) -> Result<Vec<u8>> {
        let nonce = random::<24>()?;
        let mut out = nonce.to_vec();
        out.extend(encrypt(&self.files, &nonce, label.as_bytes(), plain)?);
        Ok(out)
    }

    pub(crate) fn open_sealed(&self, label: &str, sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        let (nonce, body) = sealed.split_at_checked(24)?;
        decrypt(&self.files, nonce, label.as_bytes(), body)
    }
}

fn encrypt(key: &[u8; 32], nonce: &[u8; 24], aad: &[u8], msg: &[u8]) -> Result<Vec<u8>> {
    XChaCha20Poly1305::new(key.into())
        .encrypt(XNonce::from_slice(nonce), Payload { msg, aad })
        .map_err(|_| Error::Backup("encryption_failed"))
}

fn decrypt(key: &[u8; 32], nonce: &[u8], aad: &[u8], msg: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    if nonce.len() != 24 {
        return None;
    }
    XChaCha20Poly1305::new(key.into())
        .decrypt(XNonce::from_slice(nonce), Payload { msg, aad })
        .ok()
        .map(Zeroizing::new)
}

/// Argon2id cost. Stored with each wrapped key, so it can be raised later.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Cost {
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
}

impl Cost {
    /// About a tenth of a second on a current laptop.
    pub const STANDARD: Cost = Cost {
        memory_kib: 64 * 1024,
        passes: 3,
        lanes: 1,
    };

    /// A file can claim any cost; refuse one that would exhaust the machine.
    fn is_reasonable(self) -> bool {
        (8..=1024 * 1024).contains(&self.memory_kib)
            && (1..=16).contains(&self.passes)
            && (1..=8).contains(&self.lanes)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct Wrapped {
    cost: Cost,
    salt: String,
    nonce: String,
    keys: String,
}

fn derive(secret: &[u8], salt: &[u8], cost: Cost) -> Result<Zeroizing<[u8; 32]>> {
    let damaged = || Error::Backup("keys_damaged");
    if !cost.is_reasonable() {
        return Err(damaged());
    }
    let params =
        Params::new(cost.memory_kib, cost.passes, cost.lanes, Some(32)).map_err(|_| damaged())?;
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(secret, salt, out.as_mut())
        .map_err(|_| damaged())?;
    Ok(out)
}

/// Everything that decides the meaning of a wrapped key is authenticated.
fn aad(purpose: &str, cost: Cost) -> Vec<u8> {
    format!(
        "nolivo:{FORMAT}:{purpose}:{}:{}:{}",
        cost.memory_kib, cost.passes, cost.lanes
    )
    .into_bytes()
}

impl Wrapped {
    fn new(keys: &Keys, purpose: &str, secret: &[u8], cost: Cost) -> Result<Self> {
        let salt = random::<16>()?;
        let nonce = random::<24>()?;
        let kek = derive(secret, &salt, cost)?;
        let mut plain = Zeroizing::new(keys.database.to_vec());
        plain.extend_from_slice(&keys.files);
        Ok(Self {
            cost,
            salt: hex(&salt),
            nonce: hex(&nonce),
            keys: hex(&encrypt(&kek, &nonce, &aad(purpose, cost), &plain)?),
        })
    }

    /// `None` means the secret is wrong (or the wrapped key was altered).
    fn open(&self, purpose: &str, secret: &[u8]) -> Result<Option<Keys>> {
        let damaged = || Error::Backup("keys_damaged");
        let salt = unhex(&self.salt).ok_or_else(damaged)?;
        let nonce = unhex(&self.nonce).ok_or_else(damaged)?;
        let sealed = unhex(&self.keys).ok_or_else(damaged)?;
        let kek = derive(secret, &salt, self.cost)?;
        Ok(decrypt(&kek, &nonce, &aad(purpose, self.cost), &sealed)
            .and_then(|plain| Keys::from_bytes(&plain)))
    }
}

/// The key file: safe to store beside the data and inside backups.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Envelope {
    format: u32,
    password: Wrapped,
    recovery: Wrapped,
}

/// A new recovery key, shown to the user once and never stored.
pub fn new_recovery_key() -> Result<Zeroizing<String>> {
    let bytes = Zeroizing::new(random::<RECOVERY_BYTES>()?);
    let mut text = String::new();
    let (mut buffer, mut bits) = (0u32, 0);
    for &byte in bytes.iter() {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            if !text.is_empty() && text.replace('-', "").len().is_multiple_of(4) {
                text.push('-');
            }
            text.push(ALPHABET[(buffer >> bits) as usize & 31] as char);
        }
    }
    Ok(Zeroizing::new(text))
}

/// Forgives case, spacing, dashes and the letters people confuse with digits.
fn canonical_recovery(typed: &str) -> Zeroizing<String> {
    Zeroizing::new(
        typed
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| match c.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            })
            .collect(),
    )
}

pub(crate) fn same_recovery(expected: &str, typed: &str) -> bool {
    canonical_recovery(expected) == canonical_recovery(typed)
}

pub fn check_new_password(password: &str) -> Result<()> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        Err(Error::Invalid("password_too_short"))
    } else if password.len() > MAX_PASSWORD_BYTES {
        Err(Error::Invalid("password_too_long"))
    } else {
        Ok(())
    }
}

impl Envelope {
    pub fn create(keys: &Keys, password: &str, recovery: &str, cost: Cost) -> Result<Self> {
        check_new_password(password)?;
        Ok(Self {
            format: FORMAT,
            password: Wrapped::new(keys, "password", password.as_bytes(), cost)?,
            recovery: Wrapped::new(
                keys,
                "recovery",
                canonical_recovery(recovery).as_bytes(),
                cost,
            )?,
        })
    }

    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let damaged = || Error::Backup("keys_damaged");
        let envelope: Self = serde_json::from_slice(bytes).map_err(|_| damaged())?;
        if envelope.format > FORMAT {
            return Err(Error::Backup("newer_format"));
        }
        // A damaged file must be seen as damaged, so that the copy is used.
        let sound = |w: &Wrapped| {
            w.cost.is_reasonable()
                && unhex(&w.salt).is_some_and(|b| b.len() == 16)
                && unhex(&w.nonce).is_some_and(|b| b.len() == 24)
                && unhex(&w.keys).is_some_and(|b| b.len() == 64 + 16)
        };
        if !sound(&envelope.password) || !sound(&envelope.recovery) {
            return Err(damaged());
        }
        Ok(envelope)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(|_| Error::Backup("keys_damaged"))
    }

    pub fn with_password(&self, password: &str) -> Result<Keys> {
        if password.len() > MAX_PASSWORD_BYTES {
            return Err(Error::Invalid("wrong_password"));
        }
        self.password
            .open("password", password.as_bytes())?
            .ok_or(Error::Invalid("wrong_password"))
    }

    pub fn with_recovery(&self, recovery: &str) -> Result<Keys> {
        self.recovery
            .open("recovery", canonical_recovery(recovery).as_bytes())?
            .ok_or(Error::Invalid("wrong_recovery_key"))
    }

    /// Either secret, for places that accept what the user remembers.
    pub fn with_secret(&self, secret: &str) -> Result<Keys> {
        match self.with_password(secret) {
            Err(Error::Invalid("wrong_password")) => self
                .with_recovery(secret)
                .map_err(|_| Error::Invalid("wrong_password")),
            other => other,
        }
    }

    /// A new password for the same keys; the recovery key stays valid.
    pub fn change_password(&self, keys: &Keys, password: &str) -> Result<Self> {
        check_new_password(password)?;
        Ok(Self {
            password: Wrapped::new(keys, "password", password.as_bytes(), self.password.cost)?,
            ..self.clone()
        })
    }

    pub fn change_recovery(&self, keys: &Keys, recovery: &str) -> Result<Self> {
        Ok(Self {
            recovery: Wrapped::new(
                keys,
                "recovery",
                canonical_recovery(recovery).as_bytes(),
                self.recovery.cost,
            )?,
            ..self.clone()
        })
    }
}
