// Flyout formatting rules, ported exactly from app/ClaudeUsageBar.swift (UsageView).
// FROZEN CONTRACT (wave 0): exported names and signatures. Pure; no Tauri imports.
// `locale` parameters default to the Windows user locale (undefined → Intl default);
// tests pass "en-US" / "en-GB" to pin output.

import type { ResetGrant, ResetTimeStyle, StatusView } from "./types";

export type Band = "green" | "orange" | "red";

/** Fixed window lengths (seconds) for the pace marker. */
export const PACE_SESSION = 5 * 3600;
export const PACE_WEEKLY = 7 * 24 * 3600;

const todo = (name: string): never => {
  throw new Error(`format.${name}: not implemented (wave 1)`);
};

/** "5d 23h", "3h 12m" or "12m"; minutes round up so it never reads "0m" early. */
export function countdown(_to: Date, _now: Date): string { return todo("countdown"); }

/** "now" when due, else "in {countdown}". */
export function timeLeft(_to: Date, _now: Date): string { return todo("timeLeft"); }

/** "at 7:59 AM" (includeDate false) or "on 31 Jan 2026 at 7:59 AM" (locale order). */
export function formatResetTime(_d: Date, _includeDate: boolean, _locale?: string): string { return todo("formatResetTime"); }

/** Row label per Settings > Reset times: "Resets in 3h 12m" / "Resets at 7:59 AM". */
export function resetText(_d: Date, _style: ResetTimeStyle, _now: Date, _includeDate = true, _locale?: string): string { return todo("resetText"); }

/** The other style, shown on hover. */
export function resetHelp(_d: Date, _style: ResetTimeStyle, _now: Date, _includeDate = true, _locale?: string): string { return todo("resetHelp"); }

/** "N limit reset(s) available". */
export function resetRowTitle(_count: number): string { return todo("resetRowTitle"); }

/** Right side of the resets row: "Expires in 6d 4h" / "Until Oct 22" / "Next expires …" / "Next until …"; null without expiries. */
export function resetsExpiryText(_grants: ResetGrant[], _style: ResetTimeStyle, _now: Date, _locale?: string): string | null { return todo("resetsExpiryText"); }

/** Hover text listing each grant: "{title}{ (xN)}: expires Oct 22, 3:00 PM" sorted by expiry. */
export function resetsHelp(_grants: ResetGrant[], _locale?: string): string { return todo("resetsHelp"); }

/** Session credits money: "$250" when whole, else "$12.50". */
export function moneyDollars(_v: number): string { return todo("moneyDollars"); }

/** Minor units: "$1.23" for USD, else "EUR 1.23". */
export function moneyMinor(_minor: number, _currency: string): string { return todo("moneyMinor"); }

/** Extra usage line: "$1.23 of $50.00 · 2%" / "… · over limit" / "$1.23 spent" (no limit). */
export function extraUsageLine(_spentMinor: number, _limitMinor: number, _currency: string): string { return todo("extraUsageLine"); }

/** "Resets Aug 1". */
export function shortReset(_d: Date, _locale?: string): string { return todo("shortReset"); }

/** "just now", "5 mins ago", "1 hour ago", "2 days ago". */
export function relativeTime(_d: Date, _now: Date): string { return todo("relativeTime"); }

/** Short clock time for "Last updated: 7:59 AM". */
export function formatTime(_d: Date, _locale?: string): string { return todo("formatTime"); }

/** "{n}% used", truncating like Swift Int(). `fraction` is 0..1+. */
export function percentUsed(_fraction: number): string { return todo("percentUsed"); }

/** <0.7 green, <0.9 orange, else red. `fraction` is 0..1+. */
export function band(_fraction: number): Band { return todo("band"); }

/** Status dot colour token for an indicator: none green, minor yellow, major orange, critical red, else gray. */
export function statusColor(_indicator: string): "green" | "yellow" | "orange" | "red" | "gray" { return todo("statusColor"); }

/** Incident badge colour token: investigating red, identified orange, monitoring blue, resolved green, else gray. */
export function badgeColor(_status: string): "red" | "orange" | "blue" | "green" | "gray" { return todo("badgeColor"); }

/** degraded / partial outage / major outage / maintenance / raw. */
export function componentLabel(_status: string): string { return todo("componentLabel"); }

/** Name before " (": "Claude API (api.anthropic.com)" → "Claude API". */
export function shortName(_raw: string): string { return todo("shortName"); }

/** Status row headline: "All Claude services operational" when effective is none, else the description. */
export function statusHeadline(_s: StatusView): string { return todo("statusHeadline"); }

/** Second status line (macOS statusContextLine). */
export function statusContextLine(_s: StatusView, _now: Date): string { return todo("statusContextLine"); }

export interface Pace { expected: number; elapsed: number }
export interface PaceMarker { expected: number; tooltip: string }

/** Where usage "should" be; null when there is nothing honest to draw (see Swift `Pace.init`). */
export function pace(_resetsAt: Date | null, _windowSec: number, _now: Date): Pace | null { return todo("pace"); }

/** Marker + tooltip "On pace: 40% used, 41% expected by now" (±2 pt tolerance); null when disabled or no pace. */
export function paceMarker(_usedFraction: number, _resetsAt: Date | null, _windowSec: number, _enabled: boolean, _now: Date): PaceMarker | null { return todo("paceMarker"); }

/** Parse an optional ISO string. */
export function date(iso: string | null | undefined): Date | null {
  if (!iso) return null;
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? null : d;
}
