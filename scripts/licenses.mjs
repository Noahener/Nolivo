// Writes THIRD-PARTY-NOTICES.txt: the licences of everything shipped inside
// Nolivo. Run after changing dependencies: npm run licenses
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const TARGETS = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"];
const NAMES = /^(licen[cs]e|copying|copyright|notice|unlicense)/i;

/** Licence files of a package folder, including a licenses/ subfolder. */
function files(dir, depth = 1) {
  return readdirSync(dir).sort().flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return depth > 0 && NAMES.test(name) ? files(path, depth - 1) : [];
    return (depth === 0 || NAMES.test(name)) && !/\.(js|ts|rs|mjs)$/.test(name) ? [path] : [];
  });
}

const packages = new Map();
function add(name, version, license, authors, dir, extra = []) {
  const texts = [...files(dir), ...extra].map((f) => readFileSync(f, "utf8").replace(/\r/g, "").trim());
  packages.set(`${name} ${version}`, { license, authors, texts });
}

// Rust: what is linked into the application for the systems it is built for.
for (const target of TARGETS) {
  const meta = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", target], { maxBuffer: 1 << 28 }));
  const byId = new Map(meta.packages.map((p) => [p.id, p]));
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const own = new Set(meta.workspace_members);
  const seen = new Set();
  const queue = [...own];
  while (queue.length) {
    const id = queue.pop();
    if (seen.has(id)) continue;
    seen.add(id);
    for (const dep of nodes.get(id).deps) {
      if (dep.dep_kinds.some((k) => k.kind === null)) queue.push(dep.pkg);
    }
  }
  for (const id of seen) {
    if (own.has(id)) continue;
    const p = byId.get(id);
    const dir = dirname(p.manifest_path);
    // Two libraries carry C code with its own licence.
    const extra = [];
    if (p.name === "libsqlite3-sys") extra.push(join(dir, "sqlcipher", "LICENSE"));
    add(p.name, p.version, p.license ?? "see text", p.authors, dir, extra.filter(existsSync));
    if (p.name === "openssl-src") add("OpenSSL", p.version.split("+")[1] ?? p.version, "Apache-2.0", [], join(dir, "openssl"));
  }
}
// OpenSSL is compiled by a build dependency, which the walk above leaves out.
{
  const meta = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked"], { maxBuffer: 1 << 28 }));
  const src = meta.packages.find((p) => p.name === "openssl-src");
  if (src) {
    const dir = join(dirname(src.manifest_path), "openssl");
    add("OpenSSL", src.version.split("+")[1] ?? src.version, "Apache-2.0", [], dir);
  }
}

// Interface: production packages and what they need (fonts included).
const lock = JSON.parse(readFileSync("package-lock.json", "utf8"));
for (const [path, info] of Object.entries(lock.packages)) {
  if (!path || info.dev || info.devOptional || !existsSync(path)) continue;
  const p = JSON.parse(readFileSync(join(path, "package.json"), "utf8"));
  const author = typeof p.author === "string" ? p.author : p.author?.name;
  add(p.name, p.version, p.license ?? "see text", author ? [author] : [], path);
}

// Identical texts are printed once, with every package that uses them.
const texts = new Map();
const without = [];
for (const [id, p] of [...packages].sort()) {
  if (!p.texts.length) without.push(`${id}: ${p.license}${p.authors.length ? `; ${p.authors.join(", ")}` : ""}`);
  for (const text of p.texts) {
    if (!texts.has(text)) texts.set(text, []);
    texts.get(text).push(id);
  }
}
const rule = `\n\n${"=".repeat(72)}\n`;
let out = `Nolivo includes the following third-party software and fonts. Each keeps its
own licence; Nolivo's copyright notice does not apply to them. It also
includes the Rust standard library (MIT or Apache-2.0).

Source code of every package, including those under MPL-2.0, is available
unmodified from https://crates.io and https://www.npmjs.com under the name and
version listed here.

${[...packages.keys()].sort().map((id) => `- ${id} (${packages.get(id).license})`).join("\n")}
`;
if (without.length) {
  out += `${rule}These packages ship no licence file. Their declared licence and authors are\nlisted here; the texts of these licences appear below.\n\n${without.join("\n")}\n`;
}
for (const [text, ids] of texts) out += `${rule}Used by: ${ids.join(", ")}\n\n${text}\n`;
writeFileSync("THIRD-PARTY-NOTICES.txt", out);
console.log(`${packages.size} packages, ${texts.size} texts, ${without.length} without a licence file`);
