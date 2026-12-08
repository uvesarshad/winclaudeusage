# Plan: ClaudeUsageBar for Windows

> Created: 26-12-08 · Status: decisions recorded (§11) · Task list: [26-12-08-tasks-windows-app](./26-12-08-tasks-windows-app.md)
> Source of truth for behaviour: `app/ClaudeUsageBar.swift` (macOS v1.3.6). The website is out of scope.

## 1. Goal

A Windows 10/11 tray app that does what the macOS menu-bar app does: shows Claude.ai session and weekly usage at a glance, alerts at thresholds, and reports Anthropic service status. It should feel native to Windows, not like a ported Mac app.

**Done means:** a signed-or-unsigned installer that a Windows user can run, paste their cookie once, and from then on see live usage in the tray with alerts, surviving reboots and cookie expiry gracefully.

## 2. Feature parity map (macOS → Windows)

| macOS v1.3.6 | Windows equivalent | Notes |
|---|---|---|
| Menu-bar item: coloured spark icon + `45%` text | Tray icon with the percentage **drawn into the icon** (coloured by level), tooltip with session/weekly/reset details | Windows tray can't show text beside an icon. Icon rendered at 16/20/24/32 px for DPI scaling. |
| Popover on click (360pt, transient) | Borderless flyout anchored to the tray icon, closes on focus loss / Esc | Must handle taskbar on any edge, multi-monitor, per-monitor DPI. Mica/acrylic backdrop on Win11, solid on Win10. |
| Right-click menu: Toggle, Quit | Tray context menu: Open, Refresh, Settings, Quit | |
| ⌘U global hotkey (needs Accessibility permission) | Global hotkey, **rebindable**, default `Ctrl+Alt+U` | No permission needed on Windows. Show a clear message if the combo is already taken. The whole Accessibility-permission flow is dropped. |
| Session (5h), Weekly (7d), Weekly Sonnet, Weekly Fable bars with reset times | Same, same visibility rules | Session hidden at 0% or when plan has no 5-hour limit; Fable hidden below 1%; tray follows weekly when there's no session. |
| Claude session credits (`iguana_necktie`) row | Same | |
| Extra usage (spend vs monthly limit, free credits, "Manage →") | Same | |
| Banked limit resets row (`cedar_ember`) | Same | Read-only. Never POST. |
| Pace marker (optional) with hover tooltip | Same | |
| Reset time style: countdown vs date | Same, using Windows locale date/time formats | |
| Anthropic status: tracked components, incidents, details panel | Same | |
| Notifications: usage 25/50/75/90%, status changes, test button | Windows toast notifications | Toasts need an app identity (Start-menu shortcut with AppUserModelID); the installer provides it. Clicking a toast opens the flyout. |
| Open at Login (SMAppService) | Start with Windows (per-user Run key via autostart) | Reflect real state, not a stored bool. |
| Appearance: System / Dark / Light | Same; System follows Windows app theme and updates live | |
| Cookie paste box + 6-step instructions + tutorial link | Same, with Windows wording (F12 / Ctrl+Shift+I) | Plus a "Test cookie" result line. |
| Cookie stored in UserDefaults (plaintext) | **Windows Credential Manager** (encrypted per user) | Improvement. Settings go to a JSON file in `%APPDATA%`. |
| Update banner + free-form message card from `latest.json` | Own Windows feed (see §11, D3) | Must **not** read the Mac feed, or Windows users get told about Mac releases. |
| "Buy Dev a Coffee" link | Owner decision (§11, D1) | |
| Universal binary, DMG, Developer ID signing | x64 + ARM64 builds, installer (NSIS `.exe`, optional MSI), optional code signing | |

## 3. Stack decision

**Tauri v2**: Rust back end, small web front end (Svelte + Vite, TypeScript) rendered by the system WebView2.

Why:
- Tray, toasts, autostart, global shortcut, single-instance, window positioning, updater and installer bundling all exist as maintained plugins. Least custom Win32 code.
- Small footprint (~10 MB installer, low idle memory), matters for an always-running tray app.
- Toolchain already on this PC: Rust (MSVC), Node + pnpm, VS Build Tools, WebView2 runtime. .NET is not installed, which rules out the WPF/WinUI path without extra installs.
- The same WebView2 gives a fallback if claude.ai starts blocking plain HTTP clients (§9, R1), and enables in-app sign-in later (§10).

Rejected: WPF/WinUI 3 (needs .NET, tray flyouts are fiddly in WinUI 3); Electron (≈100 MB+ for a tray widget).

## 4. Architecture

```
windows/
  src-tauri/            Rust: everything that talks to the network, OS, or disk
    src/
      api/              claude.ai client: org id, usage, overage, credits, resets
      parse/            pure JSON → model functions (unit-tested against fixtures)
      status/           status.claude.com summary + tracked-component logic
      feed/             update/announcement feed (Windows-only URL)
      alerts/           threshold + status-transition logic (pure, tested)
      tray/             icon rendering (number + colour), tooltip, menu
      flyout/           window show/hide/anchor, focus-loss close
      settings/         JSON settings + Credential Manager for the cookie
      scheduler.rs      5-min usage/status poll, 3-h feed poll, refresh-on-demand, wake-from-sleep refresh
    tests/fixtures/     sample API responses (scrubbed)
  src/                  Svelte flyout UI (renders state, sends commands)
```

- **One state object** in Rust (`AppState`) is the source of truth. The UI receives it via an event on every change and sends commands (`refresh`, `save_cookie`, `set_setting`, …). The UI holds no business logic beyond formatting.
- **Formatting rules ported exactly**: countdown ("5d 23h", "3h 12m", "12m", minutes round up), pace ("On/Over/Under pace", ±2 pt tolerance, fixed 5h/7d windows), colour bands (<70 green, <90 orange, else red), relative time, component short names.
- **Polling**: same cadence as macOS (usage + status every 5 min, feed every 3 h). Add: refresh on resume from sleep and on network reconnect; back off on repeated failures; at most one in-flight fetch.
- **Requests** send the full pasted cookie string and the same headers the Mac app sends. Org id comes from `lastActiveOrg` in the cookie, else `/api/bootstrap`.
- **Logging**: rolling log file in `%LOCALAPPDATA%`. Never log the cookie or full response bodies (the Mac app logs full bodies; don't copy that).
- **Single instance**: launching again opens the flyout of the running copy.

## 5. Data sources (unchanged from macOS)

| Purpose | Endpoint |
|---|---|
| Org id fallback | `GET https://claude.ai/api/bootstrap` → `account.lastActiveOrgId` |
| Usage | `GET https://claude.ai/api/organizations/{org}/usage` → `five_hour`, `seven_day`, `seven_day_sonnet`, `limits[]` (Fable), `iguana_necktie` |
| Limit resets | `GET …/usage?cedar_ember=1&skip_spend=1` → `cedar_ember` |
| Extra usage | `GET …/overage_spend_limit` → `used_credits`, `monthly_credit_limit`, `currency`, `disabled_until` |
| Free credits | `GET …/prepaid/credits` → `amount` or summed tranches |
| Service status | `GET https://status.claude.com/api/v2/summary.json` |
| App feed | Windows-specific URL (§11, D3) |

Error handling: 401/403 → "Cookie expired" state with a one-click path to re-paste, plus one toast (not one per poll). Network error → keep last data, mark it stale with its age.

## 6. Windows UX specifics

- **Tray icon visibility:** Windows hides new tray icons in the overflow by default. First run shows a one-time tip (with a small image) on pinning it to the taskbar.
- **Flyout**: ~360 px wide (DPI-scaled), max height ~600 px with scroll, opens next to the icon on whichever taskbar edge, never off-screen. Settings expand inline as on macOS.
- **Keyboard**: flyout is keyboard navigable; Esc closes; hotkey toggles.
- **Theme**: follows Windows "app mode" live; forced Dark/Light honoured; high-contrast mode respected.
- **Fonts/visuals**: Segoe UI Variable, Fluent-style controls, rounded corners on Win11.

## 7. Build order (thin vertical slices; each ends runnable)

1. **Skeleton**: Tauri app in `windows/`, tray icon, empty flyout opening/closing correctly, single instance, quit. *Accept:* icon appears, flyout anchors correctly with the taskbar on bottom and on the left, closes on click-away.
2. **Cookie + first fetch**: paste cookie, store in Credential Manager, fetch usage, show session/weekly bars and the % in the tray icon. *Accept:* real numbers match claude.ai/settings/usage; restart keeps the cookie. **This slice also settles risk R1** (does claude.ai accept requests from the app?).
3. **Full usage panel**: Sonnet, Fable, session credits, extra usage, free credits, limit resets, reset-time style, pace marker, visibility rules. *Accept:* parser unit tests pass on fixtures for each plan shape (Free, Pro, Max, no-5h plan, with/without extra usage).
4. **Notifications**: threshold toasts (with persistence of last threshold and re-arm when usage drops), test button, cookie-expired toast, toast click opens flyout. *Accept:* threshold logic tests pass; toasts show from the installed build.
5. **Status**: status fetch, tracked components, details panel, status-change toasts. *Accept:* matches status.claude.com; tests on recorded summaries.
6. **Settings & system integration**: start with Windows, hotkey (rebindable), appearance, all toggles persisted. *Accept:* reboot test; hotkey conflict message.
7. **Feed + packaging**: Windows feed (banner + message card logic incl. "newest wins" and dismiss), NSIS installer for x64 and ARM64, app icon, uninstall cleans up autostart. *Accept:* clean install → use → uninstall on a fresh Windows 11 user account.
8. **Polish & QA**: DPI 100–200%, multi-monitor, light/dark/high-contrast, sleep/wake, offline, expired cookie, Win10 check.

## 8. Testing

- **Automated (Rust):** parsers against fixture JSON for every response shape; formatting (countdown, pace, money, relative time); threshold and status-transition logic; feed banner selection and version comparison.
- **Automated (UI):** component tests for visibility rules (what shows for each plan shape).
- **Manual QA checklist** for §7.8, run on the installed build, not the dev build (toasts and autostart behave differently in dev).

## 9. Risks

| # | Risk | Impact | Mitigation |
|---|---|---|---|
| R1 | claude.ai (Cloudflare) rejects requests from a non-browser HTTP client even with a valid cookie | App can't fetch at all | Test in slice 2. Fallback: issue the same GETs from a hidden WebView2, which looks like Edge to the server. |
| R2 | Internal endpoints/fields change without notice | Rows disappear or show wrong numbers | Tolerant parsing (missing field = hide row, never crash); fixtures make fixes fast; feed can announce breakage. |
| R3 | Cookie expires periodically | Silent stale data | Explicit expired state + single toast + quick re-paste. |
| R4 | Unsigned installer triggers SmartScreen "unknown publisher" | Friction or distrust for public users | Owner decision D2. Fine for personal use. |
| R5 | Toasts don't show for an app without a Start-menu identity | Alerts silently missing | Installer registers identity; QA on installed build only. |
| R6 | Tray icon hidden in overflow | Users think the app isn't running | First-run pin tip; toast on first successful fetch. |
| R7 | Global hotkey collides with other apps | Annoyance | Rebindable; can be turned off. |

## 10. Later (not in v1)

- **In-app sign-in**: log in to claude.ai inside the app and capture the cookie automatically, removing the DevTools step. Caveat: Google sign-in refuses embedded browsers, so email-link login works but "Continue with Google" likely won't; keep paste as the fallback.
- Usage history sparkline (local only).
- Per-limit alerts (today alerts follow only the headline limit) and custom thresholds.
- Click-through from a toast to the relevant section.
- winget / Microsoft Store listing.
- Multiple accounts.

## 11. Owner decisions

**Decided 26-12-08:** D1 = fork (personal fork, own repo, credit the original, no donate link). D3 = include updates (own feed + auto-updater on the fork's GitHub Releases). D4 = accepted. D2 not answered → default applies: ship unsigned.

- **D1 — Personal port or public release, and whose name on it?** The Mac app is MIT-licensed and appears to be someone else's project (author, donation link, release feed). MIT allows a port, but shipping it publicly under the same name with their donate link and feed is their brand.
  *Recommendation:* build it as a personal/fork port first; drop the donate link; if it turns out well, offer it upstream to the original author as a PR, or publish under your own name with credit.
- **D2 — Code signing for a public release.** Unsigned = SmartScreen warning on install. Signing costs roughly $10/month (Azure Trusted Signing) or a yearly certificate.
  *Recommendation:* unsigned for now; decide only if you publish.
- **D3 — Update/announcement feed.** The Windows app needs its own feed (and GitHub releases if using auto-update). That needs a repo you control.
  *Recommendation:* ship v1 with the feed URL configurable and off until a repo exists; add the auto-updater when you publish.
- **D4 — Account risk.** Like the Mac app, this reads claude.ai's internal (unofficial) endpoints with your session cookie, every 5 minutes, read-only. The risk is low but not zero, and it's your account.
  *Recommendation:* accept, keep the 5-minute cadence, never add write actions.
