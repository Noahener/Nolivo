# Schema v5 (provisional)

**Not frozen.** Phase 0 gates the real freeze on P2 (encryption), P3 (Arabic
search) and P8 (asset storage). Source: `crates/nolivo-core/src/migrations.rs`.

| Table | Holds |
| --- | --- |
| `items` | Entries. v1 adds `event_date`, `event_precision` |
| `tags`, `item_tags` | Tags by ID, unique on normalized name |
| `relations` | Directed, typed links; unique per pair and type |
| `resurfacing_feedback` | Snoozed (date) or never suggested (NULL) |
| `items_fts` | Derived trigram index over normalized text |
| `attachments` | One row per attached file: entry, name, type, size, SHA-256 (v2) |
| `attachment_data` | The file bytes (v2) |
| `web_captures` | One saved version of a web page: addresses, time, status, metadata, size (v3) |
| `web_resources` | The page, its reader text and each picture or font, with SHA-256, or why it is missing (v3) |

## Change from v0 (the P1 skeleton)

1. **Why:** timeline dates, tags, links, search and resurfacing need storage.
2. **Existing data:** `items` rows are kept unchanged; two nullable columns are added.
3. **Migration:** automatic, in one transaction, after copying the old file aside.
4. **Compatibility:** an app refuses to open an archive with a newer schema.
   The P1 build does not check this; do not use it on an upgraded archive.

## Change from v1 to v2

1. **Why:** attached files. Keeping the bytes in the database means encryption,
   backup, restore and transactions cover them, and a reference cannot dangle.
   Cost: the database and each backup grow by the size of the files (50 MB per
   file, 100 files per entry at most).
2. **Existing data:** nothing is changed; two empty tables are added.
3. **Migration:** automatic, in one transaction. An encrypted safety copy
   (`safety-backups/before-upgrade-*.nolivo-backup`) is saved first.
4. **Compatibility:** 0.4.0 and older refuse to open a v2 archive or restore a
   v2 backup. This version restores v1 backups.

Notes use the existing `items.item_type` column (`note`); no schema change.

## Change from v2 to v3

1. **Why:** saved web pages and their versions.
2. **Existing data:** nothing is changed; two empty tables are added. A saved
   page is an entry with `item_type = 'web'`, so tags, links, files, search,
   trash and permanent delete apply to it.
3. **Migration:** automatic, in one transaction, after an encrypted safety copy
   in `safety-backups/`.
4. **Compatibility:** 0.6.0 and older refuse to open a v3 archive or restore a
   v3 backup. This version restores v1 and v2 backups. To go back, restore the
   safety copy with the older app (entries made after the upgrade are not in it).

## Change from v3 to v4

1. **Why:** the library needs to know which attachment is an entry's own file,
   its kind, where it came from and who made it.
2. **Existing data:** nothing is changed; one empty table is added:
   `library_meta(item_id, attachment_id, format, source_url, author)`. A library
   entry is `item_type = 'library'`; its file is an ordinary attachment (up to
   500 MB instead of 50), so encryption, backups and deletion need nothing new.
3. **Migration:** automatic, in one transaction, after an encrypted safety copy.
4. **Compatibility:** 0.7.0 and older refuse a v4 archive or backup. This version
   restores v1 to v3 backups. To go back, restore the safety copy with the older
   app.

## Change from v4 to v5

1. **Why:** "not seen lately" needs to know when an entry was last opened or
   reviewed, and suggestion choices need to say what was chosen and how often.
2. **Existing data:** nothing is rewritten. One empty table
   `item_activity(item_id, last_opened, open_count, last_reviewed)`;
   `resurfacing_feedback` gains `kind`, `decided_at` (both empty for old rows)
   and `times` (1). An old row without a date still means "never suggest".
3. **Migration:** automatic, in one transaction, after an encrypted safety copy.
4. **Compatibility:** 0.8.0 and older refuse a v5 archive or backup. This version
   restores v1 to v4 backups. To go back, restore the safety copy with the older
   app. Permanent delete removes an entry's activity and choices.

## Not in the schema yet

Period (the fourth time field) and change log. Each
arrives as a new migration. Never edit a released one.
