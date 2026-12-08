import { describe, expect, it, vi } from "vitest";
import type { AppState, HistoryPoint, UsageData, UsageSnapshot } from "./types";
import {
  showExtraBar, showExtraLine, showFreeCredits, showSparkline, sparklinePoints, sparklineSeries,
  totalResets, visibleRows,
} from "./visibility";

vi.stubEnv("TZ", "UTC");

const NOW = new Date("2026-01-31T07:00:00Z");
const iso = (ms: number) => new Date(NOW.getTime() + ms).toISOString();
const HOUR = 3_600_000;

function usage(u: Partial<UsageData> = {}): UsageData {
  return {
    session: { utilization: 40, resetsAt: iso(2 * HOUR) },
    weekly: { utilization: 20, resetsAt: iso(48 * HOUR) },
    weeklySonnet: null,
    weeklyFable: null,
    sessionCredits: null,
    ...u,
  };
}

function snapshot(s: Partial<UsageSnapshot> = {}, u: Partial<UsageData> = {}): UsageSnapshot {
  return {
    usage: usage(u),
    extra: null,
    freeCreditsMinor: 0,
    creditCurrency: "USD",
    limitResets: [],
    fetchedAt: NOW.toISOString(),
    ...s,
  };
}

function makeApp(o: Partial<AppState> = {}, fetch: Partial<AppState["fetch"]> = {}): AppState {
  return {
    appVersion: "1.0.0",
    cookie: { present: true, masked: "sk-…abcd" },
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
      usageAlerts: true, statusAlerts: true, shortcutEnabled: false, shortcut: "", paceMarker: true,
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

describe("visibleRows by plan shape", () => {
  it("Free: weekly only, no session at 0%", () => {
    const app = makeApp({ usage: snapshot({}, { session: { utilization: 0, resetsAt: null } }) });
    expect(visibleRows(app)).toEqual(["weekly", "noExtraUsage"]);
  });

  it("Pro: session + weekly + Sonnet", () => {
    const app = makeApp({ usage: snapshot({}, { weeklySonnet: { utilization: 5, resetsAt: null } }) });
    expect(visibleRows(app)).toEqual(["session", "weekly", "weeklySonnet", "noExtraUsage"]);
  });

  it("Max: Fable and session credits", () => {
    const app = makeApp({
      usage: snapshot({}, {
        weeklySonnet: { utilization: 0, resetsAt: null },
        weeklyFable: { utilization: 3, resetsAt: iso(HOUR) },
        sessionCredits: { used: 12.5, limit: 250, resetsAt: null },
      }),
    });
    expect(visibleRows(app)).toEqual([
      "session", "weekly", "weeklySonnet", "weeklyFable", "sessionCredits", "noExtraUsage",
    ]);
  });

  it("plan without a 5-hour limit hides session", () => {
    const app = makeApp({ usage: snapshot({}, { session: null }) });
    expect(visibleRows(app)).toEqual(["weekly", "noExtraUsage"]);
  });

  it("session shows from 1%", () => {
    const app = makeApp({ usage: snapshot({}, { session: { utilization: 1, resetsAt: null } }) });
    expect(visibleRows(app)).toContain("session");
  });

  it("Fable under 1% stays hidden", () => {
    const app = makeApp({ usage: snapshot({}, { weeklyFable: { utilization: 0.5, resetsAt: null } }) });
    expect(visibleRows(app)).not.toContain("weeklyFable");
  });

  it("session credits hidden below one cent or without an allowance", () => {
    const tiny = makeApp({ usage: snapshot({}, { sessionCredits: { used: 0.009, limit: 250, resetsAt: null } }) });
    expect(visibleRows(tiny)).not.toContain("sessionCredits");
    const noLimit = makeApp({ usage: snapshot({}, { sessionCredits: { used: 5, limit: 0, resetsAt: null } }) });
    expect(visibleRows(noLimit)).not.toContain("sessionCredits");
  });
});

describe("extra usage", () => {
  const extra = (spentMinor: number, limitMinor: number) => ({ spentMinor, limitMinor, currency: "USD", resetsAt: null });

  it("with a limit: block, bar and line; no 'No extra usage'", () => {
    const s = snapshot({ extra: extra(123, 5000) });
    const app = makeApp({ usage: s });
    expect(visibleRows(app)).toEqual(["session", "weekly", "extraUsage"]);
    expect(showExtraBar(s)).toBe(true);
    expect(showExtraLine(s)).toBe(true);
    expect(showFreeCredits(s)).toBe(false);
  });

  it("without a limit: line but no bar", () => {
    const s = snapshot({ extra: extra(123, 0) });
    expect(visibleRows(makeApp({ usage: s }))).toContain("extraUsage");
    expect(showExtraBar(s)).toBe(false);
    expect(showExtraLine(s)).toBe(true);
  });

  it("zero spend and no free credits: no block", () => {
    const s = snapshot({ extra: extra(0, 5000) });
    expect(visibleRows(makeApp({ usage: s }))).toEqual(["session", "weekly", "noExtraUsage"]);
  });

  it("free credits only: block with the free line, no bar or spend line", () => {
    const s = snapshot({ freeCreditsMinor: 500 });
    expect(visibleRows(makeApp({ usage: s }))).toEqual(["session", "weekly", "extraUsage"]);
    expect(showExtraBar(s)).toBe(false);
    expect(showExtraLine(s)).toBe(false);
    expect(showFreeCredits(s)).toBe(true);
  });
});

describe("limit resets", () => {
  it("resets row replaces 'No extra usage'", () => {
    const s = snapshot({ limitResets: [{ title: "Reset", count: 2, expiresAt: null }, { title: "Promo", count: 1, expiresAt: null }] });
    expect(totalResets(s)).toBe(3);
    expect(visibleRows(makeApp({ usage: s }))).toEqual(["session", "weekly", "resets"]);
  });

  it("shows alongside extra usage", () => {
    const s = snapshot({ freeCreditsMinor: 100, limitResets: [{ title: "Reset", count: 1, expiresAt: null }] });
    expect(visibleRows(makeApp({ usage: s }))).toEqual(["session", "weekly", "extraUsage", "resets"]);
  });

  it("grants with zero count don't show a row", () => {
    const s = snapshot({ limitResets: [{ title: "Reset", count: 0, expiresAt: null }] });
    expect(visibleRows(makeApp({ usage: s }))).toContain("noExtraUsage");
  });
});

describe("no data yet", () => {
  it("no cookie: welcome only", () => {
    const app = makeApp({ auth: "noCookie", usage: null, cookie: { present: false, masked: null } });
    expect(visibleRows(app)).toEqual(["welcome"]);
  });

  it("cookie set and loading: fetching line", () => {
    expect(visibleRows(makeApp({ usage: null }, { loading: true, lastSuccess: null }))).toEqual(["fetching"]);
  });

  it("cookie set, idle, no data: nothing extra", () => {
    expect(visibleRows(makeApp({ usage: null }, { lastSuccess: null }))).toEqual([]);
  });

  it("error and info lines lead", () => {
    const app = makeApp({ usage: null, auth: "expired" }, { error: "Session expired", info: "Rate limited", lastSuccess: null });
    expect(visibleRows(app)).toEqual(["error", "info"]);
  });
});

describe("stale", () => {
  it("shows when stale with data", () => {
    expect(visibleRows(makeApp({}, { stale: true }))[0]).toBe("stale");
  });
  it("hidden without a last success", () => {
    expect(visibleRows(makeApp({}, { stale: true, lastSuccess: null }))).not.toContain("stale");
  });
});

describe("sparkline", () => {
  const pt = (h: number, session: number | null, weekly: number): HistoryPoint => ({ at: iso(-h * HOUR), session, weekly });

  it("uses session when the latest point has one", () => {
    const h = [pt(3, null, 10), pt(2, 20, 11), pt(1, 30, 12)];
    expect(sparklineSeries(h)).toBe("session");
    expect(sparklinePoints(h).map((p) => p.v)).toEqual([20, 30]);
  });

  it("falls back to weekly", () => {
    const h = [pt(2, 20, 11), pt(1, null, 12)];
    expect(sparklineSeries(h)).toBe("weekly");
    expect(sparklinePoints(h).map((p) => p.v)).toEqual([11, 12]);
  });

  it("needs two points and data", () => {
    expect(showSparkline(makeApp({ history: [pt(1, 5, 5)] }))).toBe(false);
    expect(showSparkline(makeApp({ history: [pt(2, 5, 5), pt(1, 6, 6)] }))).toBe(true);
    expect(showSparkline(makeApp({ usage: null, history: [pt(2, 5, 5), pt(1, 6, 6)] }))).toBe(false);
    expect(visibleRows(makeApp({ history: [pt(2, 5, 5), pt(1, 6, 6)] })).at(-1)).toBe("sparkline");
  });
});
