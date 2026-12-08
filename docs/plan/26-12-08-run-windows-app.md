# Run manifest: windows-app

> Task list: [26-12-08-tasks-windows-app](./26-12-08-tasks-windows-app.md) · Branch `windows-app` · Main = Sonnet 5.5

IDs: T1…T34 = task-list checkboxes in order; E1…E6 = suggested enhancements in order; C = contracts.

Common acceptance (every Rust task): `cargo test -p cub-core` and `cargo check -p claudeusagebar` green; UI tasks: `pnpm check` and `pnpm test` green (all in `windows/`).

## Wave 0 — contracts (Main, serial) — done
| id | what | status |
|---|---|---|
| T1 | git repo, baseline commit, job branch, .gitignore | done |
| T2 | Tauri v2 + Svelte/TS scaffold in `windows/` | done (dev + release launch verified) |
| T3 / C1 | AppState, `state-changed`, commands, module stubs, component props | done |
| T30 | multi-size `.ico` + PNG set | done |
| C2 | engine.rs (integration), lib.rs wiring, app.css tokens, App.svelte shell | done |
| C3 | updater key pair generated outside repo; pubkey in config | done |

## Wave 1 — leaf modules (parallel, worktrees) — done, all merged
| id | tier | owns | status |
|---|---|---|---|
| T11 | S | `core/src/parse.rs`, `core/tests/parse_*.rs`, `core/tests/fixtures/usage_*`, `bootstrap_*`, `overage_*`, `prepaid_*`, `resets_*` | done |
| T19a, T18a | S | `core/src/status.rs`, `core/src/alerts.rs`, `core/tests/status_*.rs`, `core/tests/alerts_*.rs`, `core/tests/fixtures/status_*` | done |
| T27a, T14a, E2a | S | `core/src/feed.rs`, `core/src/fmt.rs`, `core/src/history.rs`, `core/tests/{feed,fmt,history}_*.rs`, `core/tests/fixtures/feed_*` | done |
| T12 | S | `src/lib/format.ts`, `src/lib/format.test.ts` | done |
| T6, T7, T8 | S | `src-tauri/src/{store,secrets,logging}.rs` | done |
| T9, T10a | O | `src-tauri/src/{api,webfetch}.rs` | done |
| T4a, T14b, T18b | S | `src-tauri/src/{tray,tray_icon,notify}.rs` | done |
| T5 | S | `src-tauri/src/flyout.rs` | done |
| T13, T28a | S | `src-tauri/src/{scheduler,updater}.rs` | done |
| T21, T22, T23a | S | `src-tauri/src/{system,hotkey,autostart}.rs` | done |

## Wave 2 — UI panels + sign-in (parallel, worktrees) — done, all merged
| id | tier | owns | status |
|---|---|---|---|
| T16, T17, T32, E2 | S | `src/components/{UsagePanel,UsageBar,UpdatedRow,Sparkline}.*`, `src/lib/visibility.*` | done |
| T19, T27b, T28b | S | `src/components/{StatusPanel,Banner}.*` | done |
| T15, T24a, T25, E6 | S | `src/components/{CookiePanel,PinTip,About,AccountMenu}.*` | done |
| T20, T22b, E3 | S | `src/components/SettingsPanel.*`, `src/lib/shortcut.*` | done |
| E1 | O | `src-tauri/src/signin.rs` | done (code); live capture needs owner sign-in |

## Integration (Main)
- Hotspots applied: shared test cleanup in `src/test-setup.ts`; `.gitignore` covers `windows/target-*/`.
- Fixes found in integration/QA: cookie panel repeated the header error; cookie saved mid-fetch was not fetched until the next tick (engine loop); update check hit the placeholder endpoint; delete-app-data uninstall left settings/history/cookies (NSIS hook); two clippy lints.
- Final verify (Main, `CARGO_TARGET_DIR=target-main`): clippy -D warnings clean, fmt clean, 171 Rust tests, `pnpm check` 0/0, 174 UI tests — all green.
- Live checks on the installed x64 build: install/upgrade/uninstall (both modes), toasts under own identity + click opens flyout, autostart on/off, hotkey rebind, single instance, theme light/dark, dummy cookie → "expired" via direct HTTP and via forced WebView2 fallback, cookie absent from logs/files, accounts add/rename/switch/remove, sign-in window loads claude.ai login.
- Escalations: none.

## Open
- T10 (+ T24 first-fetch toast): needs the owner's real cookie in the running app.
- T26 done: home repo `uvesarshad/winclaudeusage` (owner-created, not a fork); feed, updater and winget point at it; `windows-app` pushed to its `main` (owner-approved, 26-12-08).
- CI: first run refused for GitHub billing (private repo); owner made the repo public. Re-run then failed one new Rust 1.100 clippy lint (`chunks_exact_to_as_chunks`, tray_icon tests), fixed; `windows-ci` green on `fdf1c11`.
- T31: x64 installer verified; ARM64 builds only in CI (this PC lacks MSVC ARM64 tools), first run on the fork.
- T33: remaining physical QA (DPI, multi-monitor, taskbar edges, high contrast, sleep/wake, Windows 10, fresh account).
- E1: live cookie capture needs the owner to sign in once. E5: winget/Store submission (owner).

## Blocked on owner
- T26 `[owner]` create GitHub fork · T29 `[owner]` back up updater key · T34 `[owner][live]` publish release · T10 final confirmation needs the owner to paste a real cookie into the running app.
