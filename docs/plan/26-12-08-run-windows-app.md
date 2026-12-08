# Run manifest: windows-app

> Task list: [26-12-08-tasks-windows-app](./26-12-08-tasks-windows-app.md) · Branch `windows-app` · Main = Sonnet 5.5

IDs: T1…T34 = task-list checkboxes in order; E1…E6 = suggested enhancements in order; C = contracts.

Common acceptance (every Rust task): `cargo test -p cub-core` and `cargo check -p claudeusagebar` green; UI tasks: `pnpm check` and `pnpm test` green (all in `windows/`).

## Wave 0 — contracts (Main, serial) — done
| id | what | status |
|---|---|---|
| T1 | git repo, baseline commit, job branch, .gitignore | done |
| T2 | Tauri v2 + Svelte/TS scaffold in `windows/` (launch check pending wave 1 bodies) | running |
| T3 / C1 | AppState, `state-changed`, commands, module stubs, component props | done |
| T30 | multi-size `.ico` + PNG set | done |
| C2 | engine.rs (integration), lib.rs wiring, app.css tokens, App.svelte shell | done |
| C3 | updater key pair generated outside repo; pubkey in config | done |

## Wave 1 — leaf modules (parallel, worktrees)
| id | tier | owns | status |
|---|---|---|---|
| T11 | S | `core/src/parse.rs`, `core/tests/parse_*.rs`, `core/tests/fixtures/usage_*`, `bootstrap_*`, `overage_*`, `prepaid_*`, `resets_*` | pending |
| T19a, T18a | S | `core/src/status.rs`, `core/src/alerts.rs`, `core/tests/status_*.rs`, `core/tests/alerts_*.rs`, `core/tests/fixtures/status_*` | pending |
| T27a, T14a, E2a | S | `core/src/feed.rs`, `core/src/fmt.rs`, `core/src/history.rs`, `core/tests/{feed,fmt,history}_*.rs`, `core/tests/fixtures/feed_*` | pending |
| T12 | S | `src/lib/format.ts`, `src/lib/format.test.ts` | pending |
| T6, T7, T8 | S | `src-tauri/src/{store,secrets,logging}.rs` | pending |
| T9, T10a | O | `src-tauri/src/{api,webfetch}.rs` | pending |
| T4a, T14b, T18b | S | `src-tauri/src/{tray,tray_icon,notify}.rs` | pending |
| T5 | S | `src-tauri/src/flyout.rs` | pending |
| T13, T28a | S | `src-tauri/src/{scheduler,updater}.rs` | pending |
| T21, T22, T23a | S | `src-tauri/src/{system,hotkey,autostart}.rs` | pending |

## Blocked on owner
- T26 `[owner]` create GitHub fork · T29 `[owner]` back up updater key · T34 `[owner][live]` publish release · T10 final confirmation needs the owner to paste a real cookie into the running app.
