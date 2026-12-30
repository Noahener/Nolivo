// Mirrors the serde types in crates/nolivo-core.

export type DatePrecision = "day" | "month" | "year";
export type ItemKind = "journal" | "note" | "web" | "library";
export type RelationKind = "related" | "continues" | "inspired_by" | "mentions";

export interface Item {
  id: string;
  item_type: ItemKind;
  title: string;
  body: string;
  created_at: number; // unix ms
  modified_at: number;
  event_date: string | null; // YYYY-MM-DD
  event_precision: DatePrecision | null;
  timeline_date: string; // YYYY-MM-DD
  deleted_at: number | null;
  tags: string[];
}

export interface ItemInput {
  title: string;
  body: string;
  event_date: string | null;
  event_precision: DatePrecision | null;
  tags: string[];
  /** Set when created and never changed. */
  item_type?: ItemKind;
}

export interface Relation {
  id: string;
  kind: RelationKind;
  outgoing: boolean;
  other: Item;
}

export type Reason =
  | { type: "on_this_day"; years: number }
  | { type: "added_on_this_day"; years: number }
  | { type: "linked"; count: number }
  | { type: "recent_tags"; tags: string[] }
  | { type: "recent_words"; words: string[] }
  | { type: "often_opened"; times: number }
  | { type: "not_seen"; days: number }
  | { type: "shared_tags"; tags: string[] }
  | { type: "shared_words"; words: string[] }
  | { type: "near_link" };

export interface Suggestion {
  item: Item;
  reasons: Reason[];
}

export interface HomeCards {
  on_this_day: Suggestion[];
  related_from_past: Suggestion[];
}

export interface HiddenSuggestion {
  item: Item;
  kind: "snoozed" | "dismissed" | "hidden";
  until: string | null;
}

export interface Memory {
  forgotten: Suggestion[];
  hidden: HiddenSuggestion[];
}

export interface Topics {
  tags: { name: string; count: number }[];
  words: { name: string; count: number }[];
}
