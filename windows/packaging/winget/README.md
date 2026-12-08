# winget manifest (template)

Fill these in after a release is published, then submit with
[`wingetcreate`](https://github.com/microsoft/winget-create) or a PR to `microsoft/winget-pkgs`:

- `OWNER` → your GitHub user (the fork owner), also in `PackageIdentifier` (e.g. `YourName.ClaudeUsageBar`)
- `VERSION` → the release version (e.g. `1.0.0`)
- `SHA256_X64` / `SHA256_ARM64` → `Get-FileHash <installer>.exe -Algorithm SHA256`

Quickest path once a release exists:

```powershell
wingetcreate new https://github.com/OWNER/ClaudeUsageBar/releases/download/windows-vVERSION/ClaudeUsageBar_VERSION_x64-setup.exe
```

Microsoft Store: needs a Partner Center account (one-time fee) and an MSIX or a signed installer; not set up.
