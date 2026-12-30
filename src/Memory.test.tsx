// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "./App";
import * as backup from "./api/backup";
import * as api from "./api/items";
import type { Item, Memory } from "./types/item";

vi.mock("./api/items");
vi.mock("./api/backup");
vi.mock("./api/vault");
vi.mock("./api/transfer");
afterEach(cleanup);

const item: Item = {
  id: "a", item_type: "journal", title: "Balcony garden", body: "basil", created_at: 0, modified_at: 0,
  event_date: null, event_precision: null, timeline_date: "2025-03-01", deleted_at: null, tags: ["garden"],
};
const memory: Memory = {
  forgotten: [{ item, reasons: [{ type: "linked", count: 2 }, { type: "not_seen", days: 400 }] }],
  hidden: [{ item: { ...item, id: "b", title: "Kept away" }, kind: "hidden", until: null }],
};

beforeEach(() => {
  vi.resetAllMocks();
  localStorage.setItem("nolivo.lang", "en");
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
  vi.mocked(api.recentItems).mockResolvedValue([]);
  vi.mocked(api.memoryPage).mockResolvedValue(memory);
  vi.mocked(api.memoryTopics).mockResolvedValue({ tags: [{ name: "garden", count: 3 }], words: [] });
  vi.mocked(api.searchItems).mockResolvedValue([]);
  vi.mocked(api.listItems).mockResolvedValue([]);
  vi.mocked(api.dismissSuggestion).mockResolvedValue();
  vi.mocked(api.undoSuggestion).mockResolvedValue();
  vi.mocked(api.markReviewed).mockResolvedValue();
});

const click = async (name: string | RegExp) =>
  act(async () => void fireEvent.click(screen.getByRole("button", { name })));

async function openMemory() {
  await act(async () => void render(<App />));
  await click("Memory");
}

test("every suggestion says why it is shown", async () => {
  await openMemory();
  expect(screen.getByText("Entries you linked to it: 2")).toBeTruthy();
  expect(screen.getByText(/^Last seen .*months ago$/)).toBeTruthy();
});

test("dismissing offers undo, and undo takes it back", async () => {
  await openMemory();
  await click("Not relevant now");
  expect(api.dismissSuggestion).toHaveBeenCalledWith("a");
  expect(screen.getByText(/Removed from suggestions/)).toBeTruthy();
  await click("Undo");
  expect(api.undoSuggestion).toHaveBeenCalledWith("a");
  expect(screen.queryByText(/Removed from suggestions/)).toBeNull();
});

test("hidden entries can be allowed again, and reviewed ones are recorded", async () => {
  await openMemory();
  await click("Allow again");
  expect(api.undoSuggestion).toHaveBeenCalledWith("b");
  await click("Reviewed");
  expect(api.markReviewed).toHaveBeenCalledWith("a");
});

test("a topic searches for it", async () => {
  await openMemory();
  await click(/garden\s*3/);
  expect(screen.getByRole("searchbox")).toHaveProperty("value", "garden");
});

test("the page reads in Arabic", async () => {
  localStorage.setItem("nolivo.lang", "ar");
  await act(async () => void render(<App />));
  await click("الذاكرة");
  expect(screen.getByText("ماشفتهاش من فترة")).toBeTruthy();
  expect(screen.getByText("تدوينات ربطتها بيها: 2")).toBeTruthy();
});
