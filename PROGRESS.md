# Progress

## F1 Mobile foundation, MPL-2.0, website, and About update (2026-12-30)

- Switched project license to **MPL-2.0** (`LICENSE`, `package.json`, `crates/nolivo-core/Cargo.toml`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src/i18n.ts`, `README.md`, `src/Profiles.test.tsx`, `tests/desktop/profiles.py`, and `nolivo-site/index.html`).
- Removed the **Report by email** button from About (`src/components/settings/About.tsx`, `src/i18n.ts`, `src/api/profiles.ts`, `src-tauri/src/commands/profiles.rs`, `src/Profiles.test.tsx`).
- Updated `nolivo-site/index.html` with an Android APK download button, updated mobile status notice, and MPL-2.0 footer.
- Implemented F1 mobile application layer on top of `nolivo-core` (no schema or format change):
  - Mobile shell (`src/components/BottomNav.tsx`, `src/lib/usePhone.ts`, `src/styles/tokens.css`, `src/styles.css`, `index.html`).
  - Mobile lifecycle (`src/lib/useMobileLifecycle.ts`): draft flush on `visibilitychange`/`pagehide`, optional per-profile lock-on-background, soft-keyboard chrome hiding via `visualViewport`, Android back-button routing.
  - Editor undo/redo toolbar buttons (`src/components/Markdown.tsx`), offline status badges (`src/pages/WebArchive.tsx`), coarse-pointer Explore focus guard (`src/pages/Explore.tsx`).
  - Share Sheet intake (`src-tauri/src/commands/share.rs`, `src/api/share.ts`, `src/components/ShareBanner.tsx`).
  - Mobile `content://` / security-scoped URL private staging via `tauri-plugin-fs` (`src-tauri/src/mobile_files.rs`), wired into backup/restore, export/import, attachments, and library.
  - Android manifest patcher (`scripts/android-manifest.mjs`), iOS `Info.plist` patcher (`scripts/ios-info-plist.mjs`), reference Android Keystore module (`src-tauri/mobile/android/NolivoKeystore.kt`), and CI workflows (`.github/workflows/android.yml`, `.github/workflows/ios.yml`).
- Verified locally on Windows:
  - `npm ci`: 0 vulnerabilities.
  - `npm test`: 14/14 files, 111/111 tests passed.
  - `npm run build` (`tsc && vite build`): succeeded in 2.07s.
  - Manifest/plist patch scripts dry-run verified on synthetic XML/plist files.
- **Not verified locally:** `cargo test` / `cargo clippy` (no MSVC `link.exe` on this workstation), Android APK build (no JDK/SDK/NDK), iOS build (no macOS/Xcode), and real-device/emulator testing. Full breakdown in [docs/mobile-plan.md](docs/mobile-plan.md).

## 1.0.2 (2026-12-30): third-party notices

`npm run licenses` writes `THIRD-PARTY-NOTICES.txt` from the Rust and npm
production dependencies; About shows it. 12 packages ship no licence file and
are listed with their declared licence. Not reviewed by a lawyer. The owner
keeps "All Rights Reserved".

## 1.0.1 (2026-12-30): full screen and title bar theme

The owner built 1.0.0 with the workflow, ran it on Windows and published it.
Added `F11` and a title bar that follows the theme. Core, UI and type checks
pass on Linux; how full screen and the title bar look is **not verified** (no
window manager in the build container).

## 1.0.0 (2026-12-30): P7, profiles, personalization, release

Added local profiles, the Settings page, first-run guide, accent colors, the
choice to encrypt (with verified transitions), credits and bug report links,
private data folder permissions, guides and release metadata. No schema or
export format change.

Test results (Linux container unless noted):

- `cargo test`: core 113 passed, 2 ignored; crash/restore 2 passed; shell 1.
- UI tests: all passed; clippy with `-D warnings` and `tsc` clean.
- Desktop checks on the release build: upgrade from 0.9.0, profiles, journal,
  writing, backup, transfer, memory passed. `web` and `library` save pages from
  a local server, which release builds refuse, so they ran on the debug build
  (7 and 14 checks passed). Keychain check passed.
- `.deb` installed, first-run check passed against `/usr/bin/nolivo`, removed.
- axe scan: no violations after fixing one heading order finding.
- Network trace of the app during that scan: loopback only.
- Wine (not Windows): core 113 passed, crash 2 passed; app type-checks.
- Measured (release): start to lock screen 0.9 s, unlock with 2,000 entries
  0.3 s, profile switch 0.02 s. 10,000 entries: search p95 about 150 ms,
  backup 0.9 s, **checking a chosen backup 10 s**. Memory with 20,000 entries:
  forgotten 0.30 s, topics 0.47 s.

Next: run the Windows workflow and the manual table on a real Windows computer.

## 0.9.0 (2026-12-29): P6, rule-based memory

Memory page ("Not seen lately", topics, kept-out list), reasons on every
suggestion, snooze / dismiss / hide with undo, saved pages and library items on
"On this day", very common tags count less. Schema v5, export format 4. No new
dependencies. Rules and weights: [docs/decisions.md](docs/decisions.md).

| Check | Result |
| --- | --- |
| Core / crash tests (Linux) | 105 pass (2 benchmarks skipped) / 2 pass |
| UI tests | 72 pass |
| Desktop checks, all seven scripts and secret store (Linux) | pass |
| Core and crash tests under **Wine** (not Windows) | 106 / 2 pass; app type check passes |
| Clippy, rustfmt, type check, build, npm audit | clean |
| 20,000 entries, encrypted, release build, this machine | not seen lately 0.27 s, topics 0.45 s, related 86 ms, on this day 12 ms |
| Windows, macOS, suggestion quality on real archives | **not run** |

### Acceptance criteria (P6)

| Criterion | Evidence | State |
| --- | --- | --- |
| On This Day, related, forgotten, contextual | core tests, `memory.py` | met on Linux |
| Each suggestion explains itself | UI tests, screenshots | met |
| Dismiss, hide, snooze, undo persist | core tests, `memory.py` restart | met |
| Nothing is changed or deleted by suggestions | core tests | met |
| Arabic and English topics, limits written down | core test, decisions.md | met |
| No full scan on each render; large archive | candidates from signals, benchmark | met on this machine |
| Offline, local, no AI | no network code in these paths | met |
| Ranking tested on representative data | synthetic cases only | met with synthetic data; quality not judged by a person |

### Cross-phase check (P4 to P6)

`cross_tests.rs`: one encrypted archive with a journal entry, note, saved page,
library file, attachment, links and choices. Search follows edits and a second
capture; export and backup restore into empty archives without doubling;
permanent delete leaves no orphan rows; the backup holds no readable text.
Final run: core 106 and crash 2 pass on Linux, 107 and 2 under Wine, UI 72.

Next: P7 (not part of this work).

## 0.8.0 (2026-12-28): P5, digital library

Library entries with their own file (streamed into the encrypted database, up to
500 MB), PDF and EPUB readers, picture/sound/video/text viewers, save a copy,
open in another app with a warning, file check, saved links (YouTube title and
channel), downloads, storage use. Schema v4, export format 3. New dependencies:
`pdfjs-dist`, `roxmltree`, `tauri-plugin-opener`.

| Format | Stored, checked | Details read | Shown in the app | Open elsewhere |
| --- | --- | --- | --- | --- |
| PDF | yes | name, size | pages, zoom | yes |
| EPUB | yes | title, author | chapters, pictures | yes |
| Picture (PNG, JPEG, GIF, WebP) | yes | name, size | yes | yes |
| Sound, video | yes | name, size | player (system codecs) | yes |
| Text, Markdown, CSV | yes | name, size | first 1 MB | yes |
| DOCX, XLSX, PPTX, ODF, RTF | yes | name, size | no | yes |
| Anything else | yes | name, size | no | no (save a copy) |

| Check | Result |
| --- | --- |
| Core / crash tests (Linux) | all pass |
| Core tests and app type check under **Wine** (not Windows) | pass |
| UI tests | 67 pass |
| Desktop checks, all six scripts and secret store (Linux) | pass |
| 500 MB file (release build, this machine) | add 6.3 s, check 1.7 s, backup 7.3 s, export 2.1 s; peak memory about 80 MB (test process) |
| npm audit | 0 (after moving pdf.js 5 to 6.5 for GHSA-hq66-cqwq-w95j) |
| Windows, macOS, real YouTube, real large media | **not run** |

Found by the desktop check and fixed: storage use failed on an encrypted archive;
addresses without `https://` could not be submitted.

### Acceptance criteria (P5)

| Criterion | Evidence | State |
| --- | --- | --- |
| Import and manage the supported kinds | `library.py`, core tests | met on Linux |
| Readable or playable in app, or clearly handed on | viewers, fallbacks | met; playback depends on system codecs |
| Large files do not freeze the app or fill memory | streaming, background commands, 500 MB run | met for import, export, backup; viewing loads the file (≤200 MB) |
| Missing and damaged files detected | core and UI tests | met |
| Duplicates, safe deletion, no touching outside files | core tests | met |
| Notes, tags, links, search, backup, export | shared desk, core tests | met |
| Storage usage shown, no automatic deletion | `storage_use`, desktop check | met |

Next: P6.

## 0.7.0 (2026-12-28): P4, saved web pages

Save a public page to read offline: guarded download, cleaning, sandboxed page
and reader views, versions, missing-resource report, progress and cancel.
Schema v3 (two new tables, safety copy before upgrade). Export format 2. New
dependencies: `ureq`, `scraper`, `ego-tree`, `url`, `encoding_rs`
([docs/decisions.md](docs/decisions.md)). Commands now run off the interface
thread.

| Check | Result |
| --- | --- |
| Core tests / crash tests (Linux) | 79 / 2 pass |
| UI tests | 61 pass |
| Desktop: web, journal, writing, backup/security, transfer, secret store (Linux) | all pass |
| Clippy, type check, build, npm audit, rustfmt | clean |
| App type check and core tests under **Wine** (not Windows) | pass, 80 + 2 |
| Two rustdoc pages served locally: capture time / stored size | 0.14 s / 1.5 MB and 0.29 s / 1.8 MB, nothing missing, rendered with no network request |
| Public websites, Windows, macOS | **not run** |

### Acceptance criteria (docs/Nolivo-Desktop-1.0.md, P4)

| Criterion | Evidence | State |
| --- | --- | --- |
| Static/documentation page read offline | `web.py` restarts with the site stopped; rustdoc render | met on Linux, local sites |
| Views use stored resources only | page policy, sandbox, no-request render | met |
| Reader view when fidelity is incomplete | core, UI and desktop tests | met |
| Partial or unsupported identified | partial/needs-scripts notices, missing list, refused types | met, except login/paywall pages that answer 200 |
| Sandboxed and sanitized | cleaner tests, tampered-page test, desktop sandbox check | met on WebKitGTK |
| Storage bounded; deletion removes resources | capture limits, version delete and purge tests | met |
| Tests: success, partial, unavailable, broken, unsafe, backup/restore | `web_tests.rs` | met |

Next: P5.

## 0.6.0 (2026-12-28): P3, Journal and Notes

Separate Journal and Notes areas; Markdown writing and reading; autosave;
in-app quick capture. No schema change. New dependencies: `react-markdown`,
`remark-gfm`.

Fixed during the phase: leaving the Journal and returning forgot the open entry;
an import package could give a note a date.

| Check | Result |
| --- | --- |
| Core tests / crash tests (Linux) | 68 / 2 pass |
| UI tests | 56 pass |
| Desktop: writing, journal, backup/security, transfer, secret store (Linux) | all pass |
| Clippy, type check, build, npm audit, rustfmt | clean |
| App type check and core tests under **Wine** (not Windows) | pass, 69 + 2 |
| Windows, macOS | **not run** |

Not verified: screen readers, IME composition, Arabic keyboard layout
shortcuts, performance of reading very long Markdown.

Next: platform verification on real Windows and macOS, then P4.

## 0.5.0 (2026-12-27): P2, export/import and attachments

Files attached to entries, stored in the encrypted database (schema v2, safety
copy before upgrade); encrypted packages and an explicit unencrypted export;
import that only adds. [docs/export-format.md](docs/export-format.md).

Fixed on the way: restoring over an archive with only index damage failed.

| Check | Result |
| --- | --- |
| Core tests / crash tests (Linux) | 67 / 2 pass |
| UI tests | 47 pass |
| Desktop: transfer, backup/security, journal (Linux) | all pass |
| Clippy, type check, build, npm audit | clean |
| Core tests under **Wine** (not Windows) | 68 + 2 pass |
| Windows, macOS | **not run** |

Not measured: performance with many or large attachments. No separate
independent review of the import code. Secret-store check not re-run (unchanged).

Next: P3, separate Journal and Notes.

## 0.4.0 (2026-12-27): P1, security architecture and default encryption

SQLCipher by default; random data keys wrapped by password and recovery key;
migration of unencrypted archives; encrypted, self-contained backups and drafts;
lock and auto-lock; optional OS secret store. No schema change. Design:
[docs/security.md](docs/security.md).

An independent review of the first implementation found nine defects (among them
a password change that could report failure after succeeding, and a set-aside
that left a migration original to be deleted). All were fixed before release.

### Test report (Linux unless stated)

| Check | Result |
| --- | --- |
| Core tests, search tests on the encrypted file | 59 pass |
| Crash tests (kill during restore) | 2 pass |
| UI tests | 44 pass |
| Desktop: journal, backup/security, secret store | all pass |
| Clippy, type check, build | clean |
| Core tests under **Wine** (`windows-gnu`, not Windows) | 60 + 2 pass |
| App type check for `windows-gnu` | passes |
| Windows, macOS | **not run** |

### Measured, 10,000 synthetic entries, encrypted (35 MB, release build)

| Operation | Time |
| --- | --- |
| Search, p95 worst of five queries | 189 ms (target 500 ms) |
| Recent 4 | 33 ms |
| Timeline list, all entries | 110 ms |
| Unlock (derivation and check) | 0.58 s |
| Backup | 0.9 s |
| Check a chosen backup | 11.4 s |
| Restore with safety copy | 1.5 s |

### Known limitations

See docs/security.md. Also: checking a large backup is slow; the data key is not
rotated; P0 was never verified on Windows or macOS, and P1 was built on it.

Current status: [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md).

## 0.3.1 (2026-12-26): stabilization

- Damaged-archive restore: replacement staged beside the archive, finished at the
  next start if interrupted, rolled back if it fails; retries for Windows locks;
  unreadable (not corrupt) archives are no longer replaced
- Home uses a new `recent_items` command. On 10,000 synthetic entries: 66 ms and
  7.6 MB of text before, 5 ms (p95) and 3 KB after
- A failed or unexpected status check no longer opens the app; a failed restore
  rechecks the status
- Desktop checks moved to `tests/desktop/`
- No schema change

| Check (Linux unless stated) | Result |
| --- | --- |
| `npm test` | 34 passed |
| `cargo test -p nolivo-core` | 41 unit and database, 2 crash tests passed |
| Same tests cross-built `windows-gnu`, run under **Wine 9** | 42 unit and database, 2 crash tests passed |
| `cargo check --workspace --target x86_64-pc-windows-gnu` | passed (compile only) |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean (Linux target) |
| Type check, frontend build, `npm audit` | passed |
| `tests/desktop/journal.py`, `backup.py` | 9 and 13 checks passed |
| Windows, macOS | **not run** |

## 0.3 (2026-12-26): design foundation and interface redesign

- Token-based design system, both themes; see DESIGN_SYSTEM.md
- New sidebar shell and screen layouts; permanent delete now uses a dialog
- No Rust, command or schema change

| Check | Result |
| --- | --- |
| `npm test` | 20 passed |
| `cargo test -p nolivo-core` | 31 unit and database tests, 1 crash test passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| Type check and frontend build | passed |
| Desktop app: journal 8 checks, backup and recovery 12 checks | passed |
| Screenshots: EN/AR, dark/light, empty and filled, 560 to 1440 wide | reviewed |

## 0.2 (2026-12-25): backup and restore

- In-app backup that never overwrites a file and is verified before publishing
- Restore with validation, explicit confirmation and an automatic safety copy
- Recovery screen when the archive cannot be opened
- One running instance per archive
- Schema unchanged (v1, provisional). No encryption.

### Test report

All data was synthetic. Environment: cloud Linux container with a virtual
display; not the Phase 0 reference device.

| Check | Result |
| --- | --- |
| `cargo test -p nolivo-core`, unit and database tests | 31 passed |
| Crash test: restore process killed 40 times at increasing delays | 31 old archive, 9 new, 0 partial (split varies by run) |
| `npm test`, interface tests | 12 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| Type check and frontend build | passed |
| Desktop app, backup and recovery, native dialogs | 12 checks passed |
| Desktop app, journal, search, links, drafts, Arabic | 8 checks passed |
| `npm audit` | 0 vulnerabilities |

The desktop scripts were run from outside the repository and are not part of it.

| Requirement | Covered by |
| --- | --- |
| Backup and restore | every row identical after a round trip; P1 (v0) backup restores |
| No overwrite | existing file, dangling link, live archive, fallback without hard links, GTK "Replace" |
| Confirmation | button disabled until ticked; Cancel focused; cancel changes nothing |
| Corrupted backups | truncated, overwritten pages, wrong format, UTF-16, extra trigger or view, altered schema, bad values, newer version |
| Recovery failures | safety copy impossible, simulated full disk, locked archive, failed file swap, killed process, damaged archive |

### Measured, 10,000 synthetic entries (33 MB)

| Operation | Time |
| --- | --- |
| Create backup | about 0.3 s |
| Check a chosen backup | about 9 s (search index rebuild) |
| Restore with safety copy | about 0.5 s |
| Open with check at startup | about 0.3 s of the 2 s startup budget |

### Known limitations

- **Linux only.** Windows and macOS are untested, including their dialogs, file
  locking and replacing an open file.
- **No encryption.** Anyone with a backup file can read it.
- **Silent corruption can pass.** SQLite has no page checksums: a changed
  character inside an entry is accepted. There is no backup checksum or signature.
- Power loss was not tested. The crash test kills the process only.
- A really full or failing disk was not tested; full disk is simulated.
- Checking a large backup takes seconds, with only a "Working…" label.
- Backups are manual. There are no reminders or schedule.
- Safety copies accumulate until you delete them yourself.
- Drafts are not backed up. After a restore they reappear over restored entries,
  and saving one replaces the restored text.
- A `.partial` file can remain in the chosen folder if the app is killed mid-backup.
- On drives without hard links, a kill at the wrong moment can leave an empty file.
- An archive truncated to zero bytes looks like a new, empty one.
- The instance lock does not stop other programs from editing the database.

## 0.1 (2026-12-24): first usable version

Journal, timeline, tags, relations, Arabic and English search, resurfacing,
trash, light and dark themes, Arabic interface, upgrade from the P1 skeleton.

## Phase 0 status

| Item | Status |
| --- | --- |
| P1 core skeleton | Partial: Linux only; startup time not measured |
| P2 encryption + search | Not started |
| P3 Arabic search | Implemented provisionally, not measured on a labeled set |
| P4 resurfacing | Implemented provisionally, not evaluated |
| P5 mobile, P7 interviews, P8 asset storage | Not started |
| P6 schema and round trip | Provisional schema; no export or import |
