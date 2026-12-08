> Source plan: [26-12-08-plan-windows-app](./26-12-08-plan-windows-app.md)
> Updated: 26-12-08 · 32/40 done

# Tasks: ClaudeUsageBar for Windows

Tags cite the plan section each task implements. Items marked `[owner]` need the owner; `[live]` touches a public/live service.
Decisions applied (plan §11): fork with credit and no donate link · own update feed + auto-updater on the fork · account risk accepted · installer ships unsigned.

- [x] **(§4)** Initialise a local git repo, commit the existing tree as a clearly labelled baseline commit, work on a job branch; add Windows build outputs (`target/`, `dist/`, `node_modules/`) to `.gitignore`.
- [x] **(§3, §7.1)** Scaffold a Tauri v2 + Svelte/TypeScript app in `windows/` (product name, app id, version 1.0.0); dev build launches.
- [x] **(§4)** Define the Rust ↔ UI contract: one `AppState`, a state-changed event, and commands (`refresh`, `save_cookie`, `clear_cookie`, `set_setting`, `test_notification`, `dismiss_banner`, `open_url`).
- [x] **(§7.1)** Tray icon with context menu (Open, Refresh, Settings, Quit); single instance, where a second launch opens the running app's flyout.
- [x] **(§6, §7.1)** Flyout window: borderless, ~360 px DPI-scaled, max ~600 px with scroll, anchored to the tray icon on any taskbar edge and monitor, never off-screen, closes on click-away and Esc.
- [x] **(§4)** Settings store: JSON in `%APPDATA%` with macOS defaults (usage alerts on, status alerts on, shortcut on, pace marker off, countdown style, System theme).
- [x] **(§2, §4)** Cookie storage in Windows Credential Manager (save, load, clear); the cookie never appears in logs, settings or UI beyond a short masked prefix.
- [x] **(§4)** Logging: rolling log file in `%LOCALAPPDATA%`; never log the cookie or full response bodies.
- [x] **(§5)** claude.ai client: org id from `lastActiveOrg` else `/api/bootstrap`; same headers as macOS; usage, resets, overage and credits GETs; 401/403 → "cookie expired"; network error → keep last data marked stale; at most one fetch in flight.
- [ ] **(§9 R1)** Confirm claude.ai accepts the app's requests with a real cookie (owner pastes it into the running app, not into chat); if blocked, add the hidden-WebView2 request fallback.
- [x] **(§5, §7.3)** Parsers for usage (`five_hour`, `seven_day`, `seven_day_sonnet`, Fable in `limits[]`, `iguana_necktie`), `cedar_ember` resets, overage and prepaid credits; missing fields hide rows instead of failing; scrubbed fixtures for Free, Pro, Max, no-5-hour and extra-usage shapes; unit tests.
- [x] **(§4)** Port formatting rules exactly: countdown, reset text in both styles plus the alternate on hover, resets-expiry text, money, relative time, colour bands, pace marker text and tolerance, component short names; unit tests.
- [x] **(§4)** Scheduler: fetch on launch, usage + status every 5 min, feed every 3 h, manual refresh, refresh on wake from sleep and on network reconnect, back-off after repeated failures.
- [x] **(§2, §7.2)** Tray icon rendering: percentage drawn into the icon, coloured by band, crisp at 16/20/24/32 px; follows weekly when there's no session; tooltip with session, weekly and reset times; distinct states for no cookie, expired and stale.
- [x] **(§2, §7.2)** Cookie panel: Windows-worded steps (F12 / Ctrl+Shift+I), tutorial link, paste box, Save & Fetch, Clear, result message; opens automatically on first run when no cookie is set.
- [x] **(§2, §7.3)** Usage panel: error line, welcome state, session/weekly/Sonnet/Fable bars with reset labels and macOS visibility rules, session credits, extra usage with "Manage →", free credits, limit-resets row or "No extra usage", last updated + Refresh.
- [x] **(§2, §7.3)** Pace marker on bars when enabled, with hover tooltip.
- [x] **(§2, §7.4)** Toast notifications: usage thresholds 25/50/75/90 with persisted last threshold and re-arm on drop (exact port), Test Notification, a single cookie-expired toast, clicking a toast opens the flyout; threshold logic unit-tested.
- [x] **(§2, §7.5)** Anthropic status: fetch and parse summary, tracked components (first real fetch tracks all but Government), effective indicator, compact row + details panel + "Open status page"; toast on effective-status change; tests on recorded summaries.
- [x] **(§2, §7.6)** Settings panel: Start with Windows, usage alerts, status alerts, Test Notification, reset-time style, shortcut toggle + rebind, tracked services, pace marker, appearance; opening Settings scrolls it into view.
- [x] **(§2, §7.6)** Start with Windows via per-user autostart, showing the real system state, not a stored flag.
- [x] **(§2, §7.6, R7)** Global hotkey, default `Ctrl+Alt+U`, rebindable, toggles the flyout, can be turned off, clear message when the combo is taken.
- [x] **(§6)** Theme and visuals: System follows Windows app mode live, forced Dark/Light honoured, high-contrast respected; Mica on Windows 11, solid on Windows 10; Segoe UI Variable and Fluent-style controls.
- [ ] **(§6, R6)** First-run tip on pinning the tray icon to the taskbar, plus a toast on the first successful fetch.
- [x] **(§11 D1)** Fork identity: no donate link; About line crediting the original ClaudeUsageBar project and its MIT licence; Windows install/build section in the README; LICENSE kept.
- [x] **(§11 D1, D3)** `[owner]` Create the GitHub fork and give its URL; it becomes the home of the update feed and releases.
- [x] **(§2, §11 D3)** Windows update feed: own `latest.json` in the fork, URL in config; port banner + message-card logic exactly (newest wins, dismiss, notify once per version/id, seed silently on first run, version compare, safe-URL allowlist pointed at the fork); tests.
- [x] **(§11 D3)** Auto-updater on the fork's GitHub Releases: generate the update-signing key, keep the private key outside the repo, "Install update" button in the banner.
- [ ] **(§11 D3)** `[owner]` Back up the update-signing private key and its password (e.g. password manager); losing it means existing installs can't auto-update.
- [x] **(§7.7)** App icon set (multi-size `.ico`) from the existing app icon PNG.
- [ ] **(§7.7, R5)** NSIS installer for x64 and ARM64 with Start-menu shortcut and app identity so toasts work; uninstall removes autostart; unsigned per plan §11.
- [x] **(§8)** UI component tests for what shows for each plan shape (visibility rules).
- [ ] **(§7.8)** Manual QA on the installed build: DPI 100–200%, multi-monitor, taskbar on each edge, light/dark/high-contrast, sleep/wake, offline, expired cookie, clean install → uninstall on a fresh user account; Windows 10 if a machine is available.
- [ ] **(§7.7)** `[owner]` `[live]` Publish the first release (installers + signed update manifest) to the fork's GitHub Releases.

## Suggested enhancements

- [ ] In-app sign-in that captures the cookie automatically (email-link login; Google sign-in likely blocked in embedded browsers; keep paste as fallback).
- [x] Usage history sparkline, stored locally.
- [x] Per-limit alerts (Sonnet, Fable, extra usage) and custom alert thresholds.
- [x] Toast click-through to the relevant section of the flyout.
- [ ] winget / Microsoft Store listing.
- [x] Multiple accounts.
