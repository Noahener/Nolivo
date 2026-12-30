// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "./App";
import * as backup from "./api/backup";
import * as api from "./api/items";
import * as library from "./api/library";
import * as transfer from "./api/transfer";
import * as web from "./api/web";
import { forgetDrafts } from "./lib/draft";
import type { Item } from "./types/item";
import type { LibraryEntry } from "./types/library";

vi.mock("./api/items");
vi.mock("./api/backup");
vi.mock("./api/vault");
vi.mock("./api/transfer");
vi.mock("./api/web");
vi.mock("./api/library");

const item: Item = {
  id: "l1",
  item_type: "library",
  title: "A stored thing",
  body: "",
  created_at: 0,
  modified_at: 0,
  event_date: null,
  event_precision: null,
  timeline_date: "2026-01-01",
  deleted_at: null,
  tags: [],
};
const entry = (more: Partial<LibraryEntry> = {}): LibraryEntry => ({
  item_id: "l1",
  attachment_id: "f1",
  name: "thing.bin",
  format: "other",
  media_type: "application/octet-stream",
  size: 2048,
  source_url: "",
  author: "",
  ...more,
});

let store: Item[] = [];

beforeEach(() => {
  vi.resetAllMocks();
  localStorage.clear();
  localStorage.setItem("nolivo.lang", "en");
  forgetDrafts();
  store = [item];
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(api.listItems).mockImplementation(async () => store);
  vi.mocked(api.recentItems).mockImplementation(async () => store);
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
  vi.mocked(api.itemRelations).mockResolvedValue([]);
  vi.mocked(api.relatedItems).mockResolvedValue([]);
  vi.mocked(transfer.listAttachments).mockResolvedValue([]);
  vi.mocked(web.onProgress).mockResolvedValue(() => {});
  vi.mocked(web.cancelTask).mockResolvedValue();
  vi.mocked(library.listLibrary).mockResolvedValue([entry()]);
  vi.mocked(library.storageUse).mockResolvedValue({
    library: 2048,
    attachments: 0,
    web: 0,
    trash: 0,
    database: 4096,
    free: 0,
  });
});
afterEach(cleanup);

const click = (name: string | RegExp) =>
  act(async () => void fireEvent.click(screen.getByRole("button", { name })));
const openLibrary = async () => {
  await act(async () => void render(<App />));
  await click("Library");
};
const openEntry = async () => {
  await openLibrary();
  await click(/A stored thing/);
};

test("a kind without a preview says so and offers nothing that runs", async () => {
  await openEntry();
  expect(screen.getByText(/no preview for this kind of file/i)).toBeTruthy();
  expect(library.readFile).not.toHaveBeenCalled();
});

test("opening in another app warns first and can be refused", async () => {
  await openEntry();
  await click("Open in another app");
  expect(screen.getByText(/unencrypted copy/i)).toBeTruthy();
  await click("Cancel");
  expect(library.openExternally).not.toHaveBeenCalled();
});

test("a missing file and a damaged file are reported", async () => {
  vi.mocked(library.verifyFile).mockResolvedValue(false);
  await openEntry();
  await click("Check file");
  expect(screen.getByRole("alert").textContent).toMatch(/damaged/i);
  cleanup();
  forgetDrafts();
  vi.mocked(library.listLibrary).mockResolvedValue([entry({ attachment_id: null })]);
  await openEntry();
  expect(screen.getByRole("alert").textContent).toMatch(/no longer in the archive/i);
});

test("a saved link shows its address and downloads nothing", async () => {
  vi.mocked(library.listLibrary).mockResolvedValue([
    entry({ attachment_id: null, format: "link", source_url: "https://example.org/talk" }),
  ]);
  await openEntry();
  expect(screen.getByText("https://example.org/talk")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Check file" })).toBeNull();
});

test("a failed import is explained and duplicates are mentioned", async () => {
  vi.mocked(library.addFiles).mockResolvedValue({
    added: 0,
    duplicates: 2,
    first: null,
    problem: "file_too_large",
  });
  await openLibrary();
  await click("Add files");
  expect(screen.getByRole("alert").textContent).toMatch(/500 MB/);
  expect(screen.getByText("2 of those were already in the library.")).toBeTruthy();
});

test("a link typed without https is passed on as typed", async () => {
  vi.mocked(library.addLink).mockRejectedValue("bad_url");
  await openLibrary();
  await act(
    async () =>
      void fireEvent.change(screen.getByLabelText("Link or file address"), {
        target: { value: "example.org/talk" },
      }),
  );
  await click("Save link");
  expect(library.addLink).toHaveBeenCalledWith("example.org/talk");
  expect(screen.getByRole("alert")).toBeTruthy();
});
