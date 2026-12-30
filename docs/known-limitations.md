# Known limitations (1.0.0)

**Platforms**
- Windows has never been run on real Windows; macOS not built. No code signing.
- No screen reader testing; high-DPI scaling not checked.

**Security**
- No external audit. An open archive is visible to software running as you.
- Changing the password does not change the data key; old backups keep opening
  with old secrets.
- Deleted or decrypted data may remain recoverable from the disk, especially
  SSDs, and in system snapshots.
- Profiles do not separate people sharing one computer login.
- Safety copies are never deleted automatically; they take space.

**Features**
- No sync, mobile app, system-wide capture or scheduled backups.
- Markdown: no inline images or openable links, no visual editor.
- No folders or notebooks; Explore does not show links between entries.
- File contents (PDF and other library files) are not indexed for search.
- Saved pages: no scripts, logins or streaming; no system proxy; not tried
  against public websites from the build environment.
- PDF viewer without text selection or search; some images and fonts may not draw.
- Files: 50 MB per attachment, 500 MB per library file, 100 MB per download,
  200 MB to view inside the app.
- Very large archives: Journal and Explore load every entry at once.
