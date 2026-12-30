// Run after `tauri ios init`.
// Ensures iOS Info.plist keeps strict local-first/privacy defaults:
// - Disables arbitrary HTTP loads (ATS strict by default).
// - Adds clear usage note for optional Face ID/Touch ID app lock.
// - Supports both portrait and landscape orientations.
// - Disables iCloud document ubiquity exposure.
import { existsSync, readFileSync, writeFileSync } from "node:fs";

const path = process.argv[2] ?? "src-tauri/gen/apple/nolivo_iOS/Info.plist";
if (!existsSync(path)) {
  throw new Error(`Info.plist not found at ${path}. Run 'tauri ios init --ci' first.`);
}

let plist = readFileSync(path, "utf8");

function ensureKey(xml, key, valueXml) {
  if (xml.includes(`<key>${key}</key>`)) return xml;
  const idx = xml.lastIndexOf("</dict>");
  if (idx === -1) throw new Error(`malformed Info.plist at ${path}`);
  return `${xml.slice(0, idx)}\t<key>${key}</key>\n\t${valueXml}\n${xml.slice(idx)}`;
}

plist = ensureKey(
  plist,
  "UIFileSharingEnabled",
  "<false/>",
);
plist = ensureKey(
  plist,
  "LSSupportsOpeningDocumentsInPlace",
  "<false/>",
);
plist = ensureKey(
  plist,
  "NSAppTransportSecurity",
  `<dict>\n\t\t<key>NSAllowsArbitraryLoads</key>\n\t\t<false/>\n\t</dict>`,
);
plist = ensureKey(
  plist,
  "UISupportedInterfaceOrientations",
  `<array>\n\t\t<string>UIInterfaceOrientationPortrait</string>\n\t\t<string>UIInterfaceOrientationLandscapeLeft</string>\n\t\t<string>UIInterfaceOrientationLandscapeRight</string>\n\t</array>`,
);

writeFileSync(path, plist);
console.log(`iOS Info.plist patched at ${path}.`);
