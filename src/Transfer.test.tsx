// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "./App";
import * as backup from "./api/backup";
import * as api from "./api/items";
import * as transfer from "./api/transfer";

vi.mock("./api/items");
vi.mock("./api/backup");
vi.mock("./api/vault");
vi.mock("./api/transfer");

const summary = { new: 2, identical: 1, duplicates: 0, conflicts: 1, attachments: 0, relations: 0 };

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("nolivo.lang", "en");
  vi.resetAllMocks();
  vi.mocked(api.listItems).mockResolvedValue([]);
  vi.mocked(api.recentItems).mockResolvedValue([]);
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(transfer.exportPackage).mockResolvedValue({ path: "/synthetic/e.zip", entries: 1 });
  vi.mocked(transfer.chooseImport).mockResolvedValue({ kind: "ready", token: "i1", path: "/synthetic/e.zip", summary });
  vi.mocked(transfer.confirmImport).mockResolvedValue(summary);
  vi.mocked(transfer.cancelImport).mockResolvedValue();
});
afterEach(cleanup);

const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const click = (name: string) => act(async () => void fireEvent.click(button(name)));
const open = async () => {
  await act(async () => void render(<App />));
  await click("Backup");
};

test("a plaintext export needs explicit intent", async () => {
  await open();
  expect(screen.getByText(/anyone who has the file can read everything/)).toBeTruthy();
  expect(button("Export…").disabled).toBe(true);
  await click("Export…");
  expect(transfer.exportPackage).not.toHaveBeenCalled();
  await act(async () => void fireEvent.click(screen.getByRole("checkbox", { name: /unencrypted copy/ })));
  await click("Export…");
  expect(transfer.exportPackage).toHaveBeenCalledOnce();
  expect(screen.getByText("/synthetic/e.zip")).toBeTruthy();
});

test("an import is previewed, and conflicts are left out unless asked", async () => {
  await open();
  await click("Choose a file to import…");
  expect(screen.getByRole("alertdialog")).toBeTruthy();
  expect(transfer.confirmImport).not.toHaveBeenCalled();
  await click("Import");
  expect(transfer.confirmImport).toHaveBeenCalledExactlyOnceWith("i1", false);
  expect(screen.getByText("Imported:")).toBeTruthy();
});

test("cancelling an import changes nothing", async () => {
  await open();
  await click("Choose a file to import…");
  await click("Cancel");
  expect(transfer.cancelImport).toHaveBeenCalled();
  expect(transfer.confirmImport).not.toHaveBeenCalled();
});
