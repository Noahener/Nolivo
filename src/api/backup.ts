// Backup and restore. File paths are chosen in Rust, never sent from here.
import { invoke } from "@tauri-apps/api/core";
import type { Choice, Created, Restored } from "../types/backup";

export const archiveStatus = () => invoke<string>("archive_status");
export const createBackup = () => invoke<Created | null>("create_backup");
export const chooseBackup = () => invoke<Choice | null>("choose_backup");
export const openChosenBackup = (secret: string) =>
  invoke<Choice>("open_chosen_backup", { secret });
export const confirmRestore = (token: string) => invoke<Restored>("confirm_restore", { token });
export const cancelRestore = () => invoke<void>("cancel_restore");
