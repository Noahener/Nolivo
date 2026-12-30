// The only place the UI talks to Rust.
import { invoke } from "@tauri-apps/api/core";
import type { HomeCards, Item, ItemInput, Memory, Relation, RelationKind, Suggestion, Topics } from "../types/item";

export const createItem = (input: ItemInput) => invoke<Item>("create_item", { input });
export const updateItem = (id: string, input: ItemInput) =>
  invoke<Item>("update_item", { id, input });
/** The most recently edited entries, newest first. */
export const recentItems = (limit: number) => invoke<Item[]>("recent_items", { limit });
export const listItems = () => invoke<Item[]>("list_items");
export const listTrash = () => invoke<Item[]>("list_trash");
export const deleteItem = (id: string) => invoke<void>("delete_item", { id });
export const restoreItem = (id: string) => invoke<void>("restore_item", { id });
export const purgeItem = (id: string) => invoke<void>("purge_item", { id });
export const searchItems = (query: string) => invoke<Item[]>("search_items", { query });
export const itemRelations = (id: string) => invoke<Relation[]>("item_relations", { id });
export const linkItems = (source: string, target: string, kind: RelationKind) =>
  invoke<void>("link_items", { source, target, kind });
export const unlinkItems = (id: string) => invoke<void>("unlink_items", { id });
export const relatedItems = (id: string) => invoke<Suggestion[]>("related_items", { id });
export const homeCards = () => invoke<HomeCards>("home_cards");
export const snoozeSuggestion = (id: string) => invoke<void>("snooze_suggestion", { id });
export const dismissSuggestion = (id: string) => invoke<void>("dismiss_suggestion", { id });
export const hideSuggestion = (id: string) => invoke<void>("hide_suggestion", { id });
export const undoSuggestion = (id: string) => invoke<void>("undo_suggestion", { id });
export const recordOpen = (id: string) => invoke<void>("record_open", { id });
export const markReviewed = (id: string) => invoke<void>("mark_reviewed", { id });
export const memoryPage = () => invoke<Memory>("memory_page");
export const memoryTopics = () => invoke<Topics>("memory_topics");
