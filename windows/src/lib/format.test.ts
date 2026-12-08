import { describe, expect, it, vi } from "vitest";
import {
  badgeColor, band, componentLabel, countdown, date, extraUsageLine, formatResetTime, formatTime,
  moneyDollars, moneyMinor, pace, PACE_SESSION, PACE_WEEKLY, paceMarker, percentUsed, relativeTime,
  resetHelp, resetRowTitle, resetsExpiryText, resetsHelp, resetText, shortName, shortReset,
  statusColor, statusContextLine, statusHeadline, timeLeft,
} from "./format";
import type { ComponentView, ResetGrant, StatusView } from "./types";

// Pin the timezone before any Date is formatted so clock/day expectations hold on
// every machine. (Imports above are hoisted, but format.ts formats nothing at load.)
vi.stubEnv("TZ", "UTC");

// Some ICU builds put U+202F / U+00A0 before AM/PM; compare on plain spaces.
const n = (s: string | null) => (s === null ? null : s.replace(/[  ]/g, " "));

const NOW = new Date("2026-01-31T07:00:00Z");
const plus = (ms: number) => new Date(NOW.getTime() + ms);
const SEC = 1000, MIN = 60 * SEC, HOUR = 60 * MIN, DAY = 24 * HOUR;
const RESET = new Date("2026-01-31T07:59:00Z");

describe("timezone pin", () => {
  it("formats in UTC", () => {
    expect(new Date("2026-01-31T23:30:00Z").getHours()).toBe(23);
  });
});

describe("countdown", () => {
  it("shows minutes, hours+minutes, days+hours", () => {
    expect(countdown(plus(12 * MIN), NOW)).toBe("12m");
    expect(countdown(plus(3 * HOUR + 12 * MIN), NOW)).toBe("3h 12m");
    expect(countdown(plus(5 * DAY + 23 * HOUR + 59 * MIN), NOW)).toBe("5d 23h");
    expect(countdown(plus(60 * MIN), NOW)).toBe("1h 0m");
    expect(countdown(plus(DAY), NOW)).toBe("1d 0h");
  });
  it("rounds minutes up", () => {
    expect(countdown(plus(30 * SEC), NOW)).toBe("1m");
    expect(countdown(plus(11 * MIN + 1), NOW)).toBe("12m");
    expect(countdown(plus(59 * MIN + 1), NOW)).toBe("1h 0m");
    expect(countdown(NOW, NOW)).toBe("0m");
  });
});

describe("timeLeft", () => {
  it("is now when due", () => {
    expect(timeLeft(NOW, NOW)).toBe("now");
    expect(timeLeft(plus(-5 * MIN), NOW)).toBe("now");
  });
  it("prefixes in", () => {
    expect(timeLeft(plus(3 * HOUR + 12 * MIN), NOW)).toBe("in 3h 12m");
  });
});

describe("formatResetTime / formatTime", () => {
  it("time only", () => {
    expect(n(formatResetTime(RESET, false, "en-US"))).toBe("at 7:59 AM");
    expect(n(formatResetTime(RESET, false, "en-GB"))).toBe("at 07:59");
    expect(n(formatResetTime(new Date("2026-01-31T19:05:00Z"), false, "en-US"))).toBe("at 7:05 PM");
  });
  it("with date in locale order", () => {
    expect(n(formatResetTime(RESET, true, "en-US"))).toBe("on Jan 31, 2026 at 7:59 AM");
    expect(n(formatResetTime(RESET, true, "en-GB"))).toBe("on 31 Jan 2026 at 07:59");
  });
  it("formatTime is the short clock", () => {
    expect(n(formatTime(RESET, "en-US"))).toBe("7:59 AM");
    expect(n(formatTime(RESET, "en-GB"))).toBe("07:59");
  });
});

describe("resetText / resetHelp", () => {
  const d = plus(59 * MIN);
  it("countdown style", () => {
    expect(resetText(d, "countdown", NOW, true, "en-US")).toBe("Resets in 59m");
    expect(n(resetHelp(d, "countdown", NOW, true, "en-US"))).toBe("Resets on Jan 31, 2026 at 7:59 AM");
    expect(n(resetHelp(d, "countdown", NOW, false, "en-US"))).toBe("Resets at 7:59 AM");
  });
  it("date style", () => {
    expect(n(resetText(d, "date", NOW, true, "en-GB"))).toBe("Resets on 31 Jan 2026 at 07:59");
    expect(n(resetText(d, "date", NOW, false, "en-US"))).toBe("Resets at 7:59 AM");
    expect(resetHelp(d, "date", NOW, true, "en-US")).toBe("Resets in 59m");
  });
  it("includeDate defaults to true", () => {
    expect(n(resetText(d, "date", NOW, undefined, "en-US"))).toBe("Resets on Jan 31, 2026 at 7:59 AM");
  });
  it("due resets read now", () => {
    expect(resetText(plus(-MIN), "countdown", NOW)).toBe("Resets now");
  });
});

describe("resets row", () => {
  const g = (title: string, count: number, expiresAt: string | null): ResetGrant => ({ title, count, expiresAt });

  it("title pluralises", () => {
    expect(resetRowTitle(1)).toBe("1 limit reset available");
    expect(resetRowTitle(3)).toBe("3 limit resets available");
    expect(resetRowTitle(0)).toBe("0 limit resets available");
  });

  it("expiry text is null without expiries", () => {
    expect(resetsExpiryText([], "countdown", NOW)).toBeNull();
    expect(resetsExpiryText([g("A", 1, null)], "date", NOW)).toBeNull();
  });

  it("countdown mode", () => {
    const at = plus(6 * DAY + 4 * HOUR).toISOString();
    expect(resetsExpiryText([g("A", 1, at)], "countdown", NOW)).toBe("Expires in 6d 4h");
    // Same instant twice is not "Next".
    expect(resetsExpiryText([g("A", 1, at), g("B", 2, at)], "countdown", NOW)).toBe("Expires in 6d 4h");
    expect(resetsExpiryText([g("A", 1, at), g("B", 1, plus(2 * HOUR).toISOString()), g("C", 1, null)], "countdown", NOW))
      .toBe("Next expires in 2h 0m");
    expect(resetsExpiryText([g("A", 1, plus(-HOUR).toISOString())], "countdown", NOW)).toBe("Expires now");
  });

  it("date mode uses the last usable instant", () => {
    const midnight = "2026-10-23T00:00:00Z";
    expect(resetsExpiryText([g("A", 1, midnight)], "date", NOW, "en-US")).toBe("Until Oct 22");
    expect(resetsExpiryText([g("A", 1, midnight)], "date", NOW, "en-GB")).toBe("Until 22 Oct");
    expect(resetsExpiryText([g("A", 1, "2026-10-23T15:00:00Z")], "date", NOW, "en-US")).toBe("Until Oct 23");
    expect(resetsExpiryText([g("A", 1, "2026-11-01T00:00:00Z"), g("B", 1, midnight)], "date", NOW, "en-US"))
      .toBe("Next until Oct 22");
  });

  it("help sorts by expiry, no expiry last", () => {
    const grants = [
      g("Never", 1, null),
      g("Later", 3, "2026-11-01T15:00:00Z"),
      g("Sooner", 1, "2026-10-22T15:00:00Z"),
    ];
    expect(n(resetsHelp(grants, "en-US"))).toBe(
      "Sooner: expires Oct 22, 3:00 PM\nLater (x3): expires Nov 1, 3:00 PM\nNever: no expiry",
    );
    expect(n(resetsHelp(grants, "en-GB"))).toBe(
      "Sooner: expires 22 Oct, 15:00\nLater (x3): expires 1 Nov, 15:00\nNever: no expiry",
    );
    expect(resetsHelp([])).toBe("");
  });
});

describe("money", () => {
  it("moneyDollars", () => {
    expect(moneyDollars(250)).toBe("$250");
    expect(moneyDollars(0)).toBe("$0");
    expect(moneyDollars(12.5)).toBe("$12.50");
    expect(moneyDollars(0.01)).toBe("$0.01");
  });
  it("moneyMinor", () => {
    expect(moneyMinor(123, "USD")).toBe("$1.23");
    expect(moneyMinor(5000, "USD")).toBe("$50.00");
    expect(moneyMinor(123, "EUR")).toBe("EUR 1.23");
  });
  it("extraUsageLine", () => {
    expect(extraUsageLine(123, 5000, "USD")).toBe("$1.23 of $50.00 · 2%");
    expect(extraUsageLine(25, 1000, "USD")).toBe("$0.25 of $10.00 · 3%"); // 2.5 rounds up
    expect(extraUsageLine(5000, 5000, "USD")).toBe("$50.00 of $50.00 · 100%");
    expect(extraUsageLine(5020, 5000, "USD")).toBe("$50.20 of $50.00 · 100%"); // 100.4 → 100
    expect(extraUsageLine(5100, 5000, "EUR")).toBe("EUR 51.00 of EUR 50.00 · over limit");
    expect(extraUsageLine(123, 0, "USD")).toBe("$1.23 spent");
    expect(extraUsageLine(123, 0, "GBP")).toBe("GBP 1.23 spent");
  });
  it("shortReset", () => {
    const d = new Date("2026-08-01T12:00:00Z");
    expect(shortReset(d, "en-US")).toBe("Resets Aug 1");
    expect(shortReset(d, "en-GB")).toBe("Resets 1 Aug");
  });
});

describe("relativeTime", () => {
  const ago = (ms: number) => relativeTime(plus(-ms), NOW);
  it("matches macOS wording", () => {
    expect(ago(0)).toBe("just now");
    expect(ago(59 * SEC)).toBe("just now");
    expect(ago(-5 * MIN)).toBe("just now");
    expect(ago(60 * SEC)).toBe("1 min ago");
    expect(ago(5 * MIN + 59 * SEC)).toBe("5 mins ago");
    expect(ago(HOUR)).toBe("1 hour ago");
    expect(ago(23 * HOUR)).toBe("23 hours ago");
    expect(ago(DAY)).toBe("1 day ago");
    expect(ago(2 * DAY + HOUR)).toBe("2 days ago");
  });
});

describe("percentUsed / band", () => {
  it("fixes the macOS float truncation", () => {
    expect(percentUsed(0.29)).toBe("29% used");
    expect(percentUsed(0.57)).toBe("57% used");
  });
  it("still truncates real fractions", () => {
    expect(percentUsed(0)).toBe("0% used");
    expect(percentUsed(0.299)).toBe("29% used");
    expect(percentUsed(0.999)).toBe("99% used");
    expect(percentUsed(1)).toBe("100% used");
    expect(percentUsed(1.2)).toBe("120% used");
  });
  it("band boundaries", () => {
    expect(band(0)).toBe("green");
    expect(band(0.69)).toBe("green");
    expect(band(0.7)).toBe("orange");
    expect(band(0.89)).toBe("orange");
    expect(band(0.9)).toBe("red");
    expect(band(1.5)).toBe("red");
  });
});

describe("colours and labels", () => {
  it("statusColor", () => {
    expect(statusColor("none")).toBe("green");
    expect(statusColor("minor")).toBe("yellow");
    expect(statusColor("major")).toBe("orange");
    expect(statusColor("critical")).toBe("red");
    expect(statusColor("weird")).toBe("gray");
  });
  it("badgeColor", () => {
    expect(badgeColor("investigating")).toBe("red");
    expect(badgeColor("identified")).toBe("orange");
    expect(badgeColor("monitoring")).toBe("blue");
    expect(badgeColor("resolved")).toBe("green");
    expect(badgeColor("postmortem")).toBe("gray");
  });
  it("componentLabel", () => {
    expect(componentLabel("degraded_performance")).toBe("degraded");
    expect(componentLabel("partial_outage")).toBe("partial outage");
    expect(componentLabel("major_outage")).toBe("major outage");
    expect(componentLabel("under_maintenance")).toBe("maintenance");
    expect(componentLabel("operational")).toBe("operational");
  });
  it("shortName", () => {
    expect(shortName("Claude API (api.anthropic.com)")).toBe("Claude API");
    expect(shortName("claude.ai")).toBe("claude.ai");
    expect(shortName("Odd(name)")).toBe("Odd(name)");
  });
});

describe("status lines", () => {
  const comp = (name: string, tracked = true): ComponentView => ({ id: name, name, status: "operational", tracked });
  const view = (over: Partial<StatusView>): StatusView => ({
    effectiveIndicator: "none",
    description: "All Systems Operational",
    incidents: [],
    affected: [],
    components: [],
    hasIssue: false,
    lastUpdated: null,
    ...over,
  });
  const checked = plus(-5 * MIN).toISOString();

  it("headline", () => {
    expect(statusHeadline(view({}))).toBe("All Claude services operational");
    expect(statusHeadline(view({ effectiveIndicator: "minor", description: "Partially Degraded Service" })))
      .toBe("Partially Degraded Service");
  });

  it("operational: tracked summary", () => {
    expect(statusContextLine(view({}), NOW)).toBe("No services tracked");
    expect(statusContextLine(view({ lastUpdated: checked }), NOW)).toBe("No services tracked · checked 5 mins ago");
    const components = [
      comp("claude.ai"), comp("Untracked", false), comp("Claude API (api.anthropic.com)"),
      comp("Claude Code"), comp("Console"), comp("Fable"), comp("Sonnet"),
    ];
    expect(statusContextLine(view({ components }), NOW)).toBe("Tracks claude.ai, Claude API, Claude Code, Console +2");
    expect(statusContextLine(view({ components: components.slice(0, 4), lastUpdated: checked }), NOW))
      .toBe("Tracks claude.ai, Claude API, Claude Code · checked 5 mins ago");
  });

  it("issue: affected list", () => {
    const affected = ["A (x)", "B", "C", "D", "E"].map((name) => ({ id: name, name, status: "major_outage" }));
    const s = view({ effectiveIndicator: "major", affected: affected.slice(0, 3), lastUpdated: checked });
    expect(statusContextLine(s, NOW)).toBe("Affects: A, B, C");
    expect(statusContextLine({ ...s, affected }, NOW)).toBe("Affects: A, B, C +2");
  });

  it("issue without affected components", () => {
    expect(statusContextLine(view({ effectiveIndicator: "minor", lastUpdated: checked }), NOW)).toBe("Checked 5 mins ago");
    expect(statusContextLine(view({ effectiveIndicator: "minor" }), NOW)).toBe("");
  });
});

describe("pace", () => {
  it("is null when there is nothing honest to draw", () => {
    expect(pace(null, PACE_SESSION, NOW)).toBeNull();
    expect(pace(plus(HOUR), 0, NOW)).toBeNull();
    expect(pace(NOW, PACE_SESSION, NOW)).toBeNull(); // reset due
    expect(pace(plus(-HOUR), PACE_SESSION, NOW)).toBeNull();
    expect(pace(plus(6 * HOUR), PACE_SESSION, NOW)).toBeNull(); // before window opened
  });
  it("derives the window start from resetsAt", () => {
    expect(pace(plus(2.5 * HOUR), PACE_SESSION, NOW)).toEqual({ expected: 0.5, elapsed: 9000 });
    expect(pace(plus(5 * HOUR), PACE_SESSION, NOW)).toEqual({ expected: 0, elapsed: 0 });
    const w = pace(plus(3.5 * DAY), PACE_WEEKLY, NOW);
    expect(w?.expected).toBeCloseTo(0.5);
  });
});

describe("paceMarker", () => {
  const r = plus(3 * HOUR); // session: 2h of 5h elapsed → 40% expected
  it("null when disabled or no pace", () => {
    expect(paceMarker(0.4, r, PACE_SESSION, false, NOW)).toBeNull();
    expect(paceMarker(0.4, null, PACE_SESSION, true, NOW)).toBeNull();
  });
  it("on pace within 2 points", () => {
    expect(paceMarker(0.4, r, PACE_SESSION, true, NOW)).toEqual({
      expected: 0.4, tooltip: "On pace: 40% used, 40% expected by now",
    });
    expect(paceMarker(0.42, r, PACE_SESSION, true, NOW)?.tooltip).toBe("On pace: 42% used, 40% expected by now");
    expect(paceMarker(0.38, r, PACE_SESSION, true, NOW)?.tooltip).toBe("On pace: 38% used, 40% expected by now");
  });
  it("over and under", () => {
    expect(paceMarker(0.43, r, PACE_SESSION, true, NOW)?.tooltip).toBe("Over pace: 43% used, 40% expected by now");
    expect(paceMarker(0.1, r, PACE_SESSION, true, NOW)?.tooltip).toBe("Under pace: 10% used, 40% expected by now");
  });
});

describe("date", () => {
  it("parses optional ISO", () => {
    expect(date(null)).toBeNull();
    expect(date("")).toBeNull();
    expect(date("nope")).toBeNull();
    expect(date("2026-01-31T07:59:00Z")?.getTime()).toBe(RESET.getTime());
  });
});
