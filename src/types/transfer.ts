// Mirrors src-tauri/src/commands/transfer.rs.

export interface Attachment {
  id: string;
  item_id: string;
  name: string;
  media_type: string;
  size: number;
  created_at: number;
}

export interface Exported {
  path: string;
  entries: number;
}

export interface ImportSummary {
  new: number;
  identical: number;
  duplicates: number;
  conflicts: number;
  attachments: number;
  relations: number;
}

export type ImportChoice =
  | { kind: "ready"; token: string; path: string; summary: ImportSummary }
  | { kind: "needs_password"; path: string };
