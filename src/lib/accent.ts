// The accent color. Presets live in tokens.css; a custom color is adjusted
// until text stays readable, so no choice can make the app illegible.
import { readPreference, storePreference } from "./preferences";

export const ACCENTS = ["lavender", "blue", "teal", "green", "rose", "amber", "slate"] as const;
export type Accent = (typeof ACCENTS)[number] | "custom";

export interface Appearance {
  accent: Accent;
  custom: string;
}

export const DEFAULT_APPEARANCE: Appearance = { accent: "lavender", custom: "#7658b5" };

const HEX = /^#[0-9a-f]{6}$/i;

export function readAppearance(): Appearance {
  const accent = readPreference<Accent>("accent", [...ACCENTS, "custom"], "lavender");
  let custom = DEFAULT_APPEARANCE.custom;
  try {
    const stored = localStorage.getItem("nolivo.accent-custom");
    if (stored && HEX.test(stored)) custom = stored;
  } catch {
    // Unavailable storage only means the choice is not remembered.
  }
  return { accent, custom };
}

type Rgb = [number, number, number];
const rgb = (hex: string): Rgb => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;
const hex = (c: Rgb) => `#${c.map((v) => Math.round(v).toString(16).padStart(2, "0")).join("")}`;
const mix = (a: Rgb, b: Rgb, t: number): Rgb => [0, 1, 2].map((i) => a[i] + (b[i] - a[i]) * t) as Rgb;

export function contrast(a: string, b: string): number {
  const luminance = (color: string) => {
    const [r, g, bl] = rgb(color).map((v) => {
      const c = v / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * bl;
  };
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

const WHITE: Rgb = [255, 255, 255];
const BLACK: Rgb = [0, 0, 0];
/** The hardest backgrounds accent text sits on, in each theme. */
const LIGHT_GROUND = "#efedf2";
const DARK_GROUND = "#242230";

/** Moves `color` toward `toward` until it reads at 4.5:1 against `ground`. */
function readable(color: Rgb, ground: string, toward: Rgb): Rgb {
  for (let step = 0; step <= 20; step++) {
    const next = mix(color, toward, step / 20);
    // Checked as written out, after rounding.
    if (contrast(hex(next), ground) >= 4.5) return next;
  }
  return toward;
}

export function customShades(color: string) {
  const base = rgb(HEX.test(color) ? color : DEFAULT_APPEARANCE.custom);
  const light = readable(base, LIGHT_GROUND, BLACK);
  const dark = readable(base, DARK_GROUND, WHITE);
  // Buttons carry white text.
  const action = readable(base, "#ffffff", BLACK);
  return {
    "--pick-light": hex(light),
    "--pick-light-hover": hex(mix(light, BLACK, 0.18)),
    "--pick-dark": hex(dark),
    "--pick-dark-hover": hex(mix(dark, WHITE, 0.3)),
    "--pick-action": hex(action),
    "--pick-action-hover": hex(mix(action, BLACK, 0.12)),
    "--pick-action-active": hex(mix(action, BLACK, 0.22)),
  };
}

export function applyAppearance({ accent, custom }: Appearance): void {
  const root = document.documentElement;
  root.dataset.accent = accent;
  for (const [name, value] of Object.entries(customShades(custom))) {
    if (accent === "custom") root.style.setProperty(name, value);
    else root.style.removeProperty(name);
  }
}

export function storeAppearance({ accent, custom }: Appearance): void {
  storePreference("accent", accent);
  storePreference("accent-custom", custom);
}
