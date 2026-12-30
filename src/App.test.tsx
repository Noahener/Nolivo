// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "./App";
import * as backup from "./api/backup";
import * as api from "./api/items";
import * as transfer from "./api/transfer";
import type { Item, ItemInput } from "./types/item";

vi.mock("./api/items");
vi.mock("./api/backup");
vi.mock("./api/vault");
vi.mock("./api/transfer");

const entry = (id: string, input: Partial<ItemInput>): Item => ({
  id,
  item_type: "journal",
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
});

let store: Item[] = [];
/** Resolves the create/update call that is currently held open. */
let finishSave: () => void = () => {};

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("nolivo.lang", "en");
  store = [];
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  const held = (id: string, input: ItemInput) =>
    new Promise<Item>((resolve) => {
      finishSave = () => {
        const item = entry(id, input);
        store = [item, ...store.filter((i) => i.id !== id)];
        resolve(item);
      };
    });
  vi.mocked(api.createItem).mockImplementation((input) => held("saved", input));
  vi.mocked(api.updateItem).mockImplementation(held);
  vi.mocked(api.listItems).mockImplementation(async () => store);
  vi.mocked(api.recentItems).mockImplementation(async (limit) => store.slice(0, limit));
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
  vi.mocked(api.itemRelations).mockResolvedValue([]);
  vi.mocked(api.relatedItems).mockResolvedValue([]);
  vi.mocked(transfer.listAttachments).mockResolvedValue([]);
  vi.mocked(api.deleteItem).mockResolvedValue();
  vi.mocked(api.restoreItem).mockResolvedValue();
});
afterEach(cleanup);

const start = () => act(async () => void render(<App />));
const click = (name: string) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));
const type = (label: string, value: string) =>
  act(async () => void fireEvent.change(screen.getByLabelText(label), { target: { value } }));
const value = (label: string) => (screen.getByLabelText(label) as HTMLInputElement).value;

test("text typed while a new entry is saving is not lost", async () => {
  await start();
  await click("Journal");
  await click("New entry");
  await type("Write…", "first");
  await click("Save");
  await type("Write…", "first and more");
  await act(async () => finishSave());
  expect(value("Write…")).toBe("first and more");
});

test("saving a new entry does not pull the user back to it", async () => {
  await start();
  await click("Journal");
  await click("New entry");
  await type("Write…", "first");
  await click("Save");
  await click("Home");
  await act(async () => finishSave());
  expect(screen.getByLabelText("What would you like to remember?")).toBeTruthy();
});

test("quick capture keeps text typed during the save", async () => {
  await start();
  await type("What would you like to remember?", "one");
  await click("Keep");
  await type("What would you like to remember?", "one two");
  await act(async () => finishSave());
  expect(value("What would you like to remember?")).toBe("one two");
});

test("unsaved edits come back after trash and undo", async () => {
  store = [entry("a", { title: "Kept", body: "old" })];
  await start();
  await click("Journal");
  await act(async () => void fireEvent.click(screen.getByText("Kept")));
  await type("Write…", "unsaved work");
  await click("Move to trash");
  await click("Undo");
  expect(value("Write…")).toBe("unsaved work");
});
