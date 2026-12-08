# Releasing ClaudeUsageBar for Windows

## One-time setup (owner)

1. **Home repo:** `https://github.com/uvesarshad/winclaudeusage`. Push this repo's `windows-app` work to its `main` branch (the feed is read from `main/windows/feed/latest.json`).
   **The repo must be public:** the app fetches the feed and update manifest without signing in, so a private repo means installed copies silently find no updates or messages.
2. **App already points at it:** updater endpoint in `windows/src-tauri/tauri.conf.json`, `DEFAULT_FEED_URL` in `windows/core/src/settings.rs`, and the button URLs in `windows/feed/latest.json`.
   (Older builds that stored the `OWNER` placeholder pick up the real default on next launch.)
3. **Back up the update-signing key.** It was generated at
   `%USERPROFILE%\.tauri\claudeusagebar-windows-updater.key` with its password in `…key.password`.
   Store both in a password manager. Losing them means installed copies can never auto-update again
   (you'd have to ship a new public key and ask everyone to reinstall).
4. **Add repo secrets** (Settings → Secrets and variables → Actions):
   - `TAURI_SIGNING_PRIVATE_KEY` = contents of the `.key` file
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` = contents of the `.password` file

## Each release

1. Bump the version in `windows/src-tauri/tauri.conf.json`, `windows/Cargo.toml` (`workspace.package.version`) and `windows/package.json`.
2. Update `windows/feed/latest.json` (`version`, `title`, `description`, buttons). Apps show the banner once the new version is newer than theirs; each version notifies once.
   For a one-off message without a release, add a `message` object with a new `id` (see the macOS feed docs in `website/README.md`).
3. Commit, then tag and push: `git tag windows-v1.0.1 && git push origin windows-v1.0.1`.
4. The `windows-release` workflow builds x64 and ARM64 installers, signs the update bundles and creates a **draft** release with `latest.json`. Check it, then publish. Installed apps pick it up within 3 hours (or on Refresh) and show **Install update**.

## Local build

```powershell
cd windows
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content "$env:USERPROFILE\.tauri\claudeusagebar-windows-updater.key" -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Get-Content "$env:USERPROFILE\.tauri\claudeusagebar-windows-updater.key.password" -Raw
pnpm tauri build            # x64 installer → windows/target/release/bundle/nsis/
```

ARM64 builds need the Visual Studio "MSVC ARM64 build tools" component plus `rustup target add aarch64-pc-windows-msvc`, then `pnpm tauri build --target aarch64-pc-windows-msvc`. CI does this for you.

## Code signing

Installers are unsigned (owner decision D2), so SmartScreen warns on first run. Signing (e.g. Azure Trusted Signing, ~$10/month) can be added later via `bundle.windows.signCommand`.

## Troubleshooting local builds

- **`failed to bundle project: timeout: global`** — the Tauri CLI downloads NSIS
  (`nsis-3.13.zip`) and `nsis_tauri_utils.zip` from GitHub with a short global
  timeout; slow links fail. Download both files yourself, serve them locally
  in the GitHub path layout (`<owner>/<repo>/releases/download/<version>/<asset>`,
  e.g. `python -m http.server 8765`), and build with
  `TAURI_BUNDLER_TOOLS_GITHUB_MIRROR_TEMPLATE=http://127.0.0.1:8765/<owner>/<repo>/releases/download/<version>/<asset>`.
  Once extracted to `%LOCALAPPDATA%\tauri\NSIS` the files are reused.
- The signing password lives in `%USERPROFILE%\.tauri\claudeusagebar-windows-updater.key.password`.

## Uninstall behaviour

- Always: removes the app, its Start-menu shortcut and the Start-with-Windows entry.
- With "Delete the application data" ticked (or `uninstall.exe /S /DELETEAPPDATA`):
  also removes `%APPDATA%\ClaudeUsageBar`, `%LOCALAPPDATA%\ClaudeUsageBar` and every
  `ClaudeUsageBar/…` credential (saved cookies). See `windows/src-tauri/nsis/hooks.nsh`.
