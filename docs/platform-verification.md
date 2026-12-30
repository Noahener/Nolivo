# Platform verification

| Platform | State |
| --- | --- |
| Linux | Automated tests and desktop checks run (cloud container, virtual display) |
| Windows | **MOSTLY NOT VERIFIED.** The owner built it with the workflow and opened it on their computer (2026-12-30). Core tests (encryption included) passed under Wine (last at 1.0.0); the app type-checks for `windows-gnu`. The manual table below has not been gone through |
| macOS | **NOT VERIFIED.** Nothing has been compiled or run |

Wine is not Windows: it does not reproduce NTFS, antivirus, sync clients, the
MSVC toolchain or WebView2.

## Build requirements added by encryption

SQLCipher and OpenSSL are compiled from source. On Windows (MSVC) install Perl
(Strawberry Perl) and NASM first. **Not verified**: only a `windows-gnu`
cross-build has been tried.

## Automated part (Windows and macOS)

    npm ci
    npm test
    npm run build
    cargo test -p nolivo-core
    cargo clippy --workspace --all-targets -- -D warnings

The manual `build` workflow (`.github/workflows/build.yml`) runs this part on
Windows and Linux and produces installers. Its Windows job produced an installer on 2026-12-30.

## Manual part

Use **synthetic entries only**. Start with no real archive on the machine, or use
a fresh user account. The app's data folder:

- Windows: `%APPDATA%\com.nolivo.app`
- macOS: `~/Library/Application Support/com.nolivo.app`

Run `npm run tauri dev`, then also repeat on a release build (`npm run tauri build`).

| # | Do | Expect |
| --- | --- | --- |
| 1 | Start on a clean account | "Protect your archive"; after setup, Home is empty |
| 2 | Add 6 entries, Arabic and English; edit the oldest | It is first under "Recently written"; only 4 are listed |
| 3 | Quit fully, reopen | Password asked; entries, theme and language kept |
| 4 | Type a wrong password, then use the recovery key | Refused; the key sets a new password |
| 5 | `Ctrl/Cmd+L`; wait out a 5-minute auto-lock, also across sleep | Content leaves the screen |
| 6 | Turn "Keep unlocked" on, restart; turn it off, restart | Opens without password; then asks again. Entry appears in and leaves the OS password store |
| 7 | Backup, Back up now; back up over the same file and accept "replace" | File appears; second attempt refused |
| 8 | Add an entry, restore the backup; cancel once first | Cancel changes nothing; restore returns old contents |
| 9 | Restore that backup on a second clean account | Asks for its password or recovery key; works |
| 10 | Start a second copy | "Another Nolivo window" |
| 11 | Quit. Overwrite `nolivo.db` with a text file. Start | Recovery screen; file unchanged |
| 12 | Upgrade: put a 0.3.1 archive in the folder, start, encrypt | All entries present; no `nolivo.db.original` afterwards |
| 13 | Kill the process during that encryption (large archive), reopen | Original intact or encrypted archive complete |
| 14 | Search all app folders for a distinctive word you typed | Not found |
| 15 | Repeat 7–9 with antivirus real-time scanning on | Succeeds |
| 17 | Attach an image, a PDF and an Arabic-named file; preview; save a copy | Preview shows; copy is identical |
| 18 | Export (tick the box), import into a second clean account; import the same file again | Everything arrives once |
| 19 | Write a note with headings, lists and Arabic; Write and Read | Unchanged text; correct direction |
| 20 | Type in a new note and wait; type and switch page at once | Saved by itself; draft restored |
| 21 | `Ctrl/Cmd+Shift+N`, with an English and an Arabic keyboard layout | Quick capture opens |
| 22 | Save a real public article or documentation page (Web), disconnect the network, restart | Reads offline; text, layout and pictures present; missing parts listed |
| 23 | Save `http://127.0.0.1/` and your router's address in a release build | Refused |
| 24 | On a saved page, click a link; try Reader view, Arabic and dark theme | Nothing navigates; readable |
| 25 | Library: add a PDF with Arabic text, an EPUB, a photo, MP3, MP4 and a file over 200 MB | Each is shown or says why not; the large one can be saved |
| 26 | Play sound and video; seek | Plays (on Linux needs GStreamer plugins) |
| 27 | "Open in another app", then lock | Warning first; the copy in `opened/` is gone after locking |
| 28 | Save a YouTube link while online | Title and channel filled in |
| 29 | First run; create a second profile, switch, lock, delete it | Each has its own password and entries |
| 30 | Turn encryption off and on again (with antivirus on) | All entries kept; no `restore_pending` |
| 31 | Settings, About: each link and both bug report buttons | Browser or mail program opens |
| 16 | Themes, Arabic RTL, 150% scaling, keyboard only, `Ctrl/Cmd+N`, `Ctrl/Cmd+K` | As designed |

Record the OS version, the commit, and pass or fail for each row.

## Linux regression

    npx tauri build --debug --no-bundle
    xvfb-run -a -s "-screen 0 1600x1000x24" python3 tests/desktop/journal.py
    xvfb-run -a -s "-screen 0 1600x1000x24" python3 tests/desktop/backup.py
    sh tests/desktop/keychain.sh
