// Mirrors crates/nolivo-core/src/library.rs and epub.rs.
import type { Item } from "./item";

export type Format = "pdf" | "epub" | "image" | "audio" | "video" | "text" | "link" | "other";

export interface LibraryEntry {
  item_id: string;
  /** Null for a saved link, or when the file is no longer there. */
  attachment_id: string | null;
  name: string;
  format: Format;
  media_type: string;
  size: number;
  source_url: string;
  author: string;
}

export interface StorageUse {
  library: number;
  attachments: number;
  web: number;
  trash: number;
  database: number;
  free: number;
}

export interface Added {
  added: number;
  duplicates: number;
  first: string | null;
  problem: string | null;
}

export interface Saved {
  item: Item;
  duplicate: boolean;
}

export interface Book {
  title: string;
  author: string;
  chapters: string[];
}
