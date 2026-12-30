// Keys, lock state and drafts. Secrets go to Rust and are not kept here.
import { invoke } from "@tauri-apps/api/core";
import type { Keychain } from "../types/vault";

export const setupBegin = () => invoke<string>("setup_begin");
export const setupConfirm = (password: string, confirmation: string) =>
  invoke<void>("setup_confirm", { password, confirmation });
export const unlock = (password: string, remember: boolean) =>
  invoke<boolean>("unlock", { password, remember });
export const recover = (recovery: string, password: string) =>
  invoke<void>("recover", { recovery, password });
export const lockArchive = () => invoke<void>("lock_archive");
export const changePassword = (current: string, next: string) =>
  invoke<void>("change_password", { current, new: next });
export const recoveryBegin = (password: string) => invoke<string>("recovery_begin", { password });
export const recoveryConfirm = (confirmation: string) =>
  invoke<void>("recovery_confirm", { confirmation });
export const keychainStatus = () => invoke<Keychain>("keychain_status");
export const setRemember = (enabled: boolean) => invoke<void>("set_remember", { enabled });
export const setAside = () => invoke<string>("set_aside");
export const plaintextFiles = () => invoke<string[]>("plaintext_files");
export const deletePlaintextFiles = () => invoke<number>("delete_plaintext_files");
export const fetchDrafts = () => invoke<Record<string, string>>("drafts");
export const storeDraftValue = (name: string, value: string | null) =>
  invoke<void>("set_draft", { name, value });
