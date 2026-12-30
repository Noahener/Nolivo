// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "./App";
import * as backup from "./api/backup";
import * as api from "./api/items";
import * as transfer from "./api/transfer";
import * as web from "./api/web";
import { forgetDrafts } from "./lib/draft";
import type { Item } from "./types/item";
import type { CaptureInfo } from "./types/web";

vi.mock("./api/items");
vi.mock("./api/backup");
vi.mock("./api/vault");
vi.mock("./api/transfer");
vi.mock("./api/web");

const item: Item = {
  id: "w1",
  item_type: "web",
  title: "A saved article",
  body: "words",
  created_at: 0,
  modified_at: 0,
  event_date: null,
  event_precision: null,
  timeline_date: "2026-01-01",
  deleted_at: null,
  tags: [],
};
const capture = (more: Partial<CaptureInfo> = {}): CaptureInfo => ({
  id: "c1",
  item_id: "w1",
  url: "https://example.org/a",
  final_url: "https://example.org/a",
  captured_at: 1_700_000_000_000,
  status: "complete",
  note: "",
  title: "A saved article",
  author: "",
  publisher: "",
  size: 2048,
  missing: 0,
  ...more,
});

let store: Item[] = [];

beforeEach(() => {
  vi.resetAllMocks();
  localStorage.clear();
  localStorage.setItem("nolivo.lang", "en");
  forgetDrafts();
  store = [];
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(api.listItems).mockImplementation(async () => store);
  vi.mocked(api.recentItems).mockImplementation(async () => store);
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
  vi.mocked(api.itemRelations).mockResolvedValue([]);
  vi.mocked(api.relatedItems).mockResolvedValue([]);
  vi.mocked(transfer.listAttachments).mockResolvedValue([]);
  vi.mocked(web.onProgress).mockResolvedValue(() => {});
  vi.mocked(web.cancelTask).mockResolvedValue();
  vi.mocked(web.listCaptures).mockResolvedValue([capture()]);
  vi.mocked(web.viewCapture).mockImplementation(async (_, reading) => ({
    html: reading ? "<p>reader</p>" : "<p>page</p>",
    missing: [],
  }));
});
afterEach(cleanup);

const start = () => act(async () => void render(<App />));
const click = (name: string | RegExp) =>
  act(async () => void fireEvent.click(screen.getByRole("button", { name })));
const openArchive = async () => {
  await start();
  await click("Web");
};
const save = async (address: string) => {
  await act(async () => void fireEvent.change(screen.getByLabelText("Page address"), { target: { value: address } }));
  await click("Save page");
};
const frame = () => document.querySelector("iframe") as HTMLIFrameElement;

test("saving a page opens it in a frame that may do nothing", async () => {
  vi.mocked(web.capturePage).mockImplementation(async () => {
    store = [item];
    return item;
  });
  await openArchive();
  await save("https://example.org/a");
  expect(web.capturePage).toHaveBeenCalledWith("https://example.org/a", null);
  expect(frame().getAttribute("sandbox")).toBe("");
  expect(frame().getAttribute("srcdoc")).toBe("<p>page</p>");
  expect(screen.getByText("https://example.org/a")).toBeTruthy();
  await click("Reader view");
  expect(frame().getAttribute("srcdoc")).toBe("<p>reader</p>");
  expect(frame().getAttribute("sandbox")).toBe("");
});

test("a refused address is explained and nothing is opened", async () => {
  vi.mocked(web.capturePage).mockRejectedValue("local_address");
  await openArchive();
  await save("http://127.0.0.1/");
  expect(screen.getByRole("alert").textContent).toMatch(/this computer or your local network/i);
  expect(frame()).toBeNull();
  // The address stays, so it can be corrected.
  expect((screen.getByLabelText("Page address") as HTMLInputElement).value).toBe("http://127.0.0.1/");
});

test("a running capture can be cancelled and cancelling is not an error", async () => {
  let stop: () => void = () => {};
  vi.mocked(web.capturePage).mockImplementation(
    () => new Promise((_, reject) => (stop = () => reject("cancelled"))),
  );
  await openArchive();
  await save("https://example.org/slow");
  expect((screen.getByRole("button", { name: "Save page" }) as HTMLButtonElement).disabled).toBe(true);
  await click("Cancel");
  expect(web.cancelTask).toHaveBeenCalled();
  await act(async () => stop());
  expect(screen.queryByRole("alert")).toBeNull();
  expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
});

test("an incomplete copy says so and lists what is missing", async () => {
  store = [item];
  vi.mocked(web.listCaptures).mockResolvedValue([capture({ status: "partial", missing: 1 })]);
  vi.mocked(web.viewCapture).mockResolvedValue({
    html: "<p>page</p>",
    missing: [{ url: "https://example.org/gone.png", reason: "fetch_not_found" }],
  });
  await openArchive();
  await click(/A saved article/);
  expect(screen.getByText("https://example.org/gone.png")).toBeTruthy();
  expect(screen.getByText(/incomplete/i)).toBeTruthy();
});

test("a saved page can be linked and can hold files like any entry", async () => {
  store = [item];
  await openArchive();
  await click(/A saved article/);
  expect(screen.getByRole("complementary", { name: "Connections" })).toBeTruthy();
  expect(transfer.listAttachments).toHaveBeenCalledWith("w1");
  expect(api.itemRelations).toHaveBeenCalledWith("w1");
});
