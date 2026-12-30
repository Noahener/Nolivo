// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "./App";
import * as backup from "./api/backup";
import * as api from "./api/items";

vi.mock("./api/items");
vi.mock("./api/backup");
vi.mock("./api/vault");
vi.mock("./api/transfer");

const preview = {
  kind: "ready" as const,
  token: "t1",
  path: "/synthetic/old.nolivo-backup",
  file_modified: 0,
  backup: { entries: 2, trashed: 0, attachments: 0, latest_change: 0 },
  current: { entries: 5, trashed: 1, attachments: 0, latest_change: 0 },
};

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("nolivo.lang", "en");
  vi.resetAllMocks();
  vi.mocked(api.listItems).mockResolvedValue([]);
  vi.mocked(api.recentItems).mockResolvedValue([]);
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(backup.chooseBackup).mockResolvedValue(preview);
  vi.mocked(backup.cancelRestore).mockResolvedValue();
  vi.mocked(backup.confirmRestore).mockResolvedValue({ previous: "/synthetic/safety" });
});
afterEach(cleanup);

const start = () => act(async () => void render(<App />));
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const click = (name: string) => act(async () => void fireEvent.click(button(name)));
const openPreview = async () => {
  await start();
  await click("Backup");
  await click("Choose a backup file…");
};

test("restore needs an explicit confirmation", async () => {
  await openPreview();
  expect(screen.getByRole("alertdialog")).toBeTruthy();
  expect(document.activeElement).toBe(button("Cancel"));
  expect(button("Replace my archive").disabled).toBe(true);
  await click("Replace my archive");
  expect(backup.confirmRestore).not.toHaveBeenCalled();

  await act(async () => void fireEvent.click(screen.getByRole("checkbox", { name: /I understand/ })));
  await click("Replace my archive");
  expect(backup.confirmRestore).toHaveBeenCalledExactlyOnceWith("t1");
  expect(screen.getByText("Your archive was restored.")).toBeTruthy();
  expect(screen.getByText("/synthetic/safety")).toBeTruthy();
});

test("cancelling changes nothing and drops the checked copy", async () => {
  await openPreview();
  await click("Cancel");
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(backup.cancelRestore).toHaveBeenCalled();
  expect(backup.confirmRestore).not.toHaveBeenCalled();
});

test("warns about unsaved drafts", async () => {
  localStorage.setItem("nolivo.draft.abc", "{}");
  await openPreview();
  expect(screen.getByText(/Unsaved drafts on this device/)).toBeTruthy();
});

test("a rejected file or failed restore is explained", async () => {
  vi.mocked(backup.chooseBackup).mockRejectedValueOnce("backup_damaged");
  await openPreview();
  expect(screen.getByRole("alert").textContent).toContain("damaged and was not restored");
  expect(screen.queryByRole("alertdialog")).toBeNull();

  vi.mocked(backup.confirmRestore).mockRejectedValueOnce("restore_failed");
  await click("Choose a backup file…");
  await act(async () => void fireEvent.click(screen.getByRole("checkbox", { name: /I understand/ })));
  await click("Replace my archive");
  expect(screen.getByRole("alert").textContent).toContain("previous archive has not been deleted");
  expect(screen.queryByText("Your archive was restored.")).toBeNull();
});

test("an existing file is never reported as overwritten", async () => {
  vi.mocked(backup.createBackup).mockRejectedValue("backup_exists");
  await start();
  await click("Backup");
  await click("Back up now…");
  expect(screen.getByRole("alert").textContent).toContain("never overwrites");
});

test("a damaged archive opens the recovery screen", async () => {
  vi.mocked(backup.archiveStatus).mockResolvedValue("archive_damaged");
  await start();
  expect(screen.getByText("Your archive could not be opened")).toBeTruthy();
  expect(screen.queryByRole("navigation")).toBeNull();
  await click("Choose a backup file…");
  await act(async () => void fireEvent.click(screen.getByRole("checkbox", { name: /I understand/ })));
  await click("Replace my archive");
  // The app asks the core again instead of assuming the restore opened it.
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  await click("Open the archive");
  expect(screen.getByRole("navigation")).toBeTruthy();
});

test.each(["newer_schema", "archive_busy"])("%s offers no restore", async (reason) => {
  vi.mocked(backup.archiveStatus).mockResolvedValue(reason);
  await start();
  expect(screen.queryByRole("button", { name: "Choose a backup file…" })).toBeNull();
});
