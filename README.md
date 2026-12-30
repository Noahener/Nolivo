<img src="assets/nolivo-logo.svg" width="72" alt="">

# Nolivo

*Your Life. Your Knowledge. Your Archive.*

Nolivo is a personal archive for your journal, notes, saved web pages and files.
It runs on your own computer, works without an internet connection, and keeps
its data encrypted by default. Version **1.0.2**.

- **Platforms:** tested on Linux. Windows builds and starts, but has
  **had very little testing on Windows**. See
  [Supported platforms](docs/install.md#supported-platforms).
- **Languages:** English and Arabic (right to left).

## Philosophy and vision

Nolivo should feel like a personal digital home, not another productivity
dashboard.

- **Local first.** Your archive is a folder on your computer.
- **Private.** No account, no cloud, no telemetry, no synchronisation.
- **Yours.** Back it up, export it, or leave with it at any time.
- **Calm.** No streaks, scores or reminders that make you feel guilty.
- **Explainable.** When an old entry comes back, Nolivo says why.

The long-term aim is an archive you can trust for years: preserve, organise,
connect, find and rediscover your own information.

## Features

| | |
| --- | --- |
| Journal and Notes | Markdown, autosave, quick capture, dates from a day to "unknown" |
| Web | Save a public page and read it offline, with versions and a reader view |
| Library | PDF, EPUB, pictures, sound, video and other files (up to 500 MB each) |
| Organisation | Tags, typed links with backlinks, attachments, timeline, trash |
| Search | Full text, Arabic and English |
| Memory | "On this day", related entries and forgotten ones, each with its reason |
| Profiles | Separate archives on one computer, each with its own password |
| Safety | Encryption, app lock, verified backup and restore, export and import |
| Comfort | Light, dark and system themes, accent colors, keyboard shortcuts |

## Screenshots

Taken from the running application on Linux by its automated checks. All content
is made up for testing.

| Home | Journal |
| --- | --- |
| ![Home](assets/screenshots/home.png) | ![Journal](assets/screenshots/journal.png) |

| Saved web page (reader view) | Memory |
| --- | --- |
| ![Web](assets/screenshots/web.png) | ![Memory](assets/screenshots/memory.png) |

| Profiles | Arabic |
| --- | --- |
| ![Profiles](assets/screenshots/profiles.png) | ![Arabic](assets/screenshots/arabic.png) |

## Technology

Tauri 2, React and TypeScript (Vite), Rust, SQLite with SQLCipher and FTS5,
Argon2id and XChaCha20-Poly1305 for keys. Fonts are bundled; nothing is loaded
from the internet.

## Architecture

The interface never touches files or keys. It calls a small set of commands in a
Tauri shell, which calls a Rust core that owns the database. Details:
[ARCHITECTURE.md](ARCHITECTURE.md), [docs/schema.md](docs/schema.md).

```
crates/nolivo-core/   Rust core: storage, encryption, search, profiles, backup
src-tauri/            Desktop shell and commands
src/                  Interface (src/api/ is the only way into Rust)
docs/                 Guides, security design, formats
tests/desktop/        Checks that drive the real app (Linux)
```

## Installation

Full instructions: [docs/install.md](docs/install.md).

**Linux** (Debian, Ubuntu and relatives):

```
sudo apt install ./Nolivo_1.0.2_amd64.deb
```

An `.rpm` is also produced for Fedora and relatives (built, not installation
tested).

**Windows:** no tested installer is distributed yet. Build it on Windows as
below; it produces an installer in `target\release\bundle\`.

## Building from source

Needs Node.js 22.13+, stable Rust 1.85 or newer, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). On Windows
also Microsoft C++ Build Tools, WebView2, Perl and NASM (for OpenSSL).

```
npm ci
npm run tauri dev      # development
npm run tauri build    # release build and installers
```

Checks:

```
npm test
npm run build
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Desktop checks: [tests/desktop/README.md](tests/desktop/README.md). The manual
workflow in `.github/workflows/build.yml` builds and tests on Windows and Linux.

## Where your data lives

| System | Folder |
| --- | --- |
| Linux | `~/.local/share/com.nolivo.app` |
| Windows | `%APPDATA%\com.nolivo.app` |
| macOS | `~/Library/Application Support/com.nolivo.app` |

The first profile is in that folder itself; other profiles are in `profiles/`
inside it. Settings → Data & Storage shows the folder of the open profile.

## Security and privacy

- Archives are encrypted by default (SQLCipher). You can decline or turn it off
  per profile; an unencrypted archive can be read by anyone who gets the files.
- The password and a one-time **recovery key** each open the archive. If you lose
  both, nobody can recover it.
- The **app lock** closes the archive and asks for the password again. It is
  separate from encryption and needs it.
- The network is used only when you save a web page or download a file. Links in
  About open in your browser.
- Nolivo has **not had an external security audit**, and cannot protect an open
  archive from malware running as you.

Design, threat model and limits: [docs/security.md](docs/security.md).

## Profiles

Each profile is a separate archive: entries, pages, files, search, memory,
password and keys, backups. Switch, add, rename or delete them in Settings →
Profiles. See [docs/profiles.md](docs/profiles.md).

## Backup and restore

The Backup page saves one verified file with the open profile's archive. Keep it
on another drive. Restoring replaces the open archive after keeping a safety
copy. See [docs/backup-and-restore.md](docs/backup-and-restore.md).

## Import and export

Export writes an open, **unencrypted** ZIP of the open profile. Import only adds
and never overwrites. See [docs/import-and-export.md](docs/import-and-export.md)
and the [format](docs/export-format.md).

## Configuration

Everything is in Settings. Language and appearance apply to the whole app;
security settings and data belong to each profile. There are no configuration
files to edit. Shortcuts: `Ctrl/Cmd+N` new, `Ctrl/Cmd+Shift+N` quick capture,
`Ctrl/Cmd+K` search, `Ctrl/Cmd+S` save, `Ctrl/Cmd+L` lock,
`F11` full screen.

## Troubleshooting and limitations

- [Troubleshooting](docs/troubleshooting.md)
- [Known limitations](docs/known-limitations.md)
- [Release notes 1.0.2](docs/release-notes-1.0.2.md)
- [Release notes 1.0.1](docs/release-notes-1.0.1.md)
- [Release notes 1.0.0](docs/release-notes-1.0.0.md)

Found a bug? Use Settings → About → **Report a bug**, or open an issue. Please
leave private content out.

## License and copyright

Copyright © Yousef Adel. **All Rights Reserved.** No permission to copy, modify
or distribute is granted by publishing this source.

Bundled third-party components (fonts, libraries, SQLCipher, OpenSSL, pdf.js
and others) keep their own licenses:
[THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt), also shown in Settings →
About. After changing dependencies, run `npm run licenses`.

## Contact and links

- Developer: Yousef Adel — [github.com/Noahener](https://github.com/Noahener)
- Email: [noahworks@proton.me](mailto:noahworks@proton.me)
- Repository: [github.com/Noahener/nolivo](https://github.com/Noahener/nolivo)
