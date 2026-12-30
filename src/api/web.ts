// Saved web pages. Downloading happens in Rust.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Item } from "../types/item";
import type { CaptureInfo, CaptureView, TaskProgress } from "../types/web";

export const capturePage = (url: string, itemId: string | null) =>
  invoke<Item>("capture_page", { url, itemId });
export const cancelTask = () => invoke<void>("cancel_task");
export const listCaptures = (itemId: string) => invoke<CaptureInfo[]>("list_captures", { itemId });
export const viewCapture = (id: string, reading: boolean) =>
  invoke<CaptureView>("view_capture", { id, reading });
export const removeCapture = (id: string) => invoke<void>("remove_capture", { id });
/** Returns a function that stops listening. */
export const onProgress = (seen: (progress: TaskProgress) => void) =>
  listen<TaskProgress>("task-progress", (event) => seen(event.payload));
