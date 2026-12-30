# Backup and restore

A backup covers **one profile**: the one that is open.

## Back up

Backup → Back up now, then choose a place outside the Nolivo data folder,
preferably another drive. The file is checked after writing and never replaces
an existing one without your confirmation. There are no scheduled backups.

An encrypted profile's backup opens with the password or recovery key in use
when it was made. **An unencrypted profile's backup is readable by anyone.**
Unsaved drafts are not included.

## Restore

Backup → Choose a backup file (also offered during first run). Nolivo checks a
copy of the file, shows what it holds next to what you have, and replaces the
open archive only after you confirm. The replaced archive is kept in
`safety-backups/`, which Nolivo never empties.

An encrypted backup cannot replace an unencrypted archive: turn encryption on
first. To add its entries without replacing anything, use Import.

## Moving to another computer

Back up, copy the file, install Nolivo there and choose "Restore" during the
first run.
