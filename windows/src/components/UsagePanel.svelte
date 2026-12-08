<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0).
  // The usage section of the flyout: error/info lines, the welcome or loading
  // line, one row per limit, session credits, extra usage, limit resets and the
  // history sparkline. Port of app/ClaudeUsageBar.swift 1922-2141; which rows show
  // is decided in lib/visibility.ts and every string comes from lib/format.ts.
  // Time-based text is recomputed from `now` (App ticks it every minute).
  import type { AppState, Limit } from "../lib/types";
  import * as ipc from "../lib/ipc";
  import {
    band, date, extraUsageLine, moneyDollars, moneyMinor, PACE_SESSION, PACE_WEEKLY,
    paceMarker, type PaceMarker, percentUsed, relativeTime, resetHelp, resetRowTitle,
    resetsExpiryText, resetsHelp, resetText, shortReset, type Band,
  } from "../lib/format";
  import {
    showExtraBar, showExtraLine, showExtraUsage, showFetching, showFreeCredits, showNoExtraUsage,
    showResets, showSession, showSessionCredits, showSparkline, showStale, showWeeklyFable,
    showWeeklySonnet, totalResets,
  } from "../lib/visibility";
  import UsageBar from "./UsageBar.svelte";
  import Sparkline from "./Sparkline.svelte";
  interface Props { app: AppState; now: Date }
  let { app, now }: Props = $props();

  const MANAGE_URL = "https://claude.ai/new#settings/usage";

  interface Row {
    id: string;
    title: string;
    reset: string | null;
    resetHelp: string | null;
    value: number;
    band: Band;
    pace: PaceMarker | null;
    caption: string;
  }

  let snap = $derived(app.usage);
  let style = $derived(app.settings.resetTimeStyle);

  function limitRow(id: string, title: string, l: Limit, windowSec: number, includeDate: boolean): Row {
    const fraction = l.utilization / 100;
    const at = date(l.resetsAt);
    return {
      id,
      title,
      reset: at ? resetText(at, style, now, includeDate) : null,
      resetHelp: at ? resetHelp(at, style, now, includeDate) : null,
      value: fraction,
      band: band(fraction),
      pace: paceMarker(fraction, at, windowSec, app.settings.paceMarker, now),
      caption: percentUsed(fraction),
    };
  }

  let rows = $derived.by((): Row[] => {
    if (!snap) return [];
    const u = snap.usage;
    const out: Row[] = [];
    if (showSession(snap) && u.session) out.push(limitRow("session", "Session (5 hour)", u.session, PACE_SESSION, false));
    out.push(limitRow("weekly", "Weekly (7 day)", u.weekly, PACE_WEEKLY, true));
    if (showWeeklySonnet(snap) && u.weeklySonnet) out.push(limitRow("weeklySonnet", "Weekly Sonnet (7 day)", u.weeklySonnet, PACE_WEEKLY, true));
    if (showWeeklyFable(snap) && u.weeklyFable) out.push(limitRow("weeklyFable", "Weekly Fable (7 day)", u.weeklyFable, PACE_WEEKLY, true));
    const c = u.sessionCredits;
    if (showSessionCredits(snap) && c) {
      const at = date(c.resetsAt);
      const fraction = c.used / c.limit;
      out.push({
        id: "sessionCredits",
        title: "Claude session credits",
        reset: at ? resetText(at, style, now) : null,
        resetHelp: at ? resetHelp(at, style, now) : null,
        value: fraction,
        band: band(fraction),
        pace: null,
        caption: `${moneyDollars(Math.max(0, c.limit - c.used))} of ${moneyDollars(c.limit)} left`,
      });
    }
    return out;
  });

  let extra = $derived.by(() => {
    if (!snap || !showExtraUsage(snap)) return null;
    const e = snap.extra;
    const spent = e?.spentMinor ?? 0;
    const limit = e?.limitMinor ?? 0;
    const currency = e?.currency ?? snap.creditCurrency;
    const fraction = limit > 0 ? spent / limit : 0;
    const resetsAt = date(e?.resetsAt);
    return {
      bar: showExtraBar(snap) ? { value: Math.min(fraction, 1), band: band(fraction) } : null,
      line: showExtraLine(snap) ? extraUsageLine(spent, limit, currency) : null,
      reset: resetsAt ? shortReset(resetsAt) : null,
      free: showFreeCredits(snap) ? `${moneyMinor(snap.freeCreditsMinor, snap.creditCurrency)} free credits left` : null,
    };
  });

  let resets = $derived.by(() => {
    if (!snap || !showResets(snap)) return null;
    return {
      title: resetRowTitle(totalResets(snap)),
      detail: resetsExpiryText(snap.limitResets, style, now),
      help: resetsHelp(snap.limitResets),
    };
  });

  let staleText = $derived.by(() => {
    if (!showStale(app)) return null;
    const last = date(app.fetch.lastSuccess);
    return last ? `Showing data from ${relativeTime(last, now)}` : null;
  });
</script>

<div class="usage" data-stagger>
  {#if app.fetch.error}
    <p class="error caption" role="alert">{app.fetch.error}</p>
  {/if}
  {#if app.fetch.info}
    <p class="caption">{app.fetch.info}</p>
  {/if}

  {#if app.auth === "noCookie"}
    <p class="sub muted">👋 Welcome! Set your session cookie below to get started.</p>
  {/if}
  {#if showFetching(app)}
    <p class="sub muted" role="status">Fetching your usage…</p>
  {/if}

  {#if snap}
    {#if staleText}
      <p class="small">{staleText}</p>
    {/if}

    {#if rows.length > 0}
      <div class="card group" data-group="limits">
        {#each rows as row (row.id)}
          <div class="row" data-row={row.id}>
            <div class="head">
              <span class="title">{row.title}</span>
              <span class="value">{row.caption}</span>
            </div>
            <UsageBar value={row.value} band={row.band} pace={row.pace} label={row.title} />
            {#if row.reset}
              <span class="small reset" title={row.resetHelp}>{row.reset}</span>
            {/if}
          </div>
        {/each}

        {#if showSparkline(app)}
          <div class="spark-wrap"><Sparkline history={app.history} /></div>
        {/if}
      </div>
    {/if}

    {#if extra || resets || showNoExtraUsage(snap)}
      <div class="card group" data-group="extra">
        {#if extra}
          <div class="row" data-row="extraUsage">
            <div class="head">
              <span class="title">Extra usage</span>
              <button class="link manage" type="button" onclick={() => void ipc.openUrl(MANAGE_URL)}>Manage →</button>
            </div>
            {#if extra.bar}
              <UsageBar value={extra.bar.value} band={extra.bar.band} label="Extra usage" />
            {/if}
            {#if extra.line}
              <div class="head caption">
                <span>{extra.line}</span>
                {#if extra.reset}<span>{extra.reset}</span>{/if}
              </div>
            {/if}
            {#if extra.free}
              <span class="small">{extra.free}</span>
            {/if}
          </div>
        {/if}

        {#if resets}
          {#if extra}<hr class="divider" />{/if}
          <div class="head caption" data-row="resets" title={resets.help}>
            <span>{resets.title}</span>
            {#if resets.detail}<span class="detail">{resets.detail}</span>{/if}
          </div>
        {:else if showNoExtraUsage(snap)}
          <p class="small dim" data-row="noExtraUsage">No extra usage</p>
        {/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .usage {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  p { margin: 0; }
  .group {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .row {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
  }
  .title { font-size: var(--fs-body); font-weight: 600; }
  .value {
    font-size: var(--fs-caption);
    font-weight: 600;
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .reset { font-variant-numeric: tabular-nums; }
  .detail { color: var(--text-3); white-space: nowrap; }
  .spark-wrap { padding-top: 2px; }
  .sub { font-size: var(--fs-body); }
  .muted { color: var(--text-2); }
  .error { color: var(--error-text); }
  .manage { font-weight: 600; }
  .dim { opacity: 0.6; }
</style>
