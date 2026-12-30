// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "./App";
import * as backup from "./api/backup";
import * as api from "./api/items";
import type { Item } from "./types/item";

vi.mock("./api/items");
vi.mock("./api/backup");
vi.mock("./api/vault");
vi.mock("./api/transfer");

const trashed: Item = {
  id: "a", item_type: "journal", title: "Synthetic", body: "text", created_at: 0, modified_at: 0,
  event_date: null, event_precision: null, timeline_date: "2026-01-01", deleted_at: 0, tags: [],
};

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("nolivo.lang", "en");
  vi.resetAllMocks();
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(api.listItems).mockResolvedValue([]);
  vi.mocked(api.recentItems).mockResolvedValue([]);
  vi.mocked(api.listTrash).mockResolvedValue([trashed]);
  vi.mocked(api.purgeItem).mockResolvedValue();
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
});
afterEach(cleanup);

const start = () => act(async () => void render(<App />));
const click = (name: string) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));

test("the collapsed sidebar is remembered and keeps accessible names", async () => {
  await start();
  await click("Collapse sidebar");
  expect(localStorage.getItem("nolivo.sidebar")).toBe("collapsed");
  cleanup();
  await start();
  expect(screen.getByRole("button", { name: "Expand sidebar" })).toBeTruthy();
  for (const name of ["Home", "Journal", "Explore", "Trash", "Backup"]) {
    expect(screen.getByRole("button", { name })).toBeTruthy();
  }
});

test("theme and language choices still apply", async () => {
  await start();
  await click("Dark");
  expect(document.documentElement.dataset.theme).toBe("dark");
  await click("System");
  expect(document.documentElement.dataset.theme).toBeUndefined();
  await click("العربية");
  expect(document.documentElement.dir).toBe("rtl");
});

test("permanent deletion asks first, and Cancel is the default", async () => {
  await start();
  await click("Trash");
  await click("Delete forever");
  expect(api.purgeItem).not.toHaveBeenCalled();
  expect(document.activeElement?.textContent).toBe("Cancel");
  await click("Cancel");
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(api.purgeItem).not.toHaveBeenCalled();

  await click("Delete forever");
  await click("Confirm permanent deletion");
  expect(api.purgeItem).toHaveBeenCalledExactlyOnceWith("a");
});

test("shortcuts wait while a confirmation is open", async () => {
  await start();
  await click("Trash");
  await click("Delete forever");
  await act(async () => void fireEvent.keyDown(window, { code: "KeyN", ctrlKey: true }));
  expect(screen.getByRole("alertdialog")).toBeTruthy();
});

test("a failed load offers a retry instead of loading forever", async () => {
  vi.mocked(api.listTrash).mockRejectedValueOnce("database");
  await start();
  await click("Trash");
  expect(screen.queryByText("Loading…")).toBeNull();
  await click("Try again");
  expect(screen.getByText("Synthetic")).toBeTruthy();
});
