# Decisions

One line per decision: date, decision, reason. Newest at the bottom.

- 2026-12-18 — Stack: Tauri 2 + React + TypeScript + Rust core (workspace crate `nolivo-core`). Reason: as per spec Draft 1.7, Section 12; to be confirmed by P1.
- 2026-12-18 — Mobile path: Tauri mobile (capture-first), feasibility checked in P5.
- 2026-12-24 — Schema v1 added ahead of the P2/P3/P8 gates, marked provisional. Reason: the product owner asked for a usable first version to build on.
- 2026-12-24 — Search uses an FTS5 trigram index over normalized Arabic/English text. Reason: finds words behind Arabic prefixes (ال، و، ب); provisional until P3.
- 2026-12-24 — Normalization unifies alef forms, ى/ي and ة/ه and drops diacritics. Reason: favors recall; to be measured in P3.
- 2026-12-24 — Plain-text editor for now, TipTap later. Reason: keep the first version small.
- 2026-12-24 — Fonts bundled (Newsreader, IBM Plex Sans Arabic). Reason: offline and consistent. Noto Naskh Arabic was rejected: it rendered with misaligned letters in WebKitGTK.
- 2026-12-24 — Vitest and Testing Library added as dev dependencies. Reason: UI tests for draft and save behavior.
- 2026-12-25 — Correction: the current specification is Draft 1.8; the 2026-12-18 stack line cites 1.7.
- 2026-12-25 — A backup is a single validated SQLite file; restore loads it through SQLite's backup API. Reason: atomic, no schema change.
- 2026-12-25 — Native dialogs via `tauri-plugin-dialog`, opened from Rust. Reason: the web view never handles file paths.
- 2026-12-25 — One instance per archive (lock file). Reason: a restore must not race another window.
- 2026-12-25 — No encryption until its design is documented and benchmarked.
- 2026-12-26 — `lucide-react` for icons. Reason: one consistent set, bundled, only used icons ship.
- 2026-12-26 — Inter and JetBrains Mono bundled via Fontsource. Reason: approved UI and technical type, no network.
- 2026-12-26 — A damaged archive is replaced through `nolivo.db.incoming`. Reason: the file's presence records an unfinished restore without a schema or a separate journal. Alternative: a marker file, which needs a second step to stay consistent.
- 2026-12-26 — Only an explicit healthy answer opens the app. Reason: an unknown state must not look healthy.
- 2026-12-27 — SQLCipher (`rusqlite` feature `bundled-sqlcipher-vendored-openssl`). Reason: established page-level encryption that keeps FTS5 and the schema. Cost: OpenSSL is built from source.
- 2026-12-27 — `argon2`, `chacha20poly1305`, `getrandom`, `zeroize` for key wrapping. Reason: maintained pure-Rust primitives. `serde_json` for the envelope file.
- 2026-12-27 — `keyring` for the optional OS secret store. Reason: one API over the three systems; pure Rust on Linux.
- 2026-12-27 — Data keys are random and wrapped twice (password, recovery key). Data-key rotation is not implemented; see docs/security.md.
- 2026-12-27 — A backup is now the envelope followed by the encrypted database, so it restores on any device.
- 2026-12-27 — Attachments are stored inside the encrypted database (schema v2). Reason: one transaction and one backup; no dangling references and no second encryption scheme. Alternative: encrypted files beside the database, which needs its own format and reference repair. Revisit for large media.
- 2026-12-27 — Portable export is a ZIP with JSON records and Markdown copies (`zip`, deflate only). Reason: open without Nolivo.
- 2026-12-27 — `sha2` for attachment integrity, `base64` for image preview and the keychain value.
- 2026-12-27 — Import merges and never overwrites; conflicts keep the local entry.
- 2026-12-28 — Markdown in a plain text area with a reading mode, rendered by `react-markdown` and `remark-gfm` (MIT). Reason: the stored text is exactly what was typed, and raw HTML is not rendered. A WYSIWYG editor would rewrite content; it replaces the earlier "TipTap later" note.
- 2026-12-28 — Journal and Notes share storage and differ in workflow. Reason: `item_type` already exists; no migration.
- 2026-12-28 — A new journal entry is dated today (it can be set to unknown). Quick capture stays undated and falls on the day written.
- 2026-12-28 — Web pages are fetched in Rust with `ureq` (rustls with `ring`, `webpki-roots`, gzip). Reason: a small blocking client that lets the app resolve names itself and refuse non-public addresses; no `aws-lc`. Cost: no system proxy, and the bundled root list instead of the operating system's.
- 2026-12-28 — `scraper` (with `ego-tree`) parses HTML, `url` resolves addresses, `encoding_rs` decodes non-UTF-8 pages. Reason: browser-grade parsing is needed to clean untrusted markup.
- 2026-12-28 — A saved page is rewritten from an allowlist and shown in an `iframe` with an empty `sandbox`. Reason: two independent barriers. Alternative: a separate web view per page, which would need its own permissions setup on three systems.
- 2026-12-28 — Page resources are stored in the encrypted database, like attachments, and inlined as `data:` when shown. Reason: one backup and one encryption scheme; no local server or file access for the viewer.
- 2026-12-28 — The app policy now allows `data:` fonts, `blob:` images, media and workers. Reason: the saved-page frame inherits the app policy. No remote source is allowed.
- 2026-12-28 — Library files are attachments in the encrypted database, copied in and out with SQLite incremental blob I/O. Reason: one encryption, backup and deletion path; a 500 MB file needs under 100 MB of memory. Alternative: a separate folder of encrypted files, which needs its own cryptography and consistency checks. Cost: the database and each backup grow with the library.
- 2026-12-28 — `pdfjs-dist` (6.5, legacy build) draws PDF pages; `roxmltree` reads EPUB packages; `tauri-plugin-opener` opens a file in another app, called from Rust only.
- 2026-12-28 — Opening in another app writes an unencrypted temporary copy after a warning, for a fixed list of types, removed at lock and at startup.

## Memory suggestions are counted rules (0.9.0)

No model and no new dependency. Every suggestion carries its reasons.

**On this day:** journal entries dated (or written) on this day in an earlier
year, then at most two saved pages or library items added on it.

**Related from the past** (and "Related" beside an entry): a shared tag 2 (1 if
the tag is on more than 20 entries and more than a fifth of the archive), each
shared word 1 (at most 3), linked to the same entry 2. Needs 3. Entries already
linked are listed as connections instead. Words are matched as written, after
Arabic normalization; this is not understanding of meaning.

**Not seen lately:** only entries not written, opened or reviewed for 30 days,
with at least 3 points from: links (2 each, at most 4), tags used on recent
entries (2 each, at most 4), two or more words from recent entries (at most 3),
opened 3 or more times (2). "Recent" is the 10 entries edited or opened in the
last 30 days. One point is taken off for each earlier snooze or dismissal (at
most 3). Age alone never counts.

**Choices:** "Not this week" 7 days; "Not relevant now" 90 days; "Never suggest"
until allowed again. All can be undone and none changes the entry. A dismissal
applies to the entry everywhere it could be suggested, not to one pair.

**Topics:** tags on 2 or more entries, and words in 3 or more of the latest 500
entries (first 4,000 characters of each) but not in more than half.

**Limits:** quality has not been measured on real archives; no stemming, so
"garden" and "gardens" differ; common Arabic prefixes are not removed; shared
project or topic fields do not exist beyond tags.
