// Mirrors src-tauri/src/commands/security.rs and Vault::status.

/** What `archive_status` can say when the archive is not simply open. */
export const GATES = ["new", "plaintext", "locked"] as const;
export type Gate = (typeof GATES)[number];

export const PROBLEMS = [
  "newer_schema",
  "archive_busy",
  "archive_damaged",
  "archive_unopened",
  "restore_pending",
  "keys_missing",
  "keys_damaged",
  "archive_missing",
] as const;
export type Problem = (typeof PROBLEMS)[number];

export interface Keychain {
  available: boolean;
  remembered: boolean;
}

export const MIN_PASSWORD = 8;
