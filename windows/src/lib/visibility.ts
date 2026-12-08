// Which usage rows the flyout shows, ported from app/ClaudeUsageBar.swift (UsageView,
// lines ~1922-2141). Pure predicates over AppState so every plan shape is unit
// testable without rendering. Text comes from format.ts; this file only decides
// what appears.

import type { AppState, HistoryPoint, UsageSnapshot } from "./types";

/** Every row UsagePanel can render, in display order. */
export type UsageRow =
  | "error"
  | "info"
  | "welcome"
  | "fetching"
  | "stale"
  | "session"
  | "weekly"
  | "weeklySonnet"
  | "weeklyFable"
  | "sessionCredits"
  | "extraUsage"
  | "resets"
  | "noExtraUsage"
  | "sparkline";

/** No session cookie yet: greet instead of showing bars. */
export function showWelcome(app: AppState): boolean {
  return app.auth === "noCookie";
}

/** A cookie is set but the first fetch hasn't landed: say so while it runs. */
export function showFetching(app: AppState): boolean {
  return app.auth !== "noCookie" && app.usage === null && app.fetch.loading;
}

/** Windows addition: the numbers on screen are from an older successful fetch. */
export function showStale(app: AppState): boolean {
  return app.fetch.stale && app.usage !== null && app.fetch.lastSuccess !== null;
}

/** Session (5 hour): hidden at 0% and on plans without a 5-hour limit. */
export function showSession(s: UsageSnapshot): boolean {
  const session = s.usage.session;
  return session !== null && session.utilization >= 1;
}

/** Weekly Sonnet: whenever the plan reports it. */
export function showWeeklySonnet(s: UsageSnapshot): boolean {
  return s.usage.weeklySonnet !== null;
}

/** Weekly Fable: only once usage reaches 1% (hidden while idle). */
export function showWeeklyFable(s: UsageSnapshot): boolean {
  const fable = s.usage.weeklyFable;
  return fable !== null && fable.utilization >= 1;
}

/** Claude session credits: from the first cent used, and only with an allowance. */
export function showSessionCredits(s: UsageSnapshot): boolean {
  const c = s.usage.sessionCredits;
  return c !== null && c.limit > 0 && c.used >= 0.01;
}

/** Pay-as-you-go spend in minor units (0 without an extra-usage record). */
export function extraSpent(s: UsageSnapshot): number {
  return s.extra?.spentMinor ?? 0;
}

/** Extra usage block: once credits are spent or free credits remain. */
export function showExtraUsage(s: UsageSnapshot): boolean {
  return extraSpent(s) > 0 || s.freeCreditsMinor > 0;
}

/** Spend bar inside the extra usage block: only with spend and a monthly limit. */
export function showExtraBar(s: UsageSnapshot): boolean {
  return extraSpent(s) > 0 && (s.extra?.limitMinor ?? 0) > 0;
}

/** "$x of $y · n%" / "$x spent" line inside the extra usage block. */
export function showExtraLine(s: UsageSnapshot): boolean {
  return extraSpent(s) > 0;
}

/** "{money} free credits left" line inside the extra usage block. */
export function showFreeCredits(s: UsageSnapshot): boolean {
  return s.freeCreditsMinor > 0;
}

/** Limit resets on hand, summed across grants. */
export function totalResets(s: UsageSnapshot): number {
  return s.limitResets.reduce((n, g) => n + g.count, 0);
}

/** "N limit resets available" row. */
export function showResets(s: UsageSnapshot): boolean {
  return totalResets(s) > 0;
}

/** Dim "No extra usage" line: no resets row and no extra usage block. */
export function showNoExtraUsage(s: UsageSnapshot): boolean {
  return !showResets(s) && !showExtraUsage(s);
}

/** Which series the sparkline draws: session when the latest point has one, else weekly. */
export function sparklineSeries(history: HistoryPoint[]): "session" | "weekly" {
  const last = history[history.length - 1];
  return last && last.session !== null ? "session" : "weekly";
}

/** The sparkline's points (time ms, percent), oldest first. */
export function sparklinePoints(history: HistoryPoint[]): { t: number; v: number }[] {
  const series = sparklineSeries(history);
  const out: { t: number; v: number }[] = [];
  for (const p of history) {
    const t = new Date(p.at).getTime();
    const v = series === "session" ? p.session : p.weekly;
    if (v === null || Number.isNaN(t)) continue;
    out.push({ t, v });
  }
  return out.sort((a, b) => a.t - b.t);
}

/** The sparkline needs at least two points to draw a line. */
export function showSparkline(app: AppState): boolean {
  return app.usage !== null && sparklinePoints(app.history).length >= 2;
}

/** Ordered list of the rows on screen for this state. */
export function visibleRows(app: AppState): UsageRow[] {
  const rows: UsageRow[] = [];
  if (app.fetch.error) rows.push("error");
  if (app.fetch.info) rows.push("info");
  if (showWelcome(app)) rows.push("welcome");
  if (showFetching(app)) rows.push("fetching");
  const s = app.usage;
  if (!s) return rows;
  if (showStale(app)) rows.push("stale");
  if (showSession(s)) rows.push("session");
  rows.push("weekly");
  if (showWeeklySonnet(s)) rows.push("weeklySonnet");
  if (showWeeklyFable(s)) rows.push("weeklyFable");
  if (showSessionCredits(s)) rows.push("sessionCredits");
  if (showExtraUsage(s)) rows.push("extraUsage");
  if (showResets(s)) rows.push("resets");
  else if (showNoExtraUsage(s)) rows.push("noExtraUsage");
  if (showSparkline(app)) rows.push("sparkline");
  return rows;
}
