// Unsaved text is kept so switching pages, locking or closing the window does
// not lose it. It lives in an encrypted file (see Vault::set_draft), mirrored
// here while the archive is open. It is cleared once the entry is saved.
import { listProfiles } from "../api/profiles";
import { fetchDrafts, storeDraftValue } from "../api/vault";
import { DEFAULT_PROFILE } from "../types/profile";
import type { DatePrecision, Item, ItemInput } from "../types/item";

export interface Draft {
  title: string;
  body: string;
  precision: DatePrecision | null;
  date: string; // YYYY-MM-DD, or "" while unset
  tags: string[];
  tagText: string;
}

export const draftFrom = (item: Item | null): Draft => ({
  title: item?.title ?? "",
  body: item?.body ?? "",
  precision: item?.event_precision ?? null,
  date: item?.event_date ?? "",
  tags: item?.tags ?? [],
  tagText: "",
});

export const toInput = (d: Draft): ItemInput => ({
  title: d.title,
  body: d.body,
  event_precision: d.precision,
  event_date: d.precision ? d.date : null,
  tags: d.tagText.trim() ? [...d.tags, d.tagText] : d.tags,
});

const entryName = (id: string) => `draft.${id}`;
const QUICK = "quick";
const CAPTURE = "capture";

let cache = new Map<string, string>();
let onFailure: () => void = () => {};

/** Called if a draft cannot be written to disk. */
export const onDraftFailure = (report: () => void) => {
  onFailure = report;
};

function write(name: string, value: string | null): void {
  if ((cache.get(name) ?? null) === value) return;
  if (value === null) cache.delete(name);
  else cache.set(name, value);
  void Promise.resolve(storeDraftValue(name, value)).catch(() => onFailure());
}

/** Drafts written by 0.3 and earlier were unencrypted, in the web view's storage. */
async function moveOldDrafts(): Promise<void> {
  // They belong to the only archive there was then: the default profile's.
  const active = await Promise.resolve()
    .then(listProfiles)
    .then((list) => list?.active, () => undefined);
  if (active !== undefined && active !== DEFAULT_PROFILE) return;
  const keys = Array.from({ length: localStorage.length }, (_, i) => localStorage.key(i) ?? "");
  for (const key of keys) {
    const name =
      key === "nolivo.quick" ? QUICK : key.startsWith("nolivo.draft.") ? key.slice(7) : null;
    const value = name && localStorage.getItem(key);
    if (!name || value === null || value === "") continue;
    if (!cache.has(name)) {
      // Removed from the old place only after the encrypted write succeeded.
      await storeDraftValue(name, value);
      cache.set(name, value);
    }
    localStorage.removeItem(key);
  }
}

/** Call once the archive is open, before any page reads a draft. */
export async function initDrafts(): Promise<void> {
  cache = new Map(Object.entries((await fetchDrafts()) ?? {}));
  await moveOldDrafts();
}

const saving = new Set<Promise<unknown>>();

/** A save clears its draft when it ends, so locking waits for it. */
export function whileSaving<T>(work: Promise<T>): Promise<T> {
  saving.add(work);
  void work.finally(() => saving.delete(work)).catch(() => {});
  return work;
}

export const savesDone = () => Promise.allSettled([...saving]);

export const forgetDrafts = () => {
  cache = new Map();
};

const isDraft = (v: unknown): v is Draft => {
  const d = v as Partial<Draft> | null;
  return (
    !!d &&
    typeof d.title === "string" &&
    typeof d.body === "string" &&
    typeof d.date === "string" &&
    typeof d.tagText === "string" &&
    Array.isArray(d.tags) &&
    d.tags.every((t) => typeof t === "string") &&
    (d.precision === null || ["day", "month", "year"].includes(d.precision as string))
  );
};

export function loadDraft(id: string): Draft | null {
  try {
    const value: unknown = JSON.parse(cache.get(entryName(id)) ?? "null");
    return isDraft(value) ? value : null;
  } catch {
    return null;
  }
}

export function storeDraft(id: string, draft: Draft | null): void {
  write(entryName(id), draft ? JSON.stringify(draft) : null);
}

export const readQuick = () => cache.get(QUICK) ?? "";
export const writeQuick = (text: string) => write(QUICK, text || null);
export const readCapture = () => cache.get(CAPTURE) ?? "";
export const writeCapture = (text: string) => write(CAPTURE, text || null);

/** How many pieces of unsaved text are kept. */
export function countDrafts(): number {
  const entries = [...cache.keys()].filter((k) => k.startsWith(entryName(""))).length;
  return entries + (readQuick().trim() ? 1 : 0) + (readCapture().trim() ? 1 : 0);
}
