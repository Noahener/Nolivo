// Export, import and attachments. File paths are chosen in Rust.
import { invoke } from "@tauri-apps/api/core";
import type { Attachment, Exported, ImportChoice, ImportSummary } from "../types/transfer";

export const exportPackage = () => invoke<Exported | null>("export_package");
export const chooseImport = () => invoke<ImportChoice | null>("choose_import");
export const openChosenImport = (secret: string) =>
  invoke<ImportChoice>("open_chosen_import", { secret });
export const confirmImport = (token: string, copyConflicts: boolean) =>
  invoke<ImportSummary>("confirm_import", { token, copyConflicts });
export const cancelImport = () => invoke<void>("cancel_import");
export const listAttachments = (itemId: string) =>
  invoke<Attachment[]>("list_attachments", { itemId });
export const addAttachments = (itemId: string) => invoke<number>("add_attachments", { itemId });
export const previewAttachment = (id: string) =>
  invoke<string | null>("preview_attachment", { id });
export const saveAttachment = (id: string) => invoke<string | null>("save_attachment", { id });
export const removeAttachment = (id: string) => invoke<void>("remove_attachment", { id });
