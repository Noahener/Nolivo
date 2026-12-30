# F1: Nolivo Mobile, audit and implementation report

Updated 2026-12-30. Target: Nolivo Mobile 1.0 (Android & iOS, Tauri 2 + React + TypeScript + Rust).

## Architecture audit

| Component | Reuse strategy on mobile |
| --- | --- |
| `crates/nolivo-core/` (SQLCipher, Argon2id, XChaCha20-Poly1305, profiles, FTS5 search, memory, web capture, library, backup/restore, export/import) | Reused unchanged. Core has zero Tauri or UI dependency and accepts folders/streams from the shell |
| Database schema v5 & export format v4 | Unchanged — full Desktop 1.0 compatibility |
| `src-tauri` Tauri commands (items, search, memory, security, profiles, web) | Reused unchanged |
| React UI (`src/`) | Reused with phone-native navigation (`BottomNav` + `More` sheet + FAB), touch targets, safe areas, keyboard handling, and back-button routing |
| `keyring` crate | Disabled on Android (`keychain_none.rs`) because `keyring` has no Android store and falls back to an in-memory mock. iOS Keychain remains enabled via `apple-native`. Reference Android Keystore wrapper provided at `src-tauri/mobile/android/NolivoKeystore.kt` |
| File pickers & `content://` / security-scoped URLs | Handled in Rust via `src-tauri/src/mobile_files.rs` using `tauri-plugin-fs` (`FsExt::fs().open(...)`) and app-private `mobile-staging/`, cleaned up on drop, lock, profile switch, and startup. Zero filesystem permissions granted to the webview and no broad external storage permissions requested |
| Instance lock | Skipped only on `cfg!(mobile)` where the OS runs a single app instance and file locks vary across Android versions |
| Window chrome (`set_window_theme`, `toggle_fullscreen`) | `#[cfg(mobile)]` no-ops in `src-tauri/src/commands/window.rs` |
| External file opening (`open_externally`) | Refused cleanly on mobile (`not_on_mobile`) until an Android `FileProvider` / iOS QuickLook bridge is added; built-in PDF, EPUB, image, audio, video, and text viewers plus Save Copy remain available |
| Android cloud backup / device transfer | Disabled via `scripts/android-manifest.mjs` (`allowBackup="false"`, `fullBackupContent="false"`, `dataExtractionRules` excluding all domains) |
| Share Sheet intake | Rust queue `src-tauri/src/commands/share.rs` + `src/api/share.ts` + `src/components/ShareBanner.tsx` + Android `ACTION_SEND` (`text/plain`) intent filter |

## Platform limitations & verification status

- **Build host limitation:** this Windows workstation has no Visual Studio C++ Build Tools (`link.exe`), no JDK / Android SDK / NDK, and no macOS / Xcode.
- **Verified locally:**
  - `npm ci`: 194 packages installed, 0 vulnerabilities.
  - `npm test` (Vitest): **14/14 test files, 111/111 tests passed** (including all 22 color/contrast token checks, 8 mobile tests in `src/Phone.test.tsx`, and 12 profile/license/bug-report tests in `src/Profiles.test.tsx`).
  - `npm run build` (`tsc && vite build`): succeeded cleanly in `2.07s`.
  - `scripts/android-manifest.mjs` and `scripts/ios-info-plist.mjs`: syntax-checked and dry-run verified against sample `AndroidManifest.xml` and `Info.plist`.
- **Not verified locally (run via GitHub Actions):**
  - `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` (blocked by missing `link.exe`).
  - `.github/workflows/android.yml` (debug and release APK builds on `ubuntu-22.04`).
  - `.github/workflows/ios.yml` (simulator `.app` build on `macos-14`).
  - Real device / emulator / simulator testing on Android and iOS.
  - Native Kotlin plugin wiring for `NolivoKeystore.kt` and forwarding `ACTION_SEND` intents from `MainActivity.kt` into `commands::share::receive_shared`.
  - Code signing (Android keystore release signing; iOS Apple Developer certificate & provisioning profile) and store submissions.

## Release preparation checklist

1. Run `.github/workflows/build.yml` to verify Rust tests and clippy on Linux & Windows runners.
2. Run `.github/workflows/android.yml` (debug first, test on emulator/device, then release signed with your private keystore — never commit signing keys).
3. Run `.github/workflows/ios.yml` on macOS for simulator verification; configure Apple Developer signing for device/TestFlight builds.
4. Upload the tested APK as `Nolivo_1.0.2_android.apk` to the GitHub Release so the website download button resolves cleanly.
5. Keep all archive data strictly local; cross-device sync, cloud storage, and mandatory accounts remain out of scope for F1.
