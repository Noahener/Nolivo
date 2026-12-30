# Architecture

Version 1.0.0. For the product direction see the specification (Draft 1.8); for
the tables see [docs/schema.md](docs/schema.md).

## Layers

| Layer | Location | Responsibility |
| --- | --- | --- |
| Interface | `src/` (React, TypeScript) | Screens. Reaches Rust only through `src/api/` |
| Shell | `src-tauri/` | Commands, native file dialogs, data folder, instance lock |
| Core | `crates/nolivo-core/` | Storage, migrations, search, relations, resurfacing, backup |

The core has no Tauri or UI dependency. Every write to an entry is one transaction.

The interface's visual rules are in [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md). 0.3 changed
no Rust code, command or schema.

Keys, encryption, migration and lock behavior are in [docs/security.md](docs/security.md).

## Profiles

The app data folder is the first (`default`) profile, so archives made before
1.0 did not move. Other profiles are `profiles/<id>/`, listed in
`profiles.json` (`core/profiles.rs`). Each folder is an independent `Vault`.
The shell holds exactly one open `Vault`; switching locks it, opens the other,
and the interface reloads so nothing of the previous one stays in memory there.
View preferences (language, theme, accent, sidebar) are app-wide; auto-lock is
kept per profile. `nolivo.lock` in the root guards the whole data folder.

## Writing

Journal entries and notes are one table told apart by `item_type`, so search,
tags, links, files, trash, backup and export work for both. The interface keeps
them apart: two pages (`pages/Journal.tsx`, `pages/Notes.tsx`) inside one frame
(`components/WritingDesk.tsx`). The core refuses a date on a note, and "On this
day" uses journal entries only.

Text is stored exactly as typed (Markdown). Reading mode renders it with
`react-markdown`, which does not execute raw HTML; links and images are shown as
text, so an entry cannot navigate or load anything. The editor saves 1.5 s after
typing stops; before that the text is an encrypted draft.

## Saved web pages

`net.rs` fetches with the guard described in [docs/security.md](docs/security.md).
`web.rs` turns a page into a `Capture` without touching the database, so a slow
site never holds the archive lock; `Db::save_capture` then writes it in one
transaction. `html.rs` is the cleaner. A web entry's body is the page's text, so
search, suggestions and "Related" work without knowing about pages. Saving the
same address again adds a version; a partial one never replaces a complete one.

The command reports `task-progress` events and checks a cancel flag between
requests.

## The library

`library.rs` stores a file as an entry's own attachment, streaming it in and out
of the database (`blob_open`), and reports storage use. `epub.rs` reads a book in
place from the stored blob and returns one cleaned chapter at a time. The
interface gets other files as raw bytes and makes `blob:` addresses that live
only while shown.

## Memory

`resurface.rs` ("On this day", related) and `memory.rs` ("not seen lately",
topics, choices). Candidates come from links, tags, activity and the search
index, so entry text is not scanned as a whole. The interface records an opening
when an entry is shown on the desk.

## Files in the app data folder

| File or folder | Contents |
| --- | --- |
| `nolivo.db` | The archive (SQLCipher) |
| `nolivo.keys`, `nolivo.keys.bak` | Wrapped data keys |
| `drafts.enc` | Unsaved text, encrypted |
| `nolivo.lock` | Held while the app runs, so a second copy cannot use the archive |
| `safety-backups/` | What each restore replaced. Never deleted by the app |
| `restore-staging/` | Temporary copy of a chosen backup or import. Cleared at startup |
| `nolivo.db.encrypting`, `.original`, `.incoming` | Only during first run, migration or restore |

The web view keeps only view preferences in its own storage. Drafts are **not**
part of any backup.

`Vault` (core) owns this folder and decides the state: `new`, `plaintext`,
`locked`, `ready`, or a named problem. The interface shows the matching screen.

## Backup

1. The user picks a path in a native dialog. Paths never come from the web view.
2. Destinations inside the app data folder are refused.
3. `VACUUM INTO` writes a consistent snapshot to a temporary file in the same folder.
4. The snapshot passes the same validation as a restore.
5. It gets its final name by hard link, which fails if the name exists. Drives
   without hard links (FAT, exFAT) use an exclusively created empty placeholder
   that is then renamed over.

A backup is `NOLIVOB1`, the envelope length, the envelope, then the SQLCipher
database. Unencrypted backups made by 0.3 can still be restored; they are
encrypted on the way in.

## Restore

1. **Stage:** copy the chosen file into `restore-staging/`. The original is only read.
   If the current keys cannot open it, its password or recovery key is asked for,
   and the staged copy is re-encrypted with the current key.
2. **Validate:** SQLite header; no pending journal; UTF-8; schema version not
   newer; schema objects identical to Nolivo's (no extra triggers or views);
   `integrity_check`; foreign keys; type, encoding and range of every stored value.
3. **Prepare:** upgrade a v0 copy, or rebuild the search index of a v1 copy.
4. **Confirm:** show both archives' counts and dates. The user ticks a box and
   presses the replace button. A token ties that click to the validated copy.
5. **Save the current archive** to `safety-backups/`. If that fails, stop.
6. **Load** with SQLite's online backup API in a single step, one transaction. A
   failure or a killed process leaves the old content.

### When the current archive is damaged

Only SQLite reporting corruption counts. A lock, permission or disk error stops
the restore. A damaged file cannot be snapshotted, so files are swapped:

1. Copy the database and its journals byte for byte to `safety-backups/damaged-…/`.
2. Rename the staged copy to `nolivo.db.incoming`. Nothing old has changed yet.
3. Remove the old journals, then rename `incoming` over `nolivo.db`.

If step 3 fails, `incoming` is withdrawn and the journals are put back. If the
app dies after step 2, the next start repeats step 3 before opening anything, so
a missing file is never replaced by a new, empty one. If step 3 can neither
finish nor be withdrawn, the app reports `restore_pending` and asks for a restart.

**Platforms.** Rust's `rename` replaces an existing file on Unix and on Windows
(`MoveFileExW`, `MOVEFILE_REPLACE_EXISTING`). Windows refuses while another
program holds the file, so renames and removals retry for up to 2 seconds.
Directory entries are flushed on Unix only; on Windows a power cut right after a
rename is not covered by any guarantee here.

### Startup

An interrupted swap is finished, then the archive is opened and `quick_check`
run. The interface opens only on an explicit "healthy" answer. A known problem
shows the recovery screen; restore is offered only for a damaged or unreadable
archive. A failed or unrecognized status answer shows a "could not check" screen
with a retry and no actions that change data.

## Dependencies added in 0.2

- `tauri-plugin-dialog` (brings in `tauri-plugin-fs`): native save and open
  dialogs. Used from Rust; no dialog or file permission is granted to the web view.
- `rusqlite` feature `backup`: the online backup API.

## Security properties and limits

- Restore treats the chosen file as untrusted. Validation is not a sandbox: the
  file is still parsed by SQLCipher.
- What is and is not encrypted: [docs/security.md](docs/security.md).
- The network is used only to save a web page you ask for.
