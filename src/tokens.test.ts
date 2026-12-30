// Guards the palette: the two dark blocks match, and text stays readable.
import { expect, test } from "vitest";
// @ts-expect-error type error without @types/node package
import { readFileSync } from "node:fs";
import { contrast, customShades } from "./lib/accent";

// Vitest hands back an empty string for imported CSS, so read the file itself.
const css: string = readFileSync("src/styles/tokens.css", "utf8");

const declarations = (block: string) =>
  Object.fromEntries([...block.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]));
const block = (start: string) => {
  const from = css.indexOf("{", css.indexOf(start));
  return declarations(css.slice(from + 1, css.indexOf("}", from)));
};

/** `var(--pick-x, default)` takes the preset's value, else the default. */
const resolve = (tokens: Record<string, string>, picks: Record<string, string>) =>
  Object.fromEntries(
    Object.entries(tokens).map(([name, value]) => {
      const found = value.match(/^var\((--[\w-]+),\s*(#[0-9a-f]+)\)$/i);
      return [name, found ? (picks[found[1]] ?? found[2]) : value];
    }),
  );
const shared = block("/* Primary action");
const light = { ...block("/* Light theme"), ...shared };
const dark = { ...block(':root[data-theme="dark"]'), ...shared };
const palettes = ["lavender", "blue", "teal", "green", "rose", "amber", "slate"].flatMap((accent) => {
  const picks = accent === "lavender" ? {} : block(`:root[data-accent="${accent}"]`);
  return [
    [`${accent} light`, resolve(light, picks)],
    [`${accent} dark`, resolve(dark, picks)],
  ] as [string, Record<string, string>][];
});

test("the system dark theme and the chosen dark theme are identical", () => {
  expect(Object.keys(block(':root[data-theme="dark"]')).length).toBeGreaterThan(15);
  expect(block(":root:not([data-theme=\"light\"])")).toEqual(block(':root[data-theme="dark"]'));
});

test.each(["#ffffff", "#000000", "#ffee00", "#00ff00", "#0000ff", "#888888", "#7658b5"])(
  "a custom accent %s stays readable",
  (color) => {
    const shades = customShades(color);
    const l = resolve(light, shades);
    const d = resolve(dark, shades);
    for (const c of [l, d]) {
      for (const bg of ["--bg", "--sidebar-bg", "--surface", "--elevated"]) {
        expect(contrast(c["--accent"], c[bg])).toBeGreaterThanOrEqual(4.5);
      }
      for (const bg of ["--action", "--action-hover", "--action-active"]) {
        expect(contrast(c["--on-action"], c[bg])).toBeGreaterThanOrEqual(4.5);
      }
    }
  },
);

test.each(palettes)("%s colors meet contrast minimums", (_, c) => {
  const failures: string[] = [];
  const need = (fg: string, bg: string, min: number) => {
    const ratio = contrast(c[fg], c[bg]);
    if (!(ratio >= min)) failures.push(`${fg} on ${bg}: ${ratio.toFixed(2)} < ${min}`);
  };
  for (const bg of ["--bg", "--sidebar-bg", "--surface", "--elevated"]) {
    for (const fg of ["--text", "--text-2", "--text-3", "--accent", "--success", "--warning", "--error", "--info"]) {
      need(fg, bg, 4.5);
    }
    need("--border-control", bg, 3);
  }
  need("--text", "--hover", 4.5);
  need("--text-2", "--hover", 4.5);
  need("--on-error", "--error", 4.5);
  for (const bg of ["--action", "--action-hover", "--action-active"]) need("--on-action", bg, 4.5);
  expect(failures).toEqual([]);
});
