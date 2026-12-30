// Run after `tauri android init`.
// 1. Disables Android cloud backup and device transfer so an encrypted archive
//    never leaves the phone except by explicit user export/backup.
// 2. Configures `windowSoftInputMode="adjustResize"` so editors stay above the
//    soft keyboard.
// 3. Registers an `ACTION_SEND` intent filter for `text/plain` so other apps
//    can share links/notes into Nolivo's Share Sheet intake.
// Fails loudly if the generated manifest is not as expected.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";

const main = process.argv[2] ?? "src-tauri/gen/android/app/src/main";
const path = `${main}/AndroidManifest.xml`;
const manifest = readFileSync(path, "utf8");

const excluded = ["root", "file", "database", "sharedpref", "external"]
  .map((domain) => `    <exclude domain="${domain}" path="." />`)
  .join("\n");
const rules = `<?xml version="1.0" encoding="utf-8"?>
<data-extraction-rules>
  <cloud-backup>
${excluded}
  </cloud-backup>
  <device-transfer>
${excluded}
  </device-transfer>
</data-extraction-rules>
`;

let updated = manifest.replace(
  /\s+android:(allowBackup|fullBackupContent|dataExtractionRules)="[^"]*"/g,
  "",
);
const withBackupOff = updated.replace(
  /<application\b/,
  '<application\n        android:allowBackup="false"\n        android:fullBackupContent="false"\n        android:dataExtractionRules="@xml/data_extraction_rules"',
);
if (withBackupOff === updated) {
  throw new Error(`no <application> element in ${path}`);
}
updated = withBackupOff;

// Ensure soft keyboard resizes the WebView cleanly.
if (!/android:windowSoftInputMode=/.test(updated)) {
  const withResize = updated.replace(
    /<activity\b/,
    '<activity\n            android:windowSoftInputMode="adjustResize"',
  );
  if (withResize === updated) {
    throw new Error(`no <activity> element in ${path}`);
  }
  updated = withResize;
}

// Add ACTION_SEND intent filter for plain text / URLs if not already present.
const sendFilter = `            <intent-filter>
                <action android:name="android.intent.action.SEND" />
                <category android:name="android.intent.category.DEFAULT" />
                <data android:mimeType="text/plain" />
            </intent-filter>`;
if (!updated.includes("android.intent.action.SEND")) {
  const withShare = updated.replace(/<\/activity>/, `${sendFilter}\n        </activity>`);
  if (withShare === updated) {
    throw new Error(`no closing </activity> element in ${path}`);
  }
  updated = withShare;
}

mkdirSync(`${main}/res/xml`, { recursive: true });
writeFileSync(`${main}/res/xml/data_extraction_rules.xml`, rules);
writeFileSync(path, updated);
console.log("Android manifest patched: backup off, adjustResize on, Share Sheet filter added.");
