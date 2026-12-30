// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "./App";
import { continueList, prefix, wrap } from "./components/Markdown";
import * as backup from "./api/backup";
import * as api from "./api/items";
import * as transfer from "./api/transfer";
import { forgetDrafts } from "./lib/draft";
import type { Item, ItemInput } from "./types/item";

vi.mock("./api/items");
vi.mock("./api/backup");
vi.mock("./api/vault");
vi.mock("./api/transfer");

let store: Item[] = [];
const make = (id: string, input: Partial<ItemInput>): Item => ({
  id,
  title: "",
  body: "",
  created_at: 0,
  modified_at: 0,
  event_date: null,
  event_precision: null,
  timeline_date: "2026-01-01",
  deleted_at: null,
  tags: [],
  ...input,
  item_type: input.item_type ?? "journal",
});

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("nolivo.lang", "en");
  forgetDrafts();
  store = [];
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(api.createItem).mockImplementation(async (input) => {
    const item = make(`id${store.length + 1}`, input);
    store = [item, ...store];
    return item;
  });
  vi.mocked(api.updateItem).mockImplementation(async (id, input) => {
    const item = make(id, { ...input, item_type: store.find((i) => i.id === id)?.item_type });
    store = store.map((i) => (i.id === id ? item : i));
    return item;
  });
  vi.mocked(api.listItems).mockImplementation(async () => store);
  vi.mocked(api.recentItems).mockImplementation(async () => store);
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
  vi.mocked(api.itemRelations).mockResolvedValue([]);
  vi.mocked(api.relatedItems).mockResolvedValue([]);
  vi.mocked(transfer.listAttachments).mockResolvedValue([]);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const start = () => act(async () => void render(<App />));
const click = (name: string | RegExp) =>
  act(async () => void fireEvent.click(screen.getByRole("button", { name })));
const type = (label: string, value: string) =>
  act(async () => void fireEvent.change(screen.getByLabelText(label), { target: { value } }));
const wait = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)));

test("journal and notes list only their own entries", async () => {
  store = [make("j", { title: "A day" }), make("n", { title: "A reference", item_type: "note" })];
  await start();
  await click("Journal");
  expect(screen.queryByText("A reference")).toBeNull();
  expect(screen.getByText("A day")).toBeTruthy();
  await click("Notes");
  expect(screen.queryByText("A day")).toBeNull();
  expect(screen.getByText("A reference")).toBeTruthy();
});

test("a new note autosaves once, keeps its editor and has no date", async () => {
  await start();
  vi.useFakeTimers();
  await click("Notes");
  await click("New note");
  expect(screen.queryByLabelText("When it happened")).toBeNull();
  const area = screen.getByLabelText("Write…");
  await type("Write…", "# Heading");
  await wait(1600);
  expect(api.createItem).toHaveBeenCalledTimes(1);
  expect(vi.mocked(api.createItem).mock.calls[0][0]).toMatchObject({ item_type: "note", event_date: null });
  expect(screen.getByLabelText("Write…")).toBe(area);
  await type("Write…", "# Heading\nmore");
  await wait(1600);
  expect(api.updateItem).toHaveBeenCalledTimes(1);
  expect(api.createItem).toHaveBeenCalledTimes(1);
});

test("a new journal entry is about today, and nothing is saved until it is written", async () => {
  await start();
  vi.useFakeTimers();
  await click("Journal");
  await click("New entry");
  await wait(3000);
  expect(api.createItem).not.toHaveBeenCalled();
  await type("Write…", "today");
  await wait(1600);
  expect(vi.mocked(api.createItem).mock.calls[0][0]).toMatchObject({ item_type: "journal", event_precision: "day" });
});

test("a failed autosave is not repeated until the text changes", async () => {
  vi.mocked(api.createItem).mockRejectedValue("db_error");
  await start();
  vi.useFakeTimers();
  await click("Notes");
  await click("New note");
  await type("Write…", "x");
  await wait(8000);
  expect(api.createItem).toHaveBeenCalledTimes(1);
});

test("reading mode renders Markdown without links, images or raw HTML", async () => {
  const body = "# Title\n\n[site](https://example.com) ![pic](https://example.com/a.png)\n\n<script>bad()</script>\n\n- [x] done";
  store = [make("n", { title: "md", body, item_type: "note" })];
  await start();
  await click("Notes");
  await act(async () => void fireEvent.click(screen.getByText("md")));
  await click("Read");
  const view = document.querySelector(".markdown")!;
  expect(view.querySelector("h2")?.textContent).toBe("Title");
  expect(view.querySelector("a, img, script")).toBeNull();
  expect(view.querySelector("input[type=checkbox]")).toBeTruthy();
  await click("Write");
  expect((screen.getByLabelText("Write…") as HTMLTextAreaElement).value).toBe(body);
});

test("quick capture saves to the chosen place without leaving the page", async () => {
  await start();
  await act(async () => void fireEvent.keyDown(window, { code: "KeyN", ctrlKey: true, shiftKey: true }));
  await type("Write it down…", "an idea");
  await act(async () => void fireEvent.click(screen.getByRole("radio", { name: "Notes" })));
  await act(async () => void fireEvent.keyDown(screen.getByLabelText("Write it down…"), { key: "Enter", ctrlKey: true }));
  expect(vi.mocked(api.createItem).mock.calls[0][0]).toMatchObject({ body: "an idea", item_type: "note" });
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.getByText("Saved to your notes.")).toBeTruthy();
  expect(screen.getByRole("heading", { level: 1 }).textContent).toMatch(/Good/);
});

test("closing quick capture keeps the text", async () => {
  await start();
  await click("Quick capture");
  await type("Write it down…", "later");
  await click("Cancel");
  await click("Quick capture");
  expect((screen.getByLabelText("Write it down…") as HTMLTextAreaElement).value).toBe("later");
});

test("formatting helpers", () => {
  expect(wrap({ text: "a b", start: 2, end: 3 }, "**").text).toBe("a **b**");
  expect(wrap({ text: "a **b**", start: 4, end: 5 }, "**").text).toBe("a b");
  expect(prefix({ text: "x\ny", start: 0, end: 3 }, "- ").text).toBe("- x\n- y");
  expect(continueList({ text: "2. two", start: 6, end: 6 })?.text).toBe("2. two\n3. ");
  expect(continueList({ text: "- [x] t", start: 7, end: 7 })?.text).toBe("- [x] t\n- [ ] ");
  expect(continueList({ text: "- ", start: 2, end: 2 })?.text).toBe("");
  expect(continueList({ text: "plain", start: 5, end: 5 })).toBeNull();
});

test("leaving a writing area and coming back keeps the open entry", async () => {
  store = [make("j", { title: "A day" })];
  await start();
  await click("Journal");
  await act(async () => void fireEvent.click(screen.getByText("A day")));
  await type("Write…", "unsaved");
  await click("Notes");
  expect(screen.queryByLabelText("Write…")).toBeNull();
  await click("Journal");
  expect((screen.getByLabelText("Write…") as HTMLTextAreaElement).value).toBe("unsaved");
});
