// Flyout formatting rules, ported exactly from app/ClaudeUsageBar.swift (UsageView).
// FROZEN CONTRACT (wave 0): exported names and signatures. Pure; no Tauri imports.
// `locale` parameters default to the Windows user locale (undefined → Intl default);
// tests pass "en-US" / "en-GB" to pin output.
//
// The one deliberate departure from macOS: every date/time goes through Intl in the
// user's locale (plan: "Windows locale date/time formats") instead of the fixed
// DateFormatter patterns ("MMM d", "d MMM yyyy 'at' h:mm a", "MMM d, h:mm a").
// The surrounding words and shapes ("on … at …", "Resets …", "Until …") are kept.
// Formatters are built per call, not cached, so a timezone/locale change while the
// app is running shows up on the next render.

import type { ResetGrant, ResetTimeStyle, StatusView } from "./types";

export type Band = "green" | "orange" | "red";

/** Fixed window lengths (seconds) for the pace marker. */
export const PACE_SESSION = 5 * 3600;
export const PACE_WEEKLY = 7 * 24 * 3600;

// Swift's `Double.rounded()` is schoolbook rounding (half away from zero); JS
// Math.round rounds half towards +infinity. Same for positives, kept exact anyway.
function roundHalfAway(x: number): number {
  return Math.sign(x) * Math.round(Math.abs(x));
}

// Swift `Int(x)` truncates toward zero; `+ 0` folds -0 into 0 so it never prints "-0".
function truncInt(x: number): number {
  return Math.trunc(x) + 0;
}

// Swift integer `/` truncates toward zero (JS `%` already matches Swift's sign rules).
function idiv(a: number, b: number): number {
  return truncInt(a / b);
}

function shortTime(d: Date, locale?: string): string {
  return new Intl.DateTimeFormat(locale, { timeStyle: "short" }).format(d);
}

/** Locale "Jan 31" / "31 Jan" — the Windows stand-in for macOS "MMM d". */
function monthDay(d: Date, locale?: string): string {
  return new Intl.DateTimeFormat(locale, { month: "short", day: "numeric" }).format(d);
}

/** "5d 23h", "3h 12m" or "12m"; minutes round up so it never reads "0m" early. */
export function countdown(to: Date, now: Date): string {
  const mins = truncInt(Math.ceil((to.getTime() - now.getTime()) / 60000));
  const d = idiv(mins, 1440);
  const h = idiv(mins % 1440, 60);
  const m = (mins % 60) + 0;
  if (d > 0) return `${d}d ${h}h`;
  if (h > 0) return `${h}h ${m}m`;
  return `${m}m`;
}

/** "now" when due, else "in {countdown}". */
export function timeLeft(to: Date, now: Date): string {
  return to.getTime() <= now.getTime() ? "now" : `in ${countdown(to, now)}`;
}

/** "at 7:59 AM" (includeDate false) or "on 31 Jan 2026 at 7:59 AM" (locale order). */
export function formatResetTime(d: Date, includeDate: boolean, locale?: string): string {
  if (includeDate) {
    // macOS fixed "d MMM yyyy 'at' h:mm a"; here the date part follows the locale
    // (en-US "Jan 31, 2026", en-GB "31 Jan 2026") and " at " stays literal.
    const day = new Intl.DateTimeFormat(locale, { day: "numeric", month: "short", year: "numeric" }).format(d);
    return `on ${day} at ${shortTime(d, locale)}`;
  }
  return `at ${shortTime(d, locale)}`;
}

/** Row label per Settings > Reset times: "Resets in 3h 12m" / "Resets at 7:59 AM". */
export function resetText(d: Date, style: ResetTimeStyle, now: Date, includeDate = true, locale?: string): string {
  return style === "date"
    ? `Resets ${formatResetTime(d, includeDate, locale)}`
    : `Resets ${timeLeft(d, now)}`;
}

/** The other style, shown on hover. */
export function resetHelp(d: Date, style: ResetTimeStyle, now: Date, includeDate = true, locale?: string): string {
  return style === "date"
    ? `Resets ${timeLeft(d, now)}`
    : `Resets ${formatResetTime(d, includeDate, locale)}`;
}

/** "N limit reset(s) available". */
export function resetRowTitle(count: number): string {
  return `${count} limit reset${count === 1 ? "" : "s"} available`;
}

/** Right side of the resets row: "Expires in 6d 4h" / "Until Oct 22" / "Next expires …" / "Next until …"; null without expiries. */
export function resetsExpiryText(grants: ResetGrant[], style: ResetTimeStyle, now: Date, locale?: string): string | null {
  const ends = grants.map((g) => date(g.expiresAt)).filter((d): d is Date => d !== null);
  if (ends.length === 0) return null;
  const first = ends.reduce((a, b) => (b.getTime() < a.getTime() ? b : a));
  // "Next" only when the grants expire at different instants: the soonest one is what matters.
  const next = new Set(ends.map((d) => d.getTime())).size > 1;
  if (style === "date") {
    // Last usable instant: an end at local midnight would otherwise read as the next day.
    const day = monthDay(new Date(first.getTime() - 1000), locale);
    return next ? `Next until ${day}` : `Until ${day}`;
  }
  return next ? `Next expires ${timeLeft(first, now)}` : `Expires ${timeLeft(first, now)}`;
}

/** Hover text listing each grant: "{title}{ (xN)}: expires Oct 22, 3:00 PM" sorted by expiry. */
export function resetsHelp(grants: ResetGrant[], locale?: string): string {
  // macOS "MMM d, h:mm a" → locale month/day + hour:minute.
  const f = new Intl.DateTimeFormat(locale, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  const key = (g: ResetGrant) => date(g.expiresAt)?.getTime() ?? Number.POSITIVE_INFINITY; // no expiry sorts last
  return [...grants]
    .sort((a, b) => {
      const ka = key(a), kb = key(b);
      return ka < kb ? -1 : ka > kb ? 1 : 0;
    })
    .map((g) => {
      const count = g.count > 1 ? ` (x${g.count})` : "";
      const exp = date(g.expiresAt);
      const when = exp ? `expires ${f.format(exp)}` : "no expiry";
      return `${g.title}${count}: ${when}`;
    })
    .join("\n");
}

/** Session credits money: "$250" when whole, else "$12.50". */
export function moneyDollars(v: number): string {
  return v === Math.round(v) ? `$${v.toFixed(0)}` : `$${v.toFixed(2)}`;
}

/** Minor units: "$1.23" for USD, else "EUR 1.23". */
export function moneyMinor(minor: number, currency: string): string {
  const v = (minor / 100).toFixed(2);
  return currency === "USD" ? `$${v}` : `${currency} ${v}`;
}

/** Extra usage line: "$1.23 of $50.00 · 2%" / "… · over limit" / "$1.23 spent" (no limit). */
export function extraUsageLine(spentMinor: number, limitMinor: number, currency: string): string {
  if (limitMinor > 0) {
    const pct = truncInt(roundHalfAway((spentMinor / limitMinor) * 100));
    // Exact % up to the limit; once over, just "over limit".
    const label = pct > 100 ? "over limit" : `${pct}%`;
    return `${moneyMinor(spentMinor, currency)} of ${moneyMinor(limitMinor, currency)} · ${label}`;
  }
  return `${moneyMinor(spentMinor, currency)} spent`;
}

/** "Resets Aug 1". */
export function shortReset(d: Date, locale?: string): string {
  return `Resets ${monthDay(d, locale)}`;
}

/** "just now", "5 mins ago", "1 hour ago", "2 days ago". */
export function relativeTime(d: Date, now: Date): string {
  const elapsed = truncInt((now.getTime() - d.getTime()) / 1000);
  if (elapsed < 60) return "just now";
  if (elapsed < 3600) {
    const m = idiv(elapsed, 60);
    return `${m} min${m === 1 ? "" : "s"} ago`;
  }
  if (elapsed < 86_400) {
    const h = idiv(elapsed, 3600);
    return `${h} hour${h === 1 ? "" : "s"} ago`;
  }
  const days = idiv(elapsed, 86_400);
  return `${days} day${days === 1 ? "" : "s"} ago`;
}

/** Short clock time for "Last updated: 7:59 AM". */
export function formatTime(d: Date, locale?: string): string {
  return shortTime(d, locale);
}

/** "{n}% used", truncating like Swift Int(). `fraction` is 0..1+. */
export function percentUsed(fraction: number): string {
  // Deliberate fix over macOS: `Int(0.29 * 100)` is 28 there because 0.29*100 is
  // 28.999999999999996 in binary floating point. A 1e-9 epsilon before truncating
  // absorbs that representation error while still truncating real fractions
  // (0.299 → 29%), so the label never reads one point low.
  return `${truncInt(fraction * 100 + 1e-9)}% used`;
}

/** <0.7 green, <0.9 orange, else red. `fraction` is 0..1+. */
export function band(fraction: number): Band {
  if (fraction < 0.7) return "green";
  if (fraction < 0.9) return "orange";
  return "red";
}

/** Status dot colour token for an indicator: none green, minor yellow, major orange, critical red, else gray. */
export function statusColor(indicator: string): "green" | "yellow" | "orange" | "red" | "gray" {
  switch (indicator) {
    case "none": return "green";
    case "minor": return "yellow";
    case "major": return "orange";
    case "critical": return "red";
    default: return "gray";
  }
}

/** Incident badge colour token: investigating red, identified orange, monitoring blue, resolved green, else gray. */
export function badgeColor(status: string): "red" | "orange" | "blue" | "green" | "gray" {
  // macOS draws "investigating" as red at 0.8 opacity; the opacity is a styling concern.
  switch (status) {
    case "investigating": return "red";
    case "identified": return "orange";
    case "monitoring": return "blue";
    case "resolved": return "green";
    default: return "gray";
  }
}

/** degraded / partial outage / major outage / maintenance / raw. */
export function componentLabel(status: string): string {
  switch (status) {
    case "degraded_performance": return "degraded";
    case "partial_outage": return "partial outage";
    case "major_outage": return "major outage";
    case "under_maintenance": return "maintenance";
    default: return status;
  }
}

/** Name before " (": "Claude API (api.anthropic.com)" → "Claude API". */
export function shortName(raw: string): string {
  const i = raw.indexOf(" (");
  return i >= 0 ? raw.slice(0, i) : raw;
}

/** Status row headline: "All Claude services operational" when effective is none, else the description. */
export function statusHeadline(s: StatusView): string {
  return s.effectiveIndicator === "none" ? "All Claude services operational" : s.description;
}

/** Second status line (macOS statusContextLine). */
export function statusContextLine(s: StatusView, now: Date): string {
  // `components` carries the tracked flag in summary order; `affected` is already
  // filtered to tracked components by the core (macOS filteredAffectedComponents).
  const tracked = s.components.filter((c) => c.tracked);
  const trackedNames = tracked.slice(0, 4).map((c) => shortName(c.name)).join(", ");
  const extra = tracked.length > 4 ? ` +${tracked.length - 4}` : "";
  const trackedSummary = tracked.length === 0 ? "No services tracked" : `Tracks ${trackedNames}${extra}`;
  const lastCheck = date(s.lastUpdated);

  if (s.effectiveIndicator === "none") {
    return lastCheck ? `${trackedSummary} · checked ${relativeTime(lastCheck, now)}` : trackedSummary;
  }
  if (s.affected.length > 0) {
    const names = s.affected.slice(0, 3).map((c) => shortName(c.name)).join(", ");
    const more = s.affected.length > 3 ? ` +${s.affected.length - 3}` : "";
    return `Affects: ${names}${more}`;
  }
  return lastCheck ? `Checked ${relativeTime(lastCheck, now)}` : "";
}

export interface Pace { expected: number; elapsed: number }
export interface PaceMarker { expected: number; tooltip: string }

/** Where usage "should" be; null when there is nothing honest to draw (see Swift `Pace.init`). */
export function pace(resetsAt: Date | null, windowSec: number, now: Date): Pace | null {
  // Null when: no data, reset already due (stale fetch — a marker pinned at 100%
  // would assert something false), or the clock sits before the window opened.
  // Window start is derived exactly from resetsAt - fixed window (flat seconds, DST-safe).
  if (!resetsAt || !(windowSec > 0) || !(now.getTime() < resetsAt.getTime())) return null;
  const elapsed = (now.getTime() - (resetsAt.getTime() - windowSec * 1000)) / 1000;
  if (!(elapsed >= 0)) return null;
  return { expected: Math.min(1, Math.max(0, elapsed / windowSec)), elapsed };
}

/** Marker + tooltip "On pace: 40% used, 41% expected by now" (±2 pt tolerance); null when disabled or no pace. */
export function paceMarker(usedFraction: number, resetsAt: Date | null, windowSec: number, enabled: boolean, now: Date): PaceMarker | null {
  if (!enabled) return null;
  const p = pace(resetsAt, windowSec, now);
  if (!p) return null;
  const usedPct = truncInt(roundHalfAway(usedFraction * 100));
  const expectedPct = truncInt(roundHalfAway(p.expected * 100));
  // Within 2 points counts as on pace; otherwise say which side of it you are.
  const status = Math.abs(usedPct - expectedPct) <= 2 ? "On pace"
    : usedPct > expectedPct ? "Over pace" : "Under pace";
  return { expected: p.expected, tooltip: `${status}: ${usedPct}% used, ${expectedPct}% expected by now` };
}

/** Parse an optional ISO string. */
export function date(iso: string | null | undefined): Date | null {
  if (!iso) return null;
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? null : d;
}
