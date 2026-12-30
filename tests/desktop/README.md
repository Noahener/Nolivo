# Desktop checks

They drive the built application through WebDriver, with synthetic data in a new
temporary folder. **Linux only**; see `docs/platform-verification.md` for others.

## Need

- A debug build: `npx tauri build --debug --no-bundle`
- `tauri-driver`: `cargo install tauri-driver --locked`
- WebKitWebDriver (`webkit2gtk-driver`), `xvfb`, `xdotool`, Python 3.10+

## Run

From the repository root:

    xvfb-run -a -s "-screen 0 1600x1000x24" python3 tests/desktop/journal.py
    xvfb-run -a -s "-screen 0 1600x1000x24" python3 tests/desktop/backup.py

Each prints `PASS` lines and then `ALL DONE`. Anything else is a failure.
Use `xvfb-run`: the file-dialog keystrokes would otherwise go to your desktop.

Optional: `NOLIVO_APP`, `TAURI_DRIVER`, `NOLIVO_E2E_PORT` (default 4444; uses
the next three ports too). The scratch folder is printed and left in place.

`transfer.py` covers attachments, export and import. `keychain.sh` covers
"keep unlocked" with gnome-keyring (needs `gnome-keyring` and `libsecret-tools`).
`writing.py` covers Journal, Notes, Markdown, autosave and quick capture.
`memory.py` covers the Memory page; it first fills the archive with the clock set
back (needs `faketime`).
`web.py` covers saving a page and reading it offline; it serves a synthetic site
on this machine and needs a debug build (`NOLIVO_ALLOW_LOCAL` is set by the
script).
`library.py` covers the library and its viewers; it also needs Python `reportlab`,
`ffmpeg` and `xdotool`, and working GStreamer plugins (`base`, `good`, `libav`)
for the sound and video check.

- `profiles.py`: first run, profiles and their isolation, encryption off and on.
- `upgrade.py`: needs `NOLIVO_OLD`, the binary of the previous version.
