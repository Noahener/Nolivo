//! Every path that touches keys, on synthetic data only.

use crate::keys::{self, Envelope};
use crate::{Cost, Db, Error, ItemInput, Keys, Vault};
use std::fs;
use std::path::{Path, PathBuf};

const CHEAP: Cost = Cost {
    memory_kib: 8,
    passes: 1,
    lanes: 1,
};
const PASSWORD: &str = "correct horse 1";
const OTHER: &str = "battery staple 2";
const SECRET_TEXT: &str = "zebrafinch-marker ملاحظة سرية";

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("nolivo-vault-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn entry(title: &str) -> ItemInput {
    ItemInput {
        title: title.into(),
        body: SECRET_TEXT.into(),
        event_date: None,
        event_precision: None,
        tags: vec!["سفر".into()],
        ..Default::default()
    }
}

fn last_group(recovery: &str) -> String {
    recovery.rsplit('-').next().unwrap().to_string()
}

fn vault(dir: &Path) -> Vault {
    Vault::with_cost(dir, CHEAP)
}

/// First run. Returns the open vault and its recovery key.
fn create(dir: &Path) -> (Vault, String) {
    let mut v = vault(dir);
    assert_eq!(v.status(), "new");
    let recovery = v.setup_begin().unwrap().to_string();
    v.setup_confirm(PASSWORD, &last_group(&recovery)).unwrap();
    (v, recovery)
}

fn add(v: &mut Vault, title: &str) {
    v.db().unwrap().create(&entry(title)).unwrap();
}

fn titles(v: &mut Vault) -> Vec<String> {
    let mut all: Vec<String> = v
        .db()
        .unwrap()
        .list()
        .unwrap()
        .into_iter()
        .map(|i| i.title)
        .collect();
    all.sort();
    all
}

/// Every file under `dir`.
fn files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        if entry.path().is_dir() {
            found.extend(files(&entry.path()));
        } else {
            found.push(entry.path());
        }
    }
    found
}

fn assert_nothing_readable(dir: &Path, needles: &[&str]) {
    for file in files(dir) {
        let bytes = fs::read(&file).unwrap();
        for needle in needles {
            assert!(
                !bytes.windows(needle.len()).any(|w| w == needle.as_bytes()),
                "{needle:?} is readable in {}",
                file.display()
            );
        }
    }
}

fn code<T>(result: crate::Result<T>) -> &'static str {
    match result {
        Ok(_) => "ok",
        Err(e) => e.code(),
    }
}

/// An unencrypted archive as 0.3 left it.
fn plaintext_archive(dir: &Path) {
    let mut db = Db::open(&dir.join("nolivo.db")).unwrap();
    db.create(&entry("old one")).unwrap();
    let second = db.create(&entry("old two")).unwrap();
    db.delete(&second.id).unwrap();
}

#[test]
fn first_run_creates_an_encrypted_archive_that_reopens_with_the_password() {
    let dir = Folder::new();
    let (mut v, recovery) = create(&dir.0);
    add(&mut v, "private title");
    v.set_draft("quick", Some(SECRET_TEXT)).unwrap();
    assert_eq!(v.status(), "ready");
    let compact = recovery.replace('-', "");
    assert_eq!(compact.len(), 32);
    assert_nothing_readable(
        &dir.0,
        &[
            "zebrafinch-marker",
            "private title",
            "SQLite format 3",
            PASSWORD,
            &recovery,
            &compact,
        ],
    );

    v.lock();
    assert_eq!(v.status(), "locked");
    assert!(v.db().is_none());
    assert_eq!(code(v.drafts()), "archive_unavailable");
    assert_eq!(code(v.backup(&dir.0.join("x"))), "archive_unavailable");

    let mut v = vault(&dir.0);
    assert_eq!(code(v.unlock("wrong password")), "wrong_password");
    assert_eq!(v.status(), "locked");
    v.unlock(PASSWORD).unwrap();
    assert_eq!(titles(&mut v), ["private title"]);
    assert_eq!(v.drafts().unwrap()["quick"], SECRET_TEXT);
}

#[test]
fn setup_needs_the_recovery_key_to_be_confirmed() {
    let dir = Folder::new();
    let mut v = vault(&dir.0);
    assert_eq!(code(v.setup_confirm(PASSWORD, "ABCD")), "not_allowed_now");
    let recovery = v.setup_begin().unwrap();
    assert_eq!(
        code(v.setup_confirm(PASSWORD, "!!!!")),
        "recovery_not_confirmed"
    );
    assert_eq!(
        code(v.setup_confirm("short", &last_group(&recovery))),
        "password_too_short"
    );
    // Nothing was written.
    assert!(files(&dir.0).is_empty());
    assert_eq!(v.status(), "new");
}

#[test]
fn the_recovery_key_unlocks_on_its_own_and_sets_a_new_password() {
    let dir = Folder::new();
    let (mut v, recovery) = create(&dir.0);
    add(&mut v, "kept");
    v.lock();
    assert_eq!(code(v.recover("0000-0000", OTHER)), "wrong_recovery_key");
    assert_eq!(code(v.recover(PASSWORD, OTHER)), "wrong_recovery_key");
    assert_eq!(v.status(), "locked");
    // Typed loosely: lower case, spaces instead of dashes.
    v.recover(&recovery.to_lowercase().replace('-', " "), OTHER)
        .unwrap();
    assert_eq!(titles(&mut v), ["kept"]);
    v.lock();
    assert_eq!(code(v.unlock(PASSWORD)), "wrong_password");
    v.unlock(OTHER).unwrap();
}

#[test]
fn changing_secrets_rewraps_the_key_without_rewriting_the_archive() {
    let dir = Folder::new();
    let (mut v, old_recovery) = create(&dir.0);
    add(&mut v, "kept");
    let database = fs::read(v.db_path()).unwrap();

    assert_eq!(
        code(v.change_password("nope nope", OTHER)),
        "wrong_password"
    );
    v.change_password(PASSWORD, OTHER).unwrap();
    assert_eq!(code(v.recovery_begin(PASSWORD)), "wrong_password");
    let new_recovery = v.recovery_begin(OTHER).unwrap();
    assert_eq!(code(v.recovery_confirm("!!!!")), "recovery_not_confirmed");
    v.recovery_confirm(&last_group(&new_recovery)).unwrap();
    assert_eq!(fs::read(v.db_path()).unwrap(), database);

    // A backup made now carries the new secrets.
    let out = Folder::new();
    let backup = out.0.join("after.nolivo-backup");
    v.backup(&backup).unwrap();
    v.lock();
    assert_eq!(code(v.unlock(PASSWORD)), "wrong_password");
    v.unlock(OTHER).unwrap();
    v.lock();
    assert_eq!(
        code(v.recover(&old_recovery, PASSWORD)),
        "wrong_recovery_key"
    );
    v.recover(&new_recovery, PASSWORD).unwrap();

    let fresh = Folder::new();
    let mut other = vault(&fresh.0);
    assert_eq!(
        code(other.stage_restore(&backup, Some(&old_recovery))),
        "wrong_password"
    );
    other.stage_restore(&backup, Some(&new_recovery)).unwrap();
}

#[test]
fn either_key_wrapping_survives_damage_to_the_other() {
    let keys = Keys::generate().unwrap();
    let recovery = keys::new_recovery_key().unwrap();
    let envelope = Envelope::create(&keys, PASSWORD, &recovery, CHEAP).unwrap();
    let mut json: serde_json::Value =
        serde_json::from_slice(&envelope.to_bytes().unwrap()).unwrap();
    json["password"]["keys"] = "00".repeat(80).into();
    let damaged = Envelope::parse(&serde_json::to_vec(&json).unwrap()).unwrap();
    assert_eq!(code(damaged.with_password(PASSWORD)), "wrong_password");
    assert_eq!(
        *damaged.with_recovery(&recovery).unwrap().export(),
        *keys.export()
    );

    // The cost is authenticated, and an absurd one is refused outright.
    let mut json: serde_json::Value =
        serde_json::from_slice(&envelope.to_bytes().unwrap()).unwrap();
    json["password"]["cost"]["passes"] = 2.into();
    let altered = Envelope::parse(&serde_json::to_vec(&json).unwrap()).unwrap();
    assert_eq!(code(altered.with_password(PASSWORD)), "wrong_password");
    json["password"]["cost"]["memory_kib"] = u32::MAX.into();
    let absurd = Envelope::parse(&serde_json::to_vec(&json).unwrap());
    assert_eq!(code(absurd), "keys_damaged");
}

#[test]
fn remembered_keys_unlock_only_their_own_archive() {
    let dir = Folder::new();
    let (mut v, _) = create(&dir.0);
    let stored = v.keys().unwrap().export();
    v.lock();
    assert_eq!(
        code(v.unlock_with_keys(Keys::generate().unwrap())),
        "wrong_password"
    );
    v.unlock_with_keys(Keys::import(&stored).unwrap()).unwrap();
    assert!(Keys::import("zz").is_none());
    assert!(!format!("{:?}", v.keys()).contains(&stored[..16]));
}

#[test]
fn a_plaintext_archive_is_converted_without_loss() {
    let dir = Folder::new();
    plaintext_archive(&dir.0);
    // An older unencrypted copy, as an upgrade would have left.
    fs::copy(dir.0.join("nolivo.db"), dir.0.join("nolivo.v0-old.bak")).unwrap();

    let mut v = vault(&dir.0);
    assert_eq!(v.status(), "plaintext");
    let recovery = v.setup_begin().unwrap();
    v.setup_confirm(PASSWORD, &last_group(&recovery)).unwrap();
    assert_eq!(titles(&mut v), ["old one"]);
    assert_eq!(v.db().unwrap().list_trash().unwrap().len(), 1);
    assert_eq!(v.db().unwrap().search("ملاحظه").unwrap().len(), 1);
    assert!(!dir.0.join("nolivo.db.original").exists());

    // Only the older copy is still readable, and only an explicit call removes it.
    assert_eq!(v.plaintext_files(), [dir.0.join("nolivo.v0-old.bak")]);
    let safety = files(&dir.0.join("safety-backups"));
    assert_eq!(safety.len(), 1);
    assert_eq!(v.delete_plaintext_files().unwrap(), 0);
    assert_nothing_readable(&dir.0, &["zebrafinch-marker", "SQLite format 3"]);

    // The safety backup restores on a fresh device.
    let fresh = Folder::new();
    let mut other = vault(&fresh.0);
    let (token, info, current) = other.stage_restore(&safety[0], Some(PASSWORD)).unwrap();
    assert_eq!(
        (info.entries, info.trashed, current.is_none()),
        (1, 1, true)
    );
    other.restore(&token).unwrap();
    assert_eq!(titles(&mut other), ["old one"]);
}

#[test]
fn an_interrupted_migration_loses_nothing() {
    // Stopped while the copy was being written.
    let dir = Folder::new();
    plaintext_archive(&dir.0);
    let before = fs::read(dir.0.join("nolivo.db")).unwrap();
    fs::write(dir.0.join("nolivo.db.encrypting"), b"half a file").unwrap();
    let mut v = vault(&dir.0);
    v.tidy();
    assert_eq!(v.status(), "plaintext");
    assert_eq!(fs::read(dir.0.join("nolivo.db")).unwrap(), before);

    // Stopped after the key file was written, before the swap.
    let keys = Keys::generate().unwrap();
    let envelope = Envelope::create(&keys, OTHER, "X", CHEAP).unwrap();
    fs::write(dir.0.join("nolivo.keys"), envelope.to_bytes().unwrap()).unwrap();
    assert_eq!(v.status(), "plaintext");
    let recovery = v.setup_begin().unwrap();
    v.setup_confirm(PASSWORD, &last_group(&recovery)).unwrap();
    assert_eq!(titles(&mut v), ["old one"]);

    // Stopped between placing the incoming file and renaming it.
    let finished = fs::read(v.db_path()).unwrap();
    v.lock();
    fs::write(dir.0.join("nolivo.db.incoming"), &finished).unwrap();
    fs::write(v.db_path(), &before).unwrap();
    fs::write(dir.0.join("nolivo.db.original"), &before).unwrap();
    let mut v = vault(&dir.0);
    assert_eq!(v.status(), "locked");
    v.unlock(PASSWORD).unwrap();
    assert_eq!(titles(&mut v), ["old one"]);
    assert!(!dir.0.join("nolivo.db.original").exists());
}

#[test]
fn a_damaged_plaintext_archive_is_not_converted_and_can_be_set_aside() {
    let dir = Folder::new();
    plaintext_archive(&dir.0);
    let path = dir.0.join("nolivo.db");
    let mut bytes = fs::read(&path).unwrap();
    let end = bytes.len();
    bytes[end - 3000..].fill(0x5A);
    bytes[100..600].fill(0x5A);
    fs::write(&path, &bytes).unwrap();

    let mut v = vault(&dir.0);
    let recovery = v.setup_begin().unwrap();
    assert_ne!(
        code(v.setup_confirm(PASSWORD, &last_group(&recovery))),
        "ok"
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        bytes,
        "the original must not change"
    );
    assert!(!dir.0.join("nolivo.keys").exists());

    let folder = v.set_aside().unwrap();
    assert_eq!(fs::read(folder.join("nolivo.db")).unwrap(), bytes);
    assert_eq!(v.status(), "new");
}

#[test]
fn backups_are_encrypted_and_restore_on_a_fresh_device() {
    let dir = Folder::new();
    let (mut v, recovery) = create(&dir.0);
    add(&mut v, "first");
    let out = Folder::new();
    let backup = out.0.join("one.nolivo-backup");
    assert_eq!(v.backup(&backup).unwrap().entries, 1);
    assert_nothing_readable(&out.0, &["zebrafinch-marker", "SQLite format 3"]);

    for secret in [PASSWORD, recovery.as_str()] {
        let fresh = Folder::new();
        let mut other = vault(&fresh.0);
        assert_eq!(
            code(other.stage_restore(&backup, None)),
            "backup_needs_password"
        );
        assert_eq!(
            code(other.stage_restore(&backup, Some("wrong one"))),
            "wrong_password"
        );
        assert_eq!(other.status(), "new");
        let (token, ..) = other.stage_restore(&backup, Some(secret)).unwrap();
        other.restore(&token).unwrap();
        assert_eq!(other.status(), "ready");
        assert_eq!(titles(&mut other), ["first"]);
        assert_eq!(other.db().unwrap().search("ملاحظه").unwrap().len(), 1);
        other.lock();
        other.unlock(PASSWORD).unwrap();
        assert_eq!(titles(&mut other), ["first"]);
    }

    // Into another archive: its own password stays.
    let second = Folder::new();
    let mut other = vault(&second.0);
    let r = other.setup_begin().unwrap();
    other.setup_confirm(OTHER, &last_group(&r)).unwrap();
    add(&mut other, "replaced");
    assert_eq!(
        code(other.stage_restore(&backup, None)),
        "backup_needs_password"
    );
    let (token, ..) = other.stage_restore(&backup, Some(PASSWORD)).unwrap();
    let previous = other.restore(&token).unwrap().unwrap();
    assert_eq!(titles(&mut other), ["first"]);
    other.lock();
    assert_eq!(code(other.unlock(PASSWORD)), "wrong_password");
    other.unlock(OTHER).unwrap();
    // The copy of what was replaced opens with this archive's password.
    let (token, ..) = other.stage_restore(&previous, None).unwrap();
    other.restore(&token).unwrap();
    assert_eq!(titles(&mut other), ["replaced"]);
}

#[test]
fn an_unencrypted_backup_is_encrypted_on_the_way_in() {
    let old = Folder::new();
    plaintext_archive(&old.0);
    let source = old.0.join("nolivo.db");

    let fresh = Folder::new();
    assert_eq!(
        code(vault(&fresh.0).stage_restore(&source, None)),
        "backup_needs_setup"
    );

    let dir = Folder::new();
    let (mut v, _) = create(&dir.0);
    let (token, ..) = v.stage_restore(&source, None).unwrap();
    v.restore(&token).unwrap();
    assert_eq!(titles(&mut v), ["old one"]);
    // The safety copy of the replaced archive is encrypted too.
    assert_nothing_readable(&dir.0, &["zebrafinch-marker", "SQLite format 3"]);
}

#[test]
fn damage_is_reported_and_a_backup_brings_the_archive_back() {
    let dir = Folder::new();
    let (mut v, _) = create(&dir.0);
    add(&mut v, "first");
    let out = Folder::new();
    let backup = out.0.join("one.nolivo-backup");
    v.backup(&backup).unwrap();

    // A flipped byte in a backup is found before anything changes.
    let mut bytes = fs::read(&backup).unwrap();
    let at = bytes.len() - 2000;
    bytes[at] ^= 1;
    let altered = out.0.join("altered.nolivo-backup");
    fs::write(&altered, &bytes).unwrap();
    assert_eq!(code(v.stage_restore(&altered, None)), "backup_damaged");
    // Cut short: the current keys recognise it, so no password is asked for.
    fs::write(&altered, &bytes[..9000]).unwrap();
    assert_eq!(code(v.stage_restore(&altered, None)), "backup_damaged");
    fs::write(&altered, &bytes[..200]).unwrap();
    assert_ne!(code(v.stage_restore(&altered, None)), "ok");
    assert_eq!(titles(&mut v), ["first"]);

    v.lock();
    let mut bytes = fs::read(v.db_path()).unwrap();
    let at = bytes.len() - 2000;
    bytes[at] ^= 1;
    fs::write(v.db_path(), &bytes).unwrap();
    assert_eq!(code(v.unlock(PASSWORD)), "archive_damaged");
    assert_eq!(v.status(), "archive_damaged");
    let (token, ..) = v.stage_restore(&backup, None).unwrap();
    let kept = v.restore(&token).unwrap().unwrap();
    assert_eq!(fs::read(kept.join("nolivo.db")).unwrap(), bytes);
    assert_eq!(titles(&mut v), ["first"]);
}

#[test]
fn lost_or_damaged_key_files_are_explained_and_recoverable() {
    let dir = Folder::new();
    let (mut v, _) = create(&dir.0);
    add(&mut v, "first");
    let out = Folder::new();
    let backup = out.0.join("one.nolivo-backup");
    v.backup(&backup).unwrap();
    v.lock();

    // One damaged copy is repaired from the other.
    fs::write(dir.0.join("nolivo.keys"), b"garbage").unwrap();
    assert_eq!(v.status(), "locked");
    v.unlock(PASSWORD).unwrap();
    v.lock();

    fs::write(dir.0.join("nolivo.keys"), b"garbage").unwrap();
    fs::write(dir.0.join("nolivo.keys.bak"), b"garbage").unwrap();
    assert_eq!(v.status(), "keys_damaged");
    assert_eq!(code(v.unlock(PASSWORD)), "not_allowed_now");

    fs::remove_file(dir.0.join("nolivo.keys")).unwrap();
    fs::remove_file(dir.0.join("nolivo.keys.bak")).unwrap();
    assert_eq!(v.status(), "keys_missing");
    assert_eq!(code(v.setup_begin()), "not_allowed_now");
    let (token, ..) = v.stage_restore(&backup, Some(PASSWORD)).unwrap();
    v.restore(&token).unwrap();
    assert_eq!(titles(&mut v), ["first"]);

    // A missing database is never silently replaced by an empty one.
    v.lock();
    fs::remove_file(v.db_path()).unwrap();
    assert_eq!(v.status(), "archive_missing");
    assert_eq!(code(v.setup_begin()), "not_allowed_now");
    assert_eq!(code(v.unlock(PASSWORD)), "not_allowed_now");
    assert!(!v.db_path().exists());
    let (token, ..) = v.stage_restore(&backup, Some(PASSWORD)).unwrap();
    v.restore(&token).unwrap();
    assert_eq!(titles(&mut v), ["first"]);
}

#[test]
fn a_failed_open_never_passes_for_an_error_in_the_password() {
    assert!(matches!(
        vault(&Folder::new().0).unlock(PASSWORD),
        Err(Error::Invalid("not_allowed_now"))
    ));
}

#[test]
fn an_interrupted_first_run_can_simply_be_repeated() {
    let dir = Folder::new();
    // Stopped after the key file, before the archive got its name.
    let envelope = Envelope::create(&Keys::generate().unwrap(), OTHER, "X", CHEAP).unwrap();
    fs::write(dir.0.join("nolivo.keys"), envelope.to_bytes().unwrap()).unwrap();
    fs::write(dir.0.join("nolivo.db.encrypting"), b"partial").unwrap();
    let mut v = vault(&dir.0);
    v.tidy();
    assert_eq!(v.status(), "new");
    let recovery = v.setup_begin().unwrap();
    v.setup_confirm(PASSWORD, &last_group(&recovery)).unwrap();
    assert!(!dir.0.join("nolivo.db.encrypting").exists());
}

#[test]
fn setting_aside_takes_a_migration_original_along() {
    let dir = Folder::new();
    let (mut v, _) = create(&dir.0);
    v.lock();
    fs::write(
        dir.0.join("nolivo.db.original"),
        b"the only unencrypted copy",
    )
    .unwrap();
    // Also the way out for someone who lost both the password and the key.
    let folder = v.set_aside().unwrap();
    assert!(folder.join("nolivo.db.original").exists());
    assert!(folder.join("nolivo.db").exists() && folder.join("nolivo.keys").exists());
    assert_eq!(v.status(), "new");
}

#[test]
fn a_change_of_password_holds_even_if_the_key_copy_cannot_be_written() {
    let dir = Folder::new();
    let (mut v, _) = create(&dir.0);
    // A folder in the way makes writing the copy fail.
    fs::remove_file(dir.0.join("nolivo.keys.bak")).unwrap();
    fs::create_dir(dir.0.join("nolivo.keys.bak")).unwrap();
    v.change_password(PASSWORD, OTHER).unwrap();
    v.lock();
    v.unlock(OTHER).unwrap();
}

#[test]
fn a_structurally_damaged_key_file_falls_back_to_its_copy() {
    let dir = Folder::new();
    let (mut v, _) = create(&dir.0);
    v.lock();
    let path = dir.0.join("nolivo.keys");
    let mut json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    json["password"]["salt"] = "not hex".into();
    fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    v.unlock(PASSWORD).unwrap();
}
