// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "./App";
import * as backup from "./api/backup";
import * as api from "./api/items";
import * as profiles from "./api/profiles";
import * as share from "./api/share";
import * as vault from "./api/vault";
import { errorText, strings } from "./i18n";

vi.mock("./api/items");
vi.mock("./api/backup");
vi.mock("./api/profiles");
vi.mock("./api/share");
vi.mock("./api/vault");
vi.mock("./api/web");
vi.mock("./api/window");

/** Pretend to be a touch screen that is not wide. jsdom has no matchMedia of its own. */
beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("nolivo.lang", "en");
  localStorage.setItem("nolivo.onboarded", "yes");
  vi.stubGlobal("matchMedia", () => ({ matches: true, addEventListener() {}, removeEventListener() {} }));
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(api.listItems).mockResolvedValue([]);
  vi.mocked(api.recentItems).mockResolvedValue([]);
  vi.mocked(api.listTrash).mockResolvedValue([]);
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
  vi.mocked(profiles.listProfiles).mockResolvedValue({ profiles: [{ id: "default", name: "" }], active: "default" });
  vi.mocked(profiles.archiveInfo).mockResolvedValue({ encrypted: true, folder: "/data/nolivo" });
  vi.mocked(share.takeSharedItem).mockResolvedValue(null);
  vi.mocked(share.onSharedItem).mockResolvedValue(() => {});
  vi.mocked(vault.keychainStatus).mockResolvedValue({ available: false, remembered: false });
  vi.mocked(vault.plaintextFiles).mockResolvedValue([]);
  vi.mocked(vault.lockArchive).mockResolvedValue(undefined);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

const bar = async () => (await screen.findByRole("button", { name: "More" })).closest("nav")!;

test("a phone gets the bottom bar in place of the sidebar", async () => {
  const { container } = render(<App />);
  const nav = await bar();
  expect(container.querySelector(".sidebar")).toBeNull();
  fireEvent.click(within(nav).getByRole("button", { name: "Notes" }));
  expect(within(nav).getByRole("button", { name: "Notes" }).getAttribute("aria-current")).toBe("page");
});

test("the More sheet reaches the other places and closes", async () => {
  render(<App />);
  const nav = await bar();
  fireEvent.click(within(nav).getByRole("button", { name: "More" }));
  fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Trash" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(within(nav).getByRole("button", { name: "More" }).getAttribute("aria-current")).toBe("page");
});

test("quick capture is one touch away", async () => {
  render(<App />);
  await bar();
  fireEvent.click(screen.getByRole("button", { name: "Quick capture" }));
  expect(screen.getByRole("dialog", { name: "Quick capture" })).toBeTruthy();
});

test("hardware back button closes quick capture and returns to Home", async () => {
  render(<App />);
  const nav = await bar();
  fireEvent.click(within(nav).getByRole("button", { name: "Notes" }));
  expect(within(nav).getByRole("button", { name: "Notes" }).getAttribute("aria-current")).toBe("page");

  fireEvent.click(screen.getByRole("button", { name: "Quick capture" }));
  expect(screen.getByRole("dialog", { name: "Quick capture" })).toBeTruthy();

  await act(async () => void window.dispatchEvent(new PopStateEvent("popstate")));
  expect(screen.queryByRole("dialog")).toBeNull();

  await act(async () => void window.dispatchEvent(new PopStateEvent("popstate")));
  expect(within(nav).getByRole("button", { name: "Home" }).getAttribute("aria-current")).toBe("page");
});

test("incoming shared URL opens the calm ShareBanner", async () => {
  vi.mocked(share.takeSharedItem).mockResolvedValue({
    text: "Read later https://example.com/post",
    url: "https://example.com/post",
    received_at: Date.now(),
  });
  render(<App />);
  const banner = await screen.findByRole("region", { name: "Shared with Nolivo" });
  expect(within(banner).getByText("https://example.com/post")).toBeTruthy();
  fireEvent.click(within(banner).getByRole("button", { name: "Save to Web" }));
  expect(screen.queryByRole("region", { name: "Shared with Nolivo" })).toBeNull();
});

test("lock on background setting locks encrypted archive when hidden", async () => {
  localStorage.setItem("nolivo.bglock", "yes");
  render(<App />);
  await bar();
  Object.defineProperty(document, "visibilityState", { configurable: true, value: "hidden" });
  await act(async () => void document.dispatchEvent(new Event("visibilitychange")));
  expect(vault.lockArchive).toHaveBeenCalledOnce();
  Object.defineProperty(document, "visibilityState", { configurable: true, value: "visible" });
});

test("editor toolbar undo and redo buttons work on touch devices", async () => {
  render(<App />);
  const nav = await bar();
  fireEvent.click(within(nav).getByRole("button", { name: "Notes" }));
  fireEvent.click(await screen.findByRole("button", { name: "New note" }));
  const body = await screen.findByRole("textbox", { name: strings.en.body });
  fireEvent.change(body, { target: { value: "First line" } });
  fireEvent.change(body, { target: { value: "First line updated" } });
  expect((body as HTMLTextAreaElement).value).toBe("First line updated");

  fireEvent.click(screen.getByRole("button", { name: "Undo" }));
  expect((body as HTMLTextAreaElement).value).toBe("First line");

  fireEvent.click(screen.getByRole("button", { name: "Redo" }));
  expect((body as HTMLTextAreaElement).value).toBe("First line updated");
});

test("mobile error, share, and offline labels exist in both languages", () => {
  for (const t of [strings.en, strings.ar]) {
    expect(errorText(t, "not_on_mobile")).not.toBe(t.errors.unknown);
    expect(t.share.title).toBeTruthy();
    expect(t.web.offlineReady).toBeTruthy();
    expect(t.web.offlinePartial).toBeTruthy();
    expect(t.security.lockOnBackground).toBeTruthy();
    expect(t.markdown.undo).toBeTruthy();
    expect(t.markdown.redo).toBeTruthy();
  }
});
