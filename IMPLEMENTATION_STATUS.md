# Implementation status

State of version 1.0.0 (2026-12-30). Test history is in [PROGRESS.md](PROGRESS.md).

## Implemented and verified on Linux

| Area | Verified by |
| --- | --- |
| Entries: create, edit, trash, restore, permanent delete | core tests, UI tests, desktop script |
| Quick capture and unsaved drafts | UI tests, desktop script |
| Tags, typed links, backlinks | core tests, desktop script |
| Arabic and English search | core tests, desktop script |
| Timeline ordered by event date, grouped by month | screenshots |
| "On this day" and "Related from the past", with reasons | core tests, desktop script |
| Encryption by default, key wrapping, password and recovery-key change | core tests, desktop script |
| Migration of an unencrypted archive | core tests, desktop script |
| Lock, auto-lock, encrypted drafts | UI and core tests, desktop script |
| "Keep unlocked on this device" (Linux Secret Service) | `tests/desktop/keychain.sh` |
| Encrypted backup and restore, restore on a fresh device, recovery screens | core and crash tests, desktop script |
| Interrupted or failed file swap is finished or rolled back | core tests, crash test, desktop script |
| Unknown archive status never opens the app | UI tests |
| Home loads only the 4 recent entries | core and UI tests, benchmark, desktop script |
| Desktop checks inside the repository (`tests/desktop/`, Linux only) | run from there |
| Attachments: add, preview, save a copy, remove, integrity | core and UI tests, `tests/desktop/transfer.py` |
| Portable export and merging import (duplicates, conflicts, bad packages) | core and UI tests, `tests/desktop/transfer.py` |
| Upgrade of an encrypted v1 archive to v2, with a safety copy | core tests (not run on the desktop app) |
| Separate Journal and Notes, notes without dates | core and UI tests, `tests/desktop/writing.py` |
| Markdown writing and reading modes, stored unchanged | core and UI tests, `tests/desktop/writing.py` |
| Autosave and encrypted drafts | UI tests, desktop scripts |
| In-app quick capture to Journal or Notes (not system-wide) | UI tests, `tests/desktop/writing.py` |
| Upgrade from the P1 (v0) database | core tests, desktop script |
| Saving web pages: capture, clean, versions, reader view, offline viewing | core and UI tests, `tests/desktop/web.py`, offline render of real rustdoc pages |
| Saved pages in search, links, files, trash, backup, export and import | core tests |
| Library: large files in the archive, viewers, links, downloads, storage use | core and UI tests, `tests/desktop/library.py` |
| Memory: not seen lately, topics, reasons, snooze / dismiss / hide / undo | core and UI tests, `tests/desktop/memory.py`, benchmark |
| P1 design foundation ([DESIGN_SYSTEM.md](DESIGN_SYSTEM.md)) | UI and palette tests, screenshots |
| Arabic interface, light/dark/system theme | UI tests, screenshots |
| Local profiles: create, switch, rename, delete, isolation | core and UI tests, `tests/desktop/profiles.py` |
| Encryption declined, turned off and on again, interrupted changes | core and UI tests, `tests/desktop/profiles.py` |
| Settings, first-run guide, accent colors, credits, GitHub bug report link | UI tests, `tests/desktop/profiles.py` |
| MPL-2.0 license (`LICENSE`, package/crate metadata, About, website) | UI tests |
| F1 Mobile UI (bottom nav, More sheet, FAB, back button, keyboard layout, undo/redo, lock on background, share banner, offline badges) | `src/Phone.test.tsx`, `npm run build` |
| F1 Mobile Rust staging (`mobile_files.rs`), Share queue (`share.rs`), Android Keystore ref (`NolivoKeystore.kt`), CI workflows | not built locally (no MSVC `link.exe`, Android SDK/NDK, or macOS on this host) |
| Automated accessibility scan (axe) of every view, light and dark | run by hand on 1.0.0, no findings |
| Upgrade of a 0.9.0 archive | `tests/desktop/upgrade.py` |
| Linux `.deb` installs and passes the first-run check | run by hand in the build container |

Also done, ahead of P1's scope: the sidebar shell and the layouts of Home,
Journal, Explore, Trash, Backup and Recovery.

## Partial

| Area | What is missing |
| --- | --- |
| Markdown | no inline images or openable links; no WYSIWYG editing |
| Note organization | tags and search only; no folders or notebooks |
| Explore | search, tags and monthly browsing only; links between entries are not shown there |
| Arabic search quality | not measured on a labeled set |
| Resurfacing quality | not judged on real archives; no stemming; opening history cannot be turned off or cleared |
| Accessibility | keyboard focus and contrast checked; no screen reader test |
| Web capture | no scripts, logins or streaming; no system proxy; links are not clickable; a login or paywall page that answers "200 OK" is saved as if complete; not tried against a public website (no access from the build environment) |
| Library formats | PDF drawn without text selection or search; some JPEG 2000 images and non-embedded fonts may not draw; no metadata read from PDF or media; no reading position remembered; Office files are stored and opened elsewhere only; playback depends on the system's codecs |
| Library size | 500 MB per file, 100 MB per download, 200 MB to view in the app; the database and every backup grow with it |
| Windows | core tests pass under Wine (1.0.0) and the app type-checks (`windows-gnu`); never run on Windows |
| Lists | Journal and Explore still load every entry, tags fetched one entry at a time |

## Phases (docs/Nolivo-Desktop-1.0.md)

| Phase | State |
| --- | --- |
| P0 stabilization | Done on Linux; **not verified** on Windows or macOS |
| P1 encryption | Acceptance criteria met on Linux; platform verification open |
| P2 export/import, attachments | Acceptance criteria met on Linux; platform verification open |
| P3 Journal and Notes | Acceptance criteria met on Linux; platform verification open |
| P4 offline web archive | Acceptance criteria met on Linux with local and documentation sites; public websites and platforms not verified |
| P5 digital library | Acceptance criteria met on Linux with generated files; platforms not verified |
| P6 rule-based memory | Acceptance criteria met on Linux with synthetic data; platforms not verified |
| P7 profiles, personalization, release | Done on Linux. **Not met:** Windows validation and a tested Windows installer |

## Not verified

Windows and macOS (see above), their secret stores, the vendored OpenSSL build with
MSVC, WebView2/WKWebView rendering and caches, high-DPI scaling,
screen readers, real power loss, antivirus or cloud-sync interference, startup
time on the reference device.
