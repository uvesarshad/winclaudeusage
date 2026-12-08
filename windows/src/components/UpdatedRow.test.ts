import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import type { AppState } from "../lib/types";

vi.mock("../lib/ipc", () => ({ refresh: vi.fn(() => Promise.resolve()), openUrl: vi.fn(() => Promise.resolve()) }));
vi.stubEnv("TZ", "UTC");

import * as ipc from "../lib/ipc";
import UpdatedRow from "./UpdatedRow.svelte";

const NOW = new Date("2026-01-31T07:00:00Z");
const n = (s: string | null) => (s ?? "").replace(/[  ]/g, " ");

function makeApp(fetch: Partial<AppState["fetch"]> = {}): AppState {
  return {
    appVersion: "1.0.0",
    cookie: { present: true, masked: null },
    auth: "ok",
    usage: null,
    fetch: {
      loading: false, error: null, info: null, lastSuccess: "2026-01-31T06:59:00Z", stale: false,
      consecutiveFailures: 0, ...fetch,
    },
    status: null,
    banner: null,
    updateInstall: { canInstall: false, installing: false, progress: null, error: null },
    settings: {
      usageAlerts: true, statusAlerts: true, shortcutEnabled: false, shortcut: "", paceMarker: true,
      resetTimeStyle: "countdown", appearance: "system", trackedComponentIds: null,
      alertThresholds: [], perLimitAlerts: false, feedUrl: "",
    },
    system: { autostart: false, hotkeyRegistered: false, hotkeyError: null, dark: false, highContrast: false, win11: true },
    ui: { showPinTip: false, openCookiePanel: false, focusSection: null, focusSeq: 0 },
    history: [],
    accounts: [],
  };
}

beforeEach(() => vi.mocked(ipc.refresh).mockClear());
afterEach(cleanup);

describe("UpdatedRow", () => {
  it("shows the last successful fetch time", () => {
    const { container } = render(UpdatedRow, { app: makeApp(), now: NOW });
    // Clock format follows the machine locale; the minute is stable in UTC.
    expect(n(container.textContent)).toMatch(/Last updated: .*6:59/);
  });

  it("Refresh calls ipc.refresh", async () => {
    render(UpdatedRow, { app: makeApp(), now: NOW });
    await fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
    expect(ipc.refresh).toHaveBeenCalledTimes(1);
  });

  it("shows Refreshing… while loading and ignores clicks", async () => {
    render(UpdatedRow, { app: makeApp({ loading: true }), now: NOW });
    const btn = screen.getByRole("button", { name: /Refreshing/ });
    expect(btn).toHaveAttribute("aria-busy", "true");
    await fireEvent.click(btn);
    expect(ipc.refresh).not.toHaveBeenCalled();
  });
});
