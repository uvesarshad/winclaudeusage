# ClaudeUsageBar for Windows — architecture

Source plan: [26-12-08-plan-windows-app](../plan/26-12-08-plan-windows-app.md). Behaviour source of truth: `app/ClaudeUsageBar.swift` (macOS v1.3.6).

## Layout (`windows/`)

| Path | What |
|---|---|
| `core/` (`cub-core`) | Pure Rust, no Tauri: data model, claude.ai/status/feed parsers, alert rules, tooltip text, history rules. Unit tests + JSON fixtures in `core/tests/`. Builds in seconds. |
| `src-tauri/` | Tauri v2 app: engine (single `AppState`), network, Credential Manager, settings files, tray, flyout window, toasts, hotkey, autostart, theme, updater, scheduler. |
| `src/` | Svelte 5 flyout UI. Renders `AppState`, sends commands. `lib/format.ts` holds the display formatting (locale dates via `Intl`), `lib/ipc.ts` the command wrappers. |

## Data flow

1. Rust `Engine` (`src-tauri/src/engine.rs`) owns all state. Fetches run there; parsing/rules come from `cub-core`.
2. After every change the engine emits `state-changed` with the full `AppState` to the flyout and redraws the tray icon/tooltip.
3. The UI calls commands (`refresh`, `save_cookie`, `clear_cookie`, `set_setting`, `toggle_component`, `test_notification`, `dismiss_banner`, `open_url`, …) listed in `src-tauri/src/commands.rs` and mirrored in `src/lib/ipc.ts`.

## Contracts (frozen during the port)

- `core/src/{model,settings,state,status,feed,alerts,parse,fmt,history}.rs` types and signatures ↔ `src/lib/types.ts`.
- Command names/args: `commands.rs` ↔ `ipc.ts`. Event: `state-changed`.
- Component props: the `Props` interface at the top of each `src/components/*.svelte`.

## Decisions

- **Formatting lives in TypeScript** (`format.ts`) because the flyout needs Windows-locale dates (`Intl`). The only Rust-side text is the tray tooltip (`core/src/fmt.rs`), whose `countdown` must match the TS one.
- **Pure logic in a separate crate** so it's tested without building Tauri.
- **Storage:** settings `%APPDATA%\ClaudeUsageBar\settings.json`; internal state `state.json` beside it; usage history `%LOCALAPPDATA%\ClaudeUsageBar\history.json`; cookie in Windows Credential Manager (`ClaudeUsageBar/<account-id>`); logs `%LOCALAPPDATA%\io.github.claudeusagebar.windows\logs`.
- **R1 (Cloudflare):** probing on 26-12-08 showed claude.ai answers a plain client with full browser-like headers with normal API JSON, but serves a managed challenge to thin header sets. The client sends the macOS header set; on a challenge it retries once through a hidden WebView2 (`webfetch.rs`).
- **Feed:** Windows-only `latest.json` (settings `feedUrl`); served from `uvesarshad/winclaudeusage` (raw `main/windows/feed/latest.json`); a URL still holding the old `OWNER` placeholder is skipped, and a stored one is replaced by the default on load.
- **Updater key:** private key at `%USERPROFILE%\.tauri\claudeusagebar-windows-updater.key` (+ `.password`), never in the repo; public key in `tauri.conf.json`.
