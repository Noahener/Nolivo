// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "./App";
import * as backup from "./api/backup";
import * as api from "./api/items";
import * as profiles from "./api/profiles";
import * as vault from "./api/vault";
import * as frame from "./api/window";

vi.mock("./api/items");
vi.mock("./api/backup");
vi.mock("./api/vault");
vi.mock("./api/transfer");
vi.mock("./api/profiles");
vi.mock("./api/library");
vi.mock("./api/window");

const TWO = {
  profiles: [{ id: "default", name: "" }, { id: "w1", name: "Work" }],
  active: "default",
};
const reload = vi.fn();

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("nolivo.lang", "en");
  localStorage.setItem("nolivo.onboarded", "yes");
  vi.resetAllMocks();
  Object.defineProperty(window, "location", { configurable: true, value: { ...window.location, reload } });
  vi.mocked(api.listItems).mockResolvedValue([]);
  vi.mocked(api.recentItems).mockResolvedValue([]);
  vi.mocked(api.homeCards).mockResolvedValue({ on_this_day: [], related_from_past: [] });
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(vault.fetchDrafts).mockResolvedValue({});
  vi.mocked(vault.keychainStatus).mockResolvedValue({ available: false, remembered: false });
  vi.mocked(vault.plaintextFiles).mockResolvedValue([]);
  vi.mocked(vault.setupBegin).mockResolvedValue("AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG-HJKM");
  vi.mocked(profiles.listProfiles).mockResolvedValue(TWO);
  vi.mocked(profiles.archiveInfo).mockResolvedValue({ encrypted: true, folder: "/data/nolivo" });
  for (const call of [profiles.switchProfile, profiles.deleteProfile, profiles.setupPlain,
    profiles.disableEncryption, profiles.renameProfile, profiles.openLink, vault.lockArchive]) {
    vi.mocked(call).mockResolvedValue(undefined);
  }
});
afterEach(cleanup);

const start = () => act(async () => void render(<App />));
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const click = (name: string) => act(async () => void fireEvent.click(button(name)));
const check = (name: string | RegExp) => act(async () => void fireEvent.click(screen.getByLabelText(name)));
const type = (label: string | RegExp, value: string) =>
  act(async () => void fireEvent.change(screen.getByLabelText(label), { target: { value } }));
const says = (text: RegExp) => screen.queryByText(text) !== null;
const settings = async (tab: string) => {
  await click("Settings");
  await click(tab);
};

test("switching asks the core and starts from a fresh page", async () => {
  await start();
  await settings("Profiles");
  await click("Switch");
  await act(async () => {});
  expect(profiles.switchProfile).toHaveBeenCalledExactlyOnceWith("w1");
  expect(reload).toHaveBeenCalled();
});

test("deleting needs the exact name; the first profile offers no deletion", async () => {
  await start();
  await settings("Profiles");
  expect(screen.getAllByRole("button", { name: "Delete" })).toHaveLength(1);
  await click("Delete");
  expect(says(/removed permanently/)).toBe(true);
  await type("Type the profile name to confirm", "work");
  expect(button("Delete permanently").disabled).toBe(true);
  await type("Type the profile name to confirm", "Work");
  await click("Delete permanently");
  expect(profiles.deleteProfile).toHaveBeenCalledExactlyOnceWith("w1", "Work");
});

test("an unencrypted profile says so and offers no lock", async () => {
  vi.mocked(profiles.archiveInfo).mockResolvedValue({ encrypted: false, folder: "/data/nolivo" });
  await start();
  expect(screen.queryByRole("button", { name: "Lock now" })).toBeNull();
  await settings("Security & Privacy");
  expect(says(/This profile is not encrypted/)).toBe(true);
  expect(screen.queryByLabelText("Lock automatically")).toBeNull();
  expect(button("Turn on encryption")).toBeTruthy();
});

test("turning encryption off needs the password and an explicit acknowledgement", async () => {
  await start();
  await settings("Security & Privacy");
  const form = within(button("Turn off encryption").closest("form")!);
  await act(async () => void fireEvent.change(form.getByLabelText("Password"), { target: { value: "correct horse 1" } }));
  expect(button("Turn off encryption").disabled).toBe(true);
  await check("I understand that my archive will be readable without a password");
  await click("Turn off encryption");
  expect(profiles.disableEncryption).toHaveBeenCalledExactlyOnceWith("correct horse 1");
});

test("the first run explains, then creates the archive the chosen way", async () => {
  localStorage.removeItem("nolivo.onboarded");
  vi.mocked(backup.archiveStatus).mockResolvedValue("new");
  vi.mocked(profiles.listProfiles).mockResolvedValue({ profiles: TWO.profiles.slice(0, 1), active: "default" });
  await start();
  expect(says(/Your Life\. Your Knowledge/)).toBe(true);
  await click("Get started");
  await type("Profile name", "Home");
  await click("Continue");
  expect(profiles.renameProfile).toHaveBeenCalledExactlyOnceWith("default", "Home");
  // Declining encryption takes a second, deliberate step.
  await click("Continue without encryption");
  expect(button("Continue without encryption").disabled).toBe(true);
  await check("I understand that my archive will be readable without a password");
  vi.mocked(backup.archiveStatus).mockResolvedValue("ready");
  vi.mocked(profiles.archiveInfo).mockResolvedValue({ encrypted: false, folder: "/data/nolivo" });
  await click("Continue without encryption");
  expect(profiles.setupPlain).toHaveBeenCalledOnce();
  // No app lock step without encryption.
  expect(says(/^App lock$/)).toBe(false);
  await click("Continue");
  await click("Open Nolivo");
  expect(screen.getByRole("navigation", { name: /./ })).toBeTruthy();
  expect(localStorage.getItem("nolivo.onboarded")).toBe("yes");
});

test("an existing archive never sees onboarding", async () => {
  localStorage.removeItem("nolivo.onboarded");
  await start();
  expect(says(/Welcome to Nolivo/)).toBe(false);
  expect(localStorage.getItem("nolivo.onboarded")).toBe("yes");
});

test("appearance applies at once, persists and resets", async () => {
  await start();
  await settings("Appearance");
  await act(async () => void fireEvent.click(within(screen.getByRole("main")).getByLabelText("Dark")));
  await check("Teal");
  expect(document.documentElement.dataset.theme).toBe("dark");
  expect(document.documentElement.dataset.accent).toBe("teal");
  expect(localStorage.getItem("nolivo.accent")).toBe("teal");
  await check("Custom");
  expect(document.documentElement.style.getPropertyValue("--pick-action")).toMatch(/^#/);
  await click("Reset to default");
  expect(document.documentElement.dataset.accent).toBe("lavender");
  expect(document.documentElement.style.getPropertyValue("--pick-action")).toBe("");
});

test("about credits the developer and opens links outside the app", async () => {
  await start();
  await settings("About Nolivo");
  expect(says(/^Yousef Adel$/)).toBe(true);
  expect(says(/MPL-2\.0/)).toBe(true);
  await act(async () => void fireEvent.click(screen.getByRole("link", { name: "github.com/Noahener/nolivo" })));
  expect(profiles.openLink).toHaveBeenCalledExactlyOnceWith("repository");
});

test("a bug can be reported from About as a GitHub issue", async () => {
  await start();
  await settings("About Nolivo");
  await click("Report a bug");
  expect(screen.queryByRole("button", { name: /report by email/i })).toBeNull();
  expect(vi.mocked(profiles.openLink).mock.calls).toEqual([["bug"]]);
});

test("F11 toggles full screen and the title bar follows the theme", async () => {
  await start();
  await act(async () => void fireEvent.keyDown(window, { code: "F11", key: "F11" }));
  expect(frame.toggleFullscreen).toHaveBeenCalledOnce();
  await settings("Appearance");
  await act(async () => void fireEvent.click(within(screen.getByRole("main")).getByLabelText("Dark")));
  expect(frame.setWindowTheme).toHaveBeenLastCalledWith("dark");
});

test("the third-party licences can be read inside the app", async () => {
  await start();
  await settings("About Nolivo");
  await click("Third-party licenses");
  expect(await screen.findByText(/SIL OPEN FONT LICENSE/)).toBeTruthy();
  await click("Close");
  expect(screen.queryByText(/SIL OPEN FONT LICENSE/)).toBeNull();
});

test("every error the new commands report has words in both languages", async () => {
  const { strings } = await import("./i18n");
  for (const code of ["profile_name", "profile_name_taken", "too_many_profiles", "not_allowed_now",
    "confirmation_mismatch", "backup_is_encrypted", "migration_failed"]) {
    for (const lang of ["en", "ar"] as const) {
      expect((strings[lang].errors as Record<string, string>)[code], `${lang} ${code}`).toBeTruthy();
    }
  }
});
