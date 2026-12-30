// @vitest-environment jsdom
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import App from "./App";
import * as backup from "./api/backup";
import * as api from "./api/items";

vi.mock("./api/items");
vi.mock("./api/backup");
vi.mock("./api/vault");
vi.mock("./api/transfer");
afterEach(cleanup);

test("Home asks for the recent entries only, not the whole timeline", async () => {
  localStorage.setItem("nolivo.lang", "en");
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
  vi.mocked(api.recentItems).mockResolvedValue([]);
  await act(async () => void render(<App />));
  expect(api.recentItems).toHaveBeenCalledWith(4);
  expect(api.listItems).not.toHaveBeenCalled();
  expect(screen.getByText(/Your archive is empty/)).toBeTruthy();
});
