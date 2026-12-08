import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import type { AppState, HistoryPoint, UsageData, UsageSnapshot } from "../lib/types";

vi.mock("../lib/ipc", () => ({ refresh: vi.fn(() => Promise.resolve()), openUrl: vi.fn(() => Promise.resolve()) }));
vi.stubEnv("TZ", "UTC");

import * as ipc from "../lib/ipc";
import UsagePanel from "./UsagePanel.svelte";

const NOW = new Date("2026-01-31T07:00:00Z");
const HOUR = 3_600_000;
const iso = (ms: number) => new Date(NOW.getTime() + ms).toISOString();

function snapshot(s: Partial<UsageSnapshot> = {}, u: Partial<UsageData> = {}): UsageSnapshot {
  return {
    usage: {
      session: { utilization: 40, resetsAt: iso(3 * HOUR + 12 * 60_000) },
      weekly: { utilization: 20, resetsAt: iso(48 * HOUR) },
      weeklySonnet: null,
      weeklyFable: null,
      sessionCredits: null,
      ...u,
    },
    extra: null,
    freeCreditsMinor: 0,
    creditCurrency: "USD",
    limitResets: [],
    fetchedAt: NOW.toISOString(),
    ...s,
  };
}

function makeApp(o: Partial<AppState> = {}, fetch: Partial<AppState["fetch"]> = {}, paceMarker = true): AppState {
  return {
    appVersion: "1.0.0",
    cookie: { present: true, masked: null },
    auth: "ok",
    usage: snapshot(),
    fetch: {
      loading: false, error: null, info: null, lastSuccess: NOW.toISOString(), stale: false,
      consecutiveFailures: 0, ...fetch,
    },
    status: null,
    banner: null,
    updateInstall: { canInstall: false, installing: false, progress: null, error: null },
    settings: {
      usageAlerts: true, statusAlerts: true, shortcutEnabled: false, shortcut: "", paceMarker,
      resetTimeStyle: "countdown", appearance: "system", trackedComponentIds: null,
      alertThresholds: [], perLimitAlerts: false, feedUrl: "",
    },
    system: { autostart: false, hotkeyRegistered: false, hotkeyError: null, dark: false, highContrast: false, win11: true },
    ui: { showPinTip: false, openCookiePanel: false, focusSection: null, focusSeq: 0 },
    history: [],
    accounts: [],
    ...o,
  };
}

const show = (app: AppState) => render(UsagePanel, { app, now: NOW });
const has = (text: string | RegExp) => screen.queryByText(text) !== null;

afterEach(cleanup);

describe("UsagePanel plan shapes", () => {
  it("Free: weekly only", () => {
    show(makeApp({ usage: snapshot({}, { session: { utilization: 0, resetsAt: null } }) }));
    expect(has("Session (5 hour)")).toBe(false);
    expect(has("Weekly (7 day)")).toBe(true);
    expect(has("20% used")).toBe(true);
    expect(has("No extra usage")).toBe(true);
  });

  it("Pro: session with time-only reset, weekly, Sonnet", () => {
    show(makeApp({ usage: snapshot({}, { weeklySonnet: { utilization: 7, resetsAt: null } }) }));
    expect(has("Session (5 hour)")).toBe(true);
    expect(has("Resets in 3h 12m")).toBe(true);
    expect(has("40% used")).toBe(true);
    expect(has("Weekly Sonnet (7 day)")).toBe(true);
    expect(has("Weekly Fable (7 day)")).toBe(false);
    expect(screen.getAllByRole("progressbar")).toHaveLength(3);
  });

  it("Max: Fable and session credits", () => {
    show(makeApp({
      usage: snapshot({}, {
        weeklyFable: { utilization: 3, resetsAt: null },
        sessionCredits: { used: 12.5, limit: 250, resetsAt: null },
      }),
    }));
    expect(has("Weekly Fable (7 day)")).toBe(true);
    expect(has("Claude session credits")).toBe(true);
    expect(has("$237.50 of $250 left")).toBe(true);
  });

  it("Fable under 1% is hidden", () => {
    show(makeApp({ usage: snapshot({}, { weeklyFable: { utilization: 0.4, resetsAt: null } }) }));
    expect(has("Weekly Fable (7 day)")).toBe(false);
  });

  it("no 5-hour plan hides the session row", () => {
    show(makeApp({ usage: snapshot({}, { session: null }) }));
    expect(has("Session (5 hour)")).toBe(false);
    expect(screen.getAllByRole("progressbar")).toHaveLength(1);
  });

  it("reset hover title carries the other style", () => {
    show(makeApp());
    expect(screen.getByText("Resets in 3h 12m").getAttribute("title")).toMatch(/^Resets at /);
  });
});

describe("UsagePanel extra usage", () => {
  const extra = (spentMinor: number, limitMinor: number) => ({ spentMinor, limitMinor, currency: "USD", resetsAt: "2026-02-01T00:00:00Z" });

  it("with a limit: bar, line and short reset", () => {
    show(makeApp({ usage: snapshot({ extra: extra(123, 5000) }) }));
    expect(has("Extra usage")).toBe(true);
    expect(screen.getByRole("progressbar", { name: "Extra usage" })).toBeInTheDocument();
    expect(has("$1.23 of $50.00 · 2%")).toBe(true);
    expect(has(/^Resets (Feb 1|1 Feb)$/)).toBe(true); // machine locale order
    expect(has("No extra usage")).toBe(false);
  });

  it("without a limit: spent line, no bar", () => {
    show(makeApp({ usage: snapshot({ extra: extra(123, 0) }) }));
    expect(has("$1.23 spent")).toBe(true);
    expect(screen.queryByRole("progressbar", { name: "Extra usage" })).toBeNull();
  });

  it("free credits only", () => {
    show(makeApp({ usage: snapshot({ freeCreditsMinor: 500 }) }));
    expect(has("Extra usage")).toBe(true);
    expect(has("$5.00 free credits left")).toBe(true);
    expect(has(/spent|of \$/)).toBe(false);
    expect(has("No extra usage")).toBe(false);
  });

  it("Manage → opens claude.ai usage settings", async () => {
    show(makeApp({ usage: snapshot({ freeCreditsMinor: 500 }) }));
    await fireEvent.click(screen.getByRole("button", { name: "Manage →" }));
    expect(ipc.openUrl).toHaveBeenCalledWith("https://claude.ai/new#settings/usage");
  });
});

describe("UsagePanel resets, status lines and states", () => {
  it("resets available replaces 'No extra usage'", () => {
    show(makeApp({ usage: snapshot({ limitResets: [{ title: "Reset", count: 2, expiresAt: iso(5 * HOUR) }] }) }));
    expect(has("2 limit resets available")).toBe(true);
    expect(has("Expires in 5h 0m")).toBe(true);
    expect(has("No extra usage")).toBe(false);
  });

  it("welcome without a cookie", () => {
    show(makeApp({ auth: "noCookie", usage: null, cookie: { present: false, masked: null } }));
    expect(has(/Welcome! Set your session cookie below/)).toBe(true);
    expect(has("Weekly (7 day)")).toBe(false);
  });

  it("fetching while the first load runs", () => {
    show(makeApp({ usage: null }, { loading: true, lastSuccess: null }));
    expect(has("Fetching your usage…")).toBe(true);
    expect(has(/Welcome/)).toBe(false);
  });

  it("error and info lines", () => {
    show(makeApp({}, { error: "Session expired. Update your cookie.", info: "Claude is rate limiting requests." }));
    expect(screen.getByRole("alert")).toHaveTextContent("Session expired. Update your cookie.");
    expect(has("Claude is rate limiting requests.")).toBe(true);
  });

  it("stale data line", () => {
    show(makeApp({}, { stale: true, lastSuccess: iso(-2 * HOUR) }));
    expect(has("Showing data from 2 hours ago")).toBe(true);
  });

  it("pace ticks follow the setting", () => {
    show(makeApp());
    expect(screen.getAllByTestId("pace-tick")).toHaveLength(2);
    cleanup();
    show(makeApp({}, {}, false));
    expect(screen.queryAllByTestId("pace-tick")).toHaveLength(0);
  });

  it("sparkline under the bars with enough history", () => {
    const history: HistoryPoint[] = [
      { at: iso(-3 * HOUR), session: 10, weekly: 18 },
      { at: iso(-HOUR), session: 40, weekly: 20 },
    ];
    show(makeApp({ history }));
    expect(screen.getByRole("img", { name: /Session usage/ })).toBeInTheDocument();
  });
});
