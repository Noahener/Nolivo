// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "./App";
import * as backup from "./api/backup";
import * as api from "./api/items";
import * as vault from "./api/vault";

vi.mock("./api/items");
vi.mock("./api/backup");
vi.mock("./api/vault");
vi.mock("./api/transfer");

const RECOVERY = "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG-HJKM";

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("nolivo.lang", "en");
  vi.resetAllMocks();
  vi.mocked(api.listItems).mockResolvedValue([]);
  vi.mocked(api.recentItems).mockResolvedValue([]);
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(vault.fetchDrafts).mockResolvedValue({});
  vi.mocked(vault.storeDraftValue).mockResolvedValue();
  vi.mocked(vault.keychainStatus).mockResolvedValue({ available: true, remembered: false });
  vi.mocked(vault.plaintextFiles).mockResolvedValue([]);
  vi.mocked(vault.setupBegin).mockResolvedValue(RECOVERY);
  vi.mocked(vault.setupConfirm).mockResolvedValue();
  vi.mocked(vault.unlock).mockResolvedValue(true);
  vi.mocked(vault.recover).mockResolvedValue();
  vi.mocked(vault.lockArchive).mockResolvedValue();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const start = () => act(async () => void render(<App />));
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const click = (name: string) => act(async () => void fireEvent.click(button(name)));
const type = (label: string, value: string) =>
  act(async () => void fireEvent.change(screen.getByLabelText(label), { target: { value } }));
const app = () => screen.queryByRole("navigation") !== null;
const says = (text: RegExp) => screen.queryByText(text) !== null;

test("first run needs a password and proof that the recovery key was saved", async () => {
  vi.mocked(backup.archiveStatus).mockResolvedValue("new");
  // A later run; the first one goes through onboarding (Profiles.test.tsx).
  localStorage.setItem("nolivo.onboarded", "yes");
  await start();
  expect(app()).toBe(false);
  await click("Continue");
  expect(screen.getByLabelText("Recovery key").textContent).toBe(RECOVERY);
  await type("New password", "long enough");
  await type("Repeat the new password", "long enough");
  await type("Type the last 4 characters of the recovery key", "HJKM");
  // The checkbox is still empty.
  expect(button("Create my archive").disabled).toBe(true);
  await act(async () => void fireEvent.click(screen.getByRole("checkbox")));

  await type("Repeat the new password", "something else");
  await click("Create my archive");
  expect(vault.setupConfirm).not.toHaveBeenCalled();
  expect(says(/not the same/)).toBe(true);

  await type("Repeat the new password", "long enough");
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  await click("Create my archive");
  expect(vault.setupConfirm).toHaveBeenCalledExactlyOnceWith("long enough", "HJKM");
  expect(app()).toBe(true);
});

test("an older archive is explained before it is encrypted", async () => {
  vi.mocked(backup.archiveStatus).mockResolvedValue("plaintext");
  await start();
  expect(says(/checks every entry against the original/)).toBe(true);
  expect(screen.queryByRole("button", { name: "Choose a backup file…" })).toBeNull();
});

test("a wrong password keeps the archive locked; the right one opens it", async () => {
  vi.mocked(backup.archiveStatus).mockResolvedValue("locked");
  vi.mocked(vault.unlock).mockRejectedValueOnce("wrong_password");
  await start();
  await type("Password", "nope");
  await click("Unlock");
  expect(screen.getByRole("alert").textContent).toContain("not right");
  expect(app()).toBe(false);
  expect(api.recentItems).not.toHaveBeenCalled();
  expect(vault.fetchDrafts).not.toHaveBeenCalled();

  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  await type("Password", "right one");
  await click("Unlock");
  expect(vault.unlock).toHaveBeenLastCalledWith("right one", false);
  expect(app()).toBe(true);
});

test("a forgotten password is replaced using the recovery key", async () => {
  vi.mocked(backup.archiveStatus).mockResolvedValue("locked");
  await start();
  await click("I forgot my password");
  await type("Recovery key", RECOVERY);
  await type("New password", "another one");
  await type("Repeat the new password", "another one");
  await click("Set the new password and unlock");
  expect(vault.recover).toHaveBeenCalledExactlyOnceWith(RECOVERY, "another one");
});

test("locking removes the content from the screen and reopening restores drafts", async () => {
  await start();
  await type("What would you like to remember?", "half a thought");
  expect(vault.storeDraftValue).toHaveBeenLastCalledWith("quick", "half a thought");
  vi.mocked(backup.archiveStatus).mockResolvedValue("locked");
  await act(async () => void fireEvent.keyDown(window, { key: "l", code: "KeyL", ctrlKey: true }));
  expect(vault.lockArchive).toHaveBeenCalled();
  expect(app()).toBe(false);
  expect(document.body.textContent).not.toContain("half a thought");

  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(vault.fetchDrafts).mockResolvedValue({ quick: "half a thought" });
  await type("Password", "right one");
  await click("Unlock");
  const box = screen.getByLabelText<HTMLTextAreaElement>("What would you like to remember?");
  expect(box.value).toBe("half a thought");
});

test("the archive locks after the chosen time without input", async () => {
  vi.useFakeTimers();
  localStorage.setItem("nolivo.autolock", "5");
  await start();
  await act(async () => vi.advanceTimersByTime(4 * 60_000));
  await act(async () => void fireEvent.keyDown(window, { key: "a" }));
  await act(async () => vi.advanceTimersByTime(4 * 60_000));
  expect(vault.lockArchive).not.toHaveBeenCalled();
  await act(async () => vi.advanceTimersByTime(2 * 60_000));
  expect(vault.lockArchive).toHaveBeenCalled();
});

test("drafts from an older version move to encrypted storage", async () => {
  localStorage.setItem("nolivo.quick", "old capture");
  localStorage.setItem("nolivo.draft.new", '{"title":"t"}');
  await start();
  expect(vault.storeDraftValue).toHaveBeenCalledWith("quick", "old capture");
  expect(vault.storeDraftValue).toHaveBeenCalledWith("draft.new", '{"title":"t"}');
  expect(localStorage.getItem("nolivo.quick")).toBeNull();
  expect(localStorage.getItem("nolivo.draft.new")).toBeNull();
});

test("an old draft that cannot be encrypted is not removed", async () => {
  localStorage.setItem("nolivo.quick", "old capture");
  vi.mocked(vault.storeDraftValue).mockRejectedValue("file_error");
  await start();
  expect(localStorage.getItem("nolivo.quick")).toBe("old capture");
});

test("a right password on a damaged archive leads to recovery", async () => {
  vi.mocked(backup.archiveStatus).mockResolvedValue("locked");
  vi.mocked(vault.unlock).mockRejectedValue("archive_damaged");
  await start();
  vi.mocked(backup.archiveStatus).mockResolvedValue("archive_damaged");
  await type("Password", "right one");
  await click("Unlock");
  expect(says(/appears to be damaged/)).toBe(true);
});

test("locking waits for a save that is still running", async () => {
  let finish: () => void = () => {};
  vi.mocked(api.createItem).mockImplementation(
    () => new Promise((resolve) => (finish = () => resolve({} as never))),
  );
  await start();
  await type("What would you like to remember?", "being saved");
  await click("Keep");
  await act(async () => void fireEvent.keyDown(window, { key: "l", code: "KeyL", ctrlKey: true }));
  expect(vault.lockArchive).not.toHaveBeenCalled();
  await act(async () => finish());
  expect(vault.storeDraftValue).toHaveBeenLastCalledWith("quick", null);
  expect(vault.lockArchive).toHaveBeenCalled();
});
