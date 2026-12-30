# Security design

State of version 1.0.0. Nolivo has not had an external audit or penetration
test, and claims no certification.

## Threat model

**Protected against**

- Someone who obtains the data folder, a backup file, or a lost or stolen disk
  while the app is closed or locked.
- Another person at the computer while the app is locked.
- Accidental disclosure by copying, syncing or uploading the archive or a backup.
- Alteration of the archive or a backup: each database page carries an
  authentication tag, and damaged files are reported, not repaired silently.

**Not protected against**

- Malware, or anyone able to run code as your user, while the archive is open.
- Reading the memory, swap file or hibernation image of a running computer.
- A key logger or screen capture while you type or read.
- A weak password: the key file can be guessed at offline.
- Loss of both the password and the recovery key. There is no reset.
- Deletion of your files. Encryption is not a backup.
- With "Keep unlocked on this device": anyone who can use your OS account.

## What is encrypted

| Data | Protection |
| --- | --- |
| Entries, tags, links, search index (`nolivo.db`) | SQLCipher 4 (AES-256-CBC, HMAC-SHA512 per page) |
| SQLite journal | Encrypted by SQLCipher |
| Sort and temporary tables | Kept in memory (`temp_store = MEMORY`) |
| Unsaved text (`drafts.enc`) | XChaCha20-Poly1305 |
| Backups and safety copies (`*.nolivo-backup`) | SQLCipher database preceded by the key envelope |
| Restore staging, migration copy | SQLCipher (an unencrypted backup being restored is staged as it is, then removed) |
| Pre-upgrade copies (`*.bak`) | Same key as the archive |

**Not encrypted, on purpose:** the key envelope (`nolivo.keys`, useless without a
secret), the instance lock (empty), interface preferences in the web view
(language, theme, sidebar, auto-lock time), file names, sizes and times.

## The choice to encrypt

Encryption is on by default. A profile can be created without it, or have it
turned off, only after an explicit warning and acknowledgement. The marker file
`nolivo.plain` records the choice, so a missing or damaged key file is never
mistaken for "not encrypted".

- **Turning it off** asks for the password, writes an encrypted safety copy,
  writes a readable copy of the archive, compares every value of every table,
  and only then swaps the files. Failure leaves the encrypted archive in place.
  The readable copy that results, unsaved drafts (`drafts.json`) and later
  backups are **plain text**. The data key is removed from the OS secret store.
- **Turning it on** follows the migration steps below.
- An interrupted change is finished or discarded at the next start; a half
  written copy is removed.
- An unencrypted archive has no password and no app lock.

Removing files does not erase disk blocks: after turning encryption on, earlier
plain text may remain recoverable from the disk or from system snapshots.

## Profiles

Each profile is a folder with its own database, key file, drafts, safety copies
and OS secret-store entry (named after the folder). Keys are never shared, and
switching closes the previous archive, drops its keys, removes files opened in
other apps and reloads the interface. Profile names are stored unencrypted in
`profiles.json`. Profiles do **not** separate people who share one operating
system login: any of them can switch, delete a profile or copy its files.

On Linux and macOS the data folder is set to mode `0700` at start. On Windows
it relies on the permissions of the user's app data folder.

Links in About (credits, bug report) are a fixed list opened by the system's
browser or mail program. A bug report is prefilled with the version and
operating system only.

## Keys

```
password ──Argon2id──► KEK1 ──XChaCha20-Poly1305──┐
                                                  ├─► data key (256 bit) ─► SQLCipher
recovery key ─Argon2id─► KEK2 ─XChaCha20-Poly1305─┘   files key (256 bit) ─► drafts
```

- Both data keys are random (`getrandom`). Neither is derived from the password.
- The password and the recovery key each wrap them **independently** (own salt
  and nonce). Damaging or losing one leaves the other working.
- The format version, purpose and cost parameters are authenticated data, so
  they cannot be altered to weaken derivation unnoticed. Parameters outside sane
  bounds are refused.
- The database key is given to SQLCipher in raw form; SQLCipher derives nothing.
- Libraries: RustCrypto `argon2`, `chacha20poly1305`; SQLCipher with vendored
  OpenSSL. No primitive is implemented here.

**Argon2id:** 64 MiB, 3 passes, 1 lane (RFC 9106's second recommended memory
size, with one lane so cost does not depend on core count). About 0.6 s to unlock
in the release benchmark, including the database check. The parameters are stored
in the envelope, so they can be raised later.

**Password:** at least 8 characters, at most 1024 bytes, used byte for byte.
Text typed with a different Unicode composition is a different password.

**Recovery key:** 160 random bits, shown as eight groups of four Crockford
base32 characters. Case, spaces and dashes are ignored; `O`, `I`, `L` are read as
`0`, `1`, `1`. It is shown once, never written by Nolivo, and accepted only after
the last group is typed back and "I have saved it" is ticked.

## Changing secrets

A new password or recovery key re-wraps the same data keys. The database is not
rewritten.

**Limitation:** the data key itself is never rotated. Someone who holds an old
copy of the key envelope (for example inside an old backup) **and** the old
secret can obtain the data key and read the *current* archive if they also get
its file. If a secret may be known to someone else, changing it is not enough:
delete old backups they could have, or start a new archive. Data-key rotation is
not implemented.

## Recovery limits

| Situation | Outcome |
| --- | --- |
| Password forgotten, recovery key kept | Set a new password with the key |
| Recovery key lost, password known | Make a new one in Security |
| Both lost | Unrecoverable. "I forgot my password" can move the files aside to start again; nothing is deleted |
| Key file damaged | The copy `nolivo.keys.bak` is used; if both are damaged, restore a backup |
| Archive file damaged or missing | Restore a backup |

A backup opens with the password or recovery key in use **when it was made**.

## Migration from an unencrypted archive

1. Check the original.
2. Write an encrypted copy beside it, compare every value of every table, verify
   page tags, upgrade the schema, verify again.
3. Write an encrypted safety backup into `safety-backups/`.
4. Copy the original to `nolivo.db.original`, write the key file, swap the
   encrypted copy into place.
5. Unlock with the password from the key file on disk and open the archive.
   **Only then** remove `nolivo.db.original`.

A stop before the swap leaves the original as it was; a stop during the swap is
finished at the next start. No schema change was made for encryption.

Removing a file does not erase its blocks. Unencrypted data from before may
remain recoverable from the disk (especially SSDs), in OS snapshots, and in cloud
or backup copies of the folder.

## Sensitive storage audit

| Location | Finding |
| --- | --- |
| Journal / WAL | Rollback journal, encrypted. WAL is not used |
| SQLite temporary files | In memory |
| Drafts | Encrypted file. Drafts written by 0.3.x to the web view's storage are moved, then removed; the web view may keep old bytes in its own files |
| Web view caches | The desktop checks search the data, config and cache folders for entry text, password and recovery key: none found (Linux). WebView2 and WKWebView are **not checked** |
| Logs | Nolivo writes none. SQLCipher's logging is switched off. Errors are fixed codes without content |
| Crash reports | Nolivo sends none. OS crash dumps of a running app can contain decrypted data |
| Restore staging, migration copy | See above; removed after use and at the next start |
| Memory | Keys are wiped when dropped. Text on screen and passwords typed in the web view cannot be wiped |
| Clipboard | Nolivo does not write to it |

## Lock

Locking (button, `Ctrl/Cmd+L`, or after 5, 15 (default) or 60 minutes without
input, also checked on waking) closes the database, drops the keys and removes
the content from the screen.

## Keep unlocked on this device

Off by default. When on, the data keys are stored by the OS: Windows Credential
Manager, macOS Keychain, or Linux Secret Service. The app then opens at start
without a password; locking by hand stays locked. Unticking the box at unlock or
in Security removes the entry. Without a secret store, the option is hidden.

- Verified on Linux with gnome-keyring. **Windows and macOS stores are not
  verified.**
- Any program running as your user may be able to read the entry.

## Attachments, export and import

- Attached files are stored inside the encrypted database, so they are
  encrypted at rest and in backups. Image preview decrypts into memory only
  (images up to 10 MB).
- **"Save a copy" and "Export…" write unencrypted files** where you choose. Both
  refuse the app data folder and never overwrite a file. The export needs a
  ticked box next to a warning. Deleting an entry later does not delete copies
  you saved.
- Attached files are untrusted. The app never opens or runs them. The type shown
  is decided from the content for images and PDF; names are stripped of paths,
  control and direction-override characters.
- An import copies the chosen file into `restore-staging/`, checks it, and
  removes the copy when done or cancelled, and at startup. That copy has the
  protection of the source: a plaintext export is plaintext there until removed.
- A safety copy made before an import is encrypted and is never deleted by the app.

Format and import rules: [export-format.md](export-format.md).

## Saving web pages

This is the only place the app uses the network, and only when you press
"Save page" or "Save again".

**What leaves the device:** DNS lookups and HTTP(S) requests to the site and to
the hosts of its pictures, fonts and stylesheets. Those servers learn your IP
address and what was asked. No cookies, account data or archive content are
sent. The system proxy is not used.

**Limits on what can be fetched**

- `http` and `https` only, no user name or password in the address.
- Names are resolved by the app and every address is checked at connection time:
  loopback, private, link-local and other non-public ranges are refused, also
  after a redirect. A development build can lift this with
  `NOLIVO_ALLOW_LOCAL` for tests; a release build cannot.
- At most 5 redirects, 20 seconds per request, 120 seconds per capture, 5 MB per
  page or file, 40 MB and 200 files per capture. Capture can be cancelled.
- Links are not followed. There is no crawling.

**What is shown**

- The page is written anew from a list of allowed elements and attributes.
  Scripts, event handlers, forms, frames, plug-ins and remote addresses do not
  survive. CSS can only refer to files that were stored.
- It is cleaned again every time it is shown, so a page that arrived in an
  imported or restored file is not trusted either.
- The frame has an empty `sandbox` (no scripts, forms, popups, navigation or
  access to the app and its commands) and its own policy `default-src 'none'`.
  Links do not navigate; their address is shown.

**Limits of this protection:** it rests on the HTML parser, the cleaner and the
system web view. It has not been reviewed by a third party. The sandbox was
checked on Linux (WebKitGTK) only. Pictures and fonts are decoded by the web
view, so an unpatched decoder bug in it applies here as in a browser.

Saved pages are part of the encrypted database and backups. **A portable export
contains them unencrypted.**

Long-running commands run off the interface thread.

## Library files

- A file is read only after you choose it (native picker) or give its address.
  It is stored inside the encrypted database; nothing outside the app's folder is
  changed or deleted.
- Its type is decided by its first bytes, then its extension.
- Viewers get the bytes in memory; no readable copy is written. Files over 200 MB
  are not shown in the app.
- **PDF** is drawn by pdf.js inside the app's own page: its scripts are not run,
  but a flaw in pdf.js would reach the app's commands. Keep it up to date
  (`npm audit`; 5.x had such a flaw and is not used).
- **EPUB** chapters go through the web cleaner and the same sandboxed frame.
  Nothing is extracted to disk; member sizes are limited.
- **Pictures, sound, video** are decoded by the system's libraries.
- **Open in another app** writes an unencrypted copy to `opened/` in the app's
  folder after a warning. Only documents, pictures, sound and video types are
  opened, never a type that could run. It is removed when the archive is locked
  and at startup; a program still holding it, a crash, or the other program's own
  cache can leave a readable copy.
- **Download** uses the web-page guard (no local addresses), up to 100 MB, and is
  held in memory while it arrives. **Saving a YouTube link** asks youtube.com for
  its title and channel; no video or transcript is fetched.
- Integrity: each file has a SHA-256, checked when shown, saved, exported, or on
  "Check file". Damage is reported, not repaired; restore a backup.

## Memory (opening history)

`item_activity` records when entries were last opened or reviewed and how often.
It is inside the encrypted database, never logged or sent, left out of exports
except the "Reviewed" mark, and removed with a permanently deleted entry. There
is no setting yet to turn it off or clear it.
