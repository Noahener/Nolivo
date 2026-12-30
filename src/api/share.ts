// Incoming URLs or text shared from other apps (OS Share Sheet).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface SharedItem {
  text: string;
  url: string | null;
  received_at: number;
}

export const takeSharedItem = () => invoke<SharedItem | null>("take_shared_item");

export const onSharedItem = (report: (item: SharedItem) => void) =>
  listen<SharedItem>("shared-item", (event) => report(event.payload));
