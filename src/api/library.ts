// The library. Files are picked and read in Rust.
import { invoke } from "@tauri-apps/api/core";
import type { Added, Book, LibraryEntry, Saved, StorageUse } from "../types/library";

export const listLibrary = () => invoke<LibraryEntry[]>("list_library");
export const addFiles = () => invoke<Added | null>("add_library_files");
export const addLink = (url: string) => invoke<Saved>("add_library_link", { url });
export const downloadFile = (url: string) => invoke<Saved>("download_to_library", { url });
export const describe = (itemId: string, author: string, sourceUrl: string) =>
  invoke<void>("describe_library", { itemId, author, sourceUrl });
export const storageUse = () => invoke<StorageUse>("storage_use");
export const readFile = (id: string) => invoke<ArrayBuffer>("read_library_file", { id });
export const verifyFile = (id: string) => invoke<boolean>("verify_library_file", { id });
export const openBook = (id: string) => invoke<Book>("open_book", { id });
export const bookChapter = (id: string, index: number) =>
  invoke<string>("book_chapter", { id, index });
export const openExternally = (id: string) => invoke<void>("open_externally", { id });
