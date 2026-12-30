// Small per-device view preferences. Nothing from the archive is stored here.

export type Theme = "system" | "light" | "dark";

export function readPreference<T extends string>(name: string, allowed: readonly T[], fallback: T): T {
  try {
    const value = localStorage.getItem(`nolivo.${name}`) as T | null;
    return value && allowed.includes(value) ? value : fallback;
  } catch {
    return fallback;
  }
}

export function storePreference(name: string, value: string): void {
  try {
    localStorage.setItem(`nolivo.${name}`, value);
  } catch {
    // Unavailable storage only means the choice is not remembered.
  }
}

export function applyTheme(theme: Theme): void {
  if (theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
}
