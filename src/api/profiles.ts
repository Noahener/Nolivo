// Profiles, encryption choice and the Credits links.
import { invoke } from "@tauri-apps/api/core";
import type { ArchiveInfo, Profile, ProfileList } from "../types/profile";

export const listProfiles = () => invoke<ProfileList>("list_profiles");
export const createProfile = (name: string) => invoke<Profile>("create_profile", { name });
export const renameProfile = (id: string, name: string) => invoke<void>("rename_profile", { id, name });
export const deleteProfile = (id: string, confirmation: string) =>
  invoke<void>("delete_profile", { id, confirmation });
export const switchProfile = (id: string) => invoke<void>("switch_profile", { id });
export const archiveInfo = () => invoke<ArchiveInfo>("archive_info");
export const setupPlain = () => invoke<void>("setup_plain");
export const disableEncryption = (password: string) => invoke<void>("disable_encryption", { password });
export type CreditLink = "developer" | "repository" | "email" | "bug" | "bug_email";
export const openLink = (link: CreditLink) => invoke<void>("open_link", { link });
