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

const UNKNOWN = "Nolivo could not check your archive";

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("nolivo.lang", "en");
  vi.resetAllMocks();
  vi.mocked(api.listItems).mockResolvedValue([]);
  vi.mocked(api.recentItems).mockResolvedValue([]);
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
});
afterEach(cleanup);

const start = () => act(async () => void render(<App />));
const click = (name: string) =>
  act(async () => void fireEvent.click(screen.getByRole("button", { name })));
const shows = (text: string) => screen.queryByText(text) !== null;
const app = () => screen.queryByRole("navigation") !== null;

test("a confirmed healthy archive opens the app", async () => {
  await start();
  expect(app()).toBe(true);
});

test.each([
  ["archive_damaged", "appears to be damaged", true],
  ["archive_unopened", "could not be read", true],
  ["newer_schema", "newer version", false],
  ["archive_busy", "Another program", false],
  ["restore_pending", "open it again to complete it", false],
])("%s explains itself and offers only safe actions", async (problem, message, canRestore) => {
  vi.mocked(backup.archiveStatus).mockResolvedValue(problem);
  await start();
  expect(app()).toBe(false);
  expect(screen.getByText(new RegExp(message))).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Choose a backup file…" }) !== null).toBe(canRestore);
});

test("a failed status command is never treated as healthy", async () => {
  vi.mocked(backup.archiveStatus).mockRejectedValue("command not found");
  await start();
  expect(app()).toBe(false);
  expect(shows(UNKNOWN)).toBe(true);
  expect(screen.queryByRole("button", { name: "Choose a backup file…" })).toBeNull();
  expect(api.recentItems).not.toHaveBeenCalled();

  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  await click("Try again");
  expect(app()).toBe(true);
});

test.each([undefined, "", "something_new", 0, { ok: true }])(
  "an unexpected answer (%j) is not treated as healthy",
  async (answer) => {
    vi.mocked(backup.archiveStatus).mockResolvedValue(answer as unknown as string);
    await start();
    expect(app()).toBe(false);
    expect(shows(UNKNOWN)).toBe(true);
  },
);

test("a restore that leaves the archive closed leads to recovery", async () => {
  vi.mocked(backup.chooseBackup).mockResolvedValue({
    kind: "ready",
    token: "t",
    path: "/synthetic/a.nolivo-backup",
    file_modified: 0,
    backup: { entries: 1, trashed: 0, attachments: 0, latest_change: 0 },
    current: null,
  });
  vi.mocked(backup.confirmRestore).mockRejectedValue("restore_pending");
  await start();
  await click("Backup");
  await click("Choose a backup file…");
  await act(async () => void fireEvent.click(screen.getByRole("checkbox", { name: /I understand/ })));
  vi.mocked(backup.archiveStatus).mockResolvedValue("restore_pending");
  await click("Replace my archive");
  expect(app()).toBe(false);
  expect(screen.getAllByText(/open it again to complete it/).length).toBeGreaterThan(0);
});
