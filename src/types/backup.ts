// Mirrors the serde types in src-tauri/src/commands/backup.rs.

export interface BackupInfo {
  entries: number;
  trashed: number;
  attachments: number;
  latest_change: number | null; // unix ms
}

export interface Created {
  path: string;
  info: BackupInfo;
}

export interface Preview {
  token: string;
  path: string;
  file_modified: number | null; // unix ms
  backup: BackupInfo;
  current: BackupInfo | null;
}

export interface Restored {
  previous: string | null;
}

export type Choice =
  | ({ kind: "ready" } & Preview)
  /** The current keys cannot open it. */
  | { kind: "needs_password"; path: string };
