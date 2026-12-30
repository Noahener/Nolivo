//! Profiles stay apart; encryption can be turned off and on without loss.

use crate::keys::Cost;
use crate::library_tests::Folder;
use crate::{DEFAULT_PROFILE, ItemInput, Profiles, Vault};
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::sync::atomic::AtomicBool;

const PASSWORD: &str = "synthetic password";

fn vault(dir: &Path) -> Vault {
    let cost = Cost {
        memory_kib: 8,
        passes: 1,
        lanes: 1,
    };
    Vault::with_cost(dir, cost)
}

fn encrypt(v: &mut Vault, password: &str) {
    let recovery = v.setup_begin().unwrap();
    v.setup_confirm(password, recovery.rsplit('-').next().unwrap())
        .unwrap();
}

/// An entry with a tag, a link, a file and an activity record.
fn fill(v: &mut Vault, word: &str) -> String {
    let db = v.db().unwrap();
    let first = db
        .create(&ItemInput {
            title: format!("{word} diary"),
            body: format!("{word} اليوم"),
            tags: vec!["private".into()],
            ..Default::default()
        })
        .unwrap()
        .id;
    let file = db
        .add_library_file(
            &mut Cursor::new(word.repeat(5000).into_bytes()),
            "big.txt",
            "",
            &AtomicBool::new(false),
            &mut |_, _| {},
        )
        .unwrap()
        .0
        .id;
    db.attach(&first, "small.txt", word.as_bytes()).unwrap();
    db.link(&first, &file, crate::RelationKind::Related)
        .unwrap();
    db.record_open(&first).unwrap();
    first
}

/// Whether any file below `dir` holds these bytes.
fn anywhere(dir: &Path, needle: &[u8]) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(anywhere(&path, needle));
        } else if fs::read(&path)
            .unwrap()
            .windows(needle.len())
            .any(|w| w == needle)
        {
            found.push(path.display().to_string());
        }
    }
    found
}

#[test]
fn profiles_are_created_renamed_and_deleted_carefully() {
    let folder = Folder::new();
    let mut profiles = Profiles::open(&folder.0).unwrap();
    assert_eq!(profiles.list().len(), 1);
    assert_eq!(profiles.active(), DEFAULT_PROFILE);
    assert_eq!(profiles.folder(DEFAULT_PROFILE).unwrap(), folder.0);

    let work = profiles.create("  Work ").unwrap();
    assert_eq!(work.name, "Work");
    for bad in ["", "   ", "work", "a\nb", &"x".repeat(61)] {
        assert!(profiles.create(bad).is_err(), "{bad:?}");
    }
    profiles.rename(&work.id, "Studies").unwrap();
    profiles.rename(DEFAULT_PROFILE, "Home").unwrap();
    let dir = profiles.folder(&work.id).unwrap();
    fs::write(dir.join("nolivo.db"), "synthetic").unwrap();

    // Not the default, not the open one, and only with its exact name.
    assert!(profiles.delete(DEFAULT_PROFILE, "Home").is_err());
    profiles.set_active(&work.id).unwrap();
    assert!(profiles.delete(&work.id, "Studies").is_err());
    profiles.set_active(DEFAULT_PROFILE).unwrap();
    assert!(profiles.delete(&work.id, "studies").is_err());
    assert!(dir.join("nolivo.db").exists());
    profiles.delete(&work.id, "Studies").unwrap();
    assert!(!dir.exists());
    assert_eq!(Profiles::open(&folder.0).unwrap().list().len(), 1);
    assert!(profiles.folder("../..").is_err());
}

#[test]
fn a_lost_or_damaged_list_does_not_lose_a_profile() {
    let folder = Folder::new();
    let id = {
        let mut profiles = Profiles::open(&folder.0).unwrap();
        let p = profiles.create("Work").unwrap();
        profiles.set_active(&p.id).unwrap();
        p.id
    };
    fs::write(folder.0.join("profiles.json"), "{ not json").unwrap();
    let profiles = Profiles::open(&folder.0).unwrap();
    assert!(profiles.list().iter().any(|p| p.id == id));
    assert_eq!(profiles.active(), DEFAULT_PROFILE);
    assert!(folder.0.join("profiles.json.damaged").exists());
    fs::remove_file(folder.0.join("profiles.json")).unwrap();
    assert_eq!(Profiles::open(&folder.0).unwrap().list().len(), 2);
    // A removal that stopped half way is finished.
    let removing = folder.0.join("profiles/.removing-abc");
    fs::create_dir_all(&removing).unwrap();
    Profiles::open(&folder.0).unwrap();
    assert!(!removing.exists());
}

#[test]
fn nothing_crosses_from_one_profile_to_another() {
    let folder = Folder::new();
    let mut profiles = Profiles::open(&folder.0).unwrap();
    let other = profiles.create("Other").unwrap();
    let mut a = vault(&folder.0);
    let mut b = vault(&profiles.folder(&other.id).unwrap());
    encrypt(&mut a, PASSWORD);
    encrypt(&mut b, "another password");
    let id = fill(&mut a, "axolotl");
    fill(&mut b, "bandicoot");
    a.set_draft("quick", Some("axolotl draft")).unwrap();

    assert!(a.db().unwrap().search("bandicoot").unwrap().is_empty());
    assert!(b.db().unwrap().search("axolotl").unwrap().is_empty());
    assert!(b.db().unwrap().get(&id).is_err());
    assert!(b.db().unwrap().attachments(&id).unwrap().is_empty());
    assert!(b.drafts().unwrap().is_empty());
    assert_eq!(a.db().unwrap().list().unwrap().len(), 2);

    // Keys do not open each other's archive, backups included.
    let backup = folder.0.join("a.nolivo-backup");
    a.backup(&backup).unwrap();
    let keys = a.keys().unwrap().clone();
    b.lock();
    assert!(b.unlock_with_keys(keys).is_err());
    assert!(b.unlock(PASSWORD).is_err());
    b.unlock("another password").unwrap();
    assert_eq!(
        b.stage_restore(&backup, None).unwrap_err().code(),
        "backup_needs_password"
    );
    // The default profile's housekeeping leaves the others alone.
    assert!(a.plaintext_files().is_empty());
    a.lock();
    a.set_aside().unwrap();
    b.lock();
    b.unlock("another password").unwrap();
    assert_eq!(b.db().unwrap().search("bandicoot").unwrap().len(), 1);
}

#[test]
fn encryption_can_be_turned_off_and_on_without_losing_anything() {
    let folder = Folder::new();
    let mut v = vault(&folder.0);
    encrypt(&mut v, PASSWORD);
    let id = fill(&mut v, "numbat");
    v.set_draft("quick", Some("unsaved numbat")).unwrap();
    assert!(anywhere(&folder.0, b"numbat").is_empty());
    let before = v.db().unwrap().list().unwrap();

    assert!(v.decrypt("wrong password").is_err());
    assert!(v.encrypted());
    v.decrypt(PASSWORD).unwrap();
    assert!(!v.encrypted());
    assert_eq!(v.status(), "ready");
    assert!(!anywhere(&folder.0, b"numbat").is_empty());
    assert!(!folder.0.join("nolivo.keys").exists());
    assert!(!folder.0.join("nolivo.db.decrypting").exists());
    assert_eq!(v.db().unwrap().list().unwrap(), before);
    assert_eq!(v.db().unwrap().attachments(&id).unwrap().len(), 1);
    assert_eq!(v.drafts().unwrap()["quick"], "unsaved numbat");
    assert_eq!(v.db().unwrap().search("numbat").unwrap().len(), 1);

    // A fresh start opens it directly. The first instance closes before it, as
    // the app only ever has one: Windows cannot replace an open file.
    drop(v);
    let mut again = vault(&folder.0);
    assert_eq!(again.status(), "ready");
    assert!(!again.encrypted());

    encrypt(&mut again, "second password");
    assert!(again.encrypted());
    assert_eq!(again.db().unwrap().list().unwrap(), before);
    assert_eq!(again.drafts().unwrap()["quick"], "unsaved numbat");
    again.lock();
    assert_eq!(again.status(), "locked");
    // Only the safety copies of the encrypted past remain, and no readable one.
    let readable = anywhere(&folder.0, b"numbat");
    assert!(readable.is_empty(), "{readable:?}");
}

#[test]
fn an_interrupted_change_of_encryption_ends_in_one_state_or_the_other() {
    let folder = Folder::new();
    let mut v = vault(&folder.0);
    encrypt(&mut v, PASSWORD);
    fill(&mut v, "quokka");
    v.lock();

    // Stopped while the readable copy was being written: it is removed.
    let temporary = folder.0.join("nolivo.db.decrypting");
    fs::write(&temporary, "half a readable copy").unwrap();
    v.tidy();
    assert!(!temporary.exists());
    assert_eq!(v.status(), "locked");

    // Stopped after the choice was noted but before the swap: still encrypted.
    fs::write(folder.0.join("nolivo.plain"), "x").unwrap();
    assert_eq!(v.status(), "locked");
    v.unlock(PASSWORD).unwrap();
    assert!(!folder.0.join("nolivo.plain").exists());

    // Stopped between putting the readable file beside and swapping it in.
    let keys = v.keys().unwrap().clone();
    v.lock();
    let db = folder.0.join("nolivo.db");
    crate::cipher::decrypt_copy(&db, &folder.0.join("nolivo.db.incoming"), &keys).unwrap();
    fs::write(folder.0.join("nolivo.plain"), "x").unwrap();
    assert_eq!(v.status(), "ready");
    assert!(!v.encrypted());
    assert!(!folder.0.join("nolivo.keys").exists());
    assert_eq!(v.db().unwrap().search("quokka").unwrap().len(), 1);
}

#[test]
fn choosing_no_encryption_backup_and_restore() {
    let folder = Folder::new();
    let mut v = vault(&folder.0);
    v.setup_plain().unwrap();
    assert_eq!(v.status(), "ready");
    assert!(!v.encrypted());
    let id = fill(&mut v, "gecko");
    let backup = folder.0.join("plain.nolivo-backup");
    v.backup(&backup).unwrap();
    v.db().unwrap().delete(&id).unwrap();
    v.db().unwrap().purge(&id).unwrap();
    let (token, ..) = v.stage_restore(&backup, None).unwrap();
    v.restore(&token).unwrap();
    assert!(!v.encrypted());
    assert_eq!(v.db().unwrap().get(&id).unwrap().title, "gecko diary");

    // An encrypted backup needs encryption first.
    let other = Folder::new();
    let mut sealed = vault(&other.0);
    encrypt(&mut sealed, PASSWORD);
    let locked = other.0.join("sealed.nolivo-backup");
    sealed.backup(&locked).unwrap();
    assert_eq!(
        v.stage_restore(&locked, None).unwrap_err().code(),
        "backup_is_encrypted"
    );
    // It can still be merged in.
    let (token, _) = v.stage_import(&locked, Some(PASSWORD)).unwrap();
    v.import(&token, false).unwrap();

    // And a readable backup restored into an encrypted archive is encrypted.
    let (token, ..) = sealed.stage_restore(&backup, None).unwrap();
    sealed.restore(&token).unwrap();
    assert!(sealed.encrypted());
    assert!(
        !anywhere(&other.0, b"gecko")
            .iter()
            .any(|p| p.ends_with("nolivo.db"))
    );
}

#[cfg(unix)]
#[test]
fn the_data_folder_is_closed_to_other_users() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new();
    fs::create_dir_all(&folder.0).unwrap();
    fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o755)).unwrap();
    Profiles::open(&folder.0).unwrap();
    let mode = fs::metadata(&folder.0).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}
