# Nolivo export format, version 4

Two kinds of package leave the app.

| | Encrypted package | Portable export |
| --- | --- | --- |
| Made by | "Back up now…" | "Export…", after ticking the unencrypted-copy box |
| File | `.nolivo-backup` | `.zip` |
| Protection | Encrypted. Opens with the password or recovery key of that day | **None.** Anyone with the file can read it |
| For | Keeping, restoring, moving between devices | Using your data outside Nolivo |

Both can be imported. An encrypted package is the backup format described in
[ARCHITECTURE.md](../ARCHITECTURE.md): `NOLIVOB1`, envelope length, envelope,
SQLCipher database.

## Portable export

A standard ZIP file.

```
nolivo.json                               every record; the only file an import reads besides attachments
attachments/<attachment id>               the bytes of each file
web/<capture id>/page.html                a saved page, cleaned
web/<capture id>/reader.html              its text and pictures
web/<capture id>/<number>                 each stored picture or font
readable/<type>/<day|undated>-<id>.md     one Markdown file per entry, for people and other tools
```

`readable/` leaves out entries in Trash. `nolivo.json` includes them, marked
with `deleted_at`, so a round trip is complete.

### `nolivo.json`

UTF-8 JSON. Times are Unix milliseconds. IDs are 1 to 64 ASCII letters, digits
or `-`.

```json
{
  "format": "nolivo-export",
  "version": 4,
  "items": [{
    "id": "…", "type": "journal", "title": "…", "body": "…",
    "created_at": 0, "modified_at": 0,
    "event_date": "2019-03-14", "event_precision": "day",
    "deleted_at": null, "tags": ["…"]
  }],
  "relations": [{ "source": "…", "target": "…", "kind": "related", "created_at": 0 }],
  "attachments": [{
    "id": "…", "item_id": "…", "name": "photo.jpg", "media_type": "image/jpeg",
    "size": 0, "sha256": "…64 hex characters…", "created_at": 0
  }],
  "feedback": [{ "item_id": "…", "snoozed_until": null,
                 "kind": "hidden", "decided_at": 0, "times": 1 }],
  "reviewed": [{ "item_id": "…", "at": 0 }],
  "captures": [{
    "id": "…", "item_id": "…", "url": "https://…", "final_url": "https://…",
    "captured_at": 0, "status": "complete", "note": "", "title": "…",
    "author": "", "publisher": "",
    "resources": [{ "seq": 0, "url": "", "media_type": "text/html",
                    "size": 0, "sha256": "…", "error": "" }]
  }]
}
```

- `library` (only on `type: "library"`): `{"attachment_id": "…"|null,
  "format": "pdf|epub|image|audio|video|text|link|other", "source_url": "",
  "author": "", "sha256": "…"}`. The file itself is that attachment.
- `type`: `journal`, `note`, `web` or `library`. Only a journal entry has an `event_date`.
- `captures`: resource 0 is `page.html`, resource 1 is `reader.html`; later
  numbers are pictures and fonts, referred to inside those two files by their
  number between U+E000 characters. A resource with an `error` has no member.
- `event_precision`: `day`, `month` or `year`; `null` when the date is unknown.
- `kind`: `related`, `continues`, `inspired_by` or `mentions`.
- `feedback`: what "On this day" and suggestions should not show again;
  `null` means never. `kind` is `snoozed`, `dismissed`, `hidden` or `null`.
- `reviewed`: entries marked "Reviewed". **When entries were opened, and how
  often, is not exported** (it says how you use the archive and an export is not
  encrypted). Encrypted backups keep it.

Not included: settings, unsaved drafts, keys, opening history.

A reader refuses a `version` newer than it knows: 0.8.0 refuses a version 4
package. This version also reads versions 1 to 3.

Importing adds the saved versions of a page that are not there yet (same entry,
time and address), after checking each file's SHA-256.

## Import rules

An import only adds. It never overwrites or deletes.

1. The file is copied aside and fully checked: structure, sizes, references, and
   the SHA-256 of every file to be added. One failure rejects the whole package.
2. The app shows what would happen and waits for confirmation.
3. An encrypted safety copy of the current archive is saved in `safety-backups/`.
4. Everything is added in one transaction.

| Case | Meaning | Result |
| --- | --- | --- |
| New | Unknown ID and content | Added with its ID |
| Already here | Same ID, same content | Skipped; missing files and links are added |
| Duplicate | Other ID, same content | Not added again; its files and links go to the entry already here |
| Conflict | Same ID, different content | Yours is kept. The imported version is skipped, or added as a separate entry if you choose |

"Content" is type, title, text, date and tags.

Limits: 256 MB for `nolivo.json`, 50 MB per file. Nothing is extracted to a path
taken from the package; members are read by exact name, so a crafted name cannot
write anywhere.
