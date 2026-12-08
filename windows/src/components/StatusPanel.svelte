<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0).
  // Anthropic status row + expandable details (macOS ClaudeUsageBar.swift ~2144-2271).
  // Rust already filters `incidents` / `affected` to tracked services and computes hasIssue.
  import type { StatusView } from "../lib/types";
  interface Props { status: StatusView; now: Date; detailsOpen: boolean }
  let { status, now, detailsOpen = $bindable(false) }: Props = $props();

  import * as ipc from "../lib/ipc";
  import {
    badgeColor, componentLabel, date, relativeTime, shortName, statusColor, statusContextLine, statusHeadline,
  } from "../lib/format";

  const STATUS_PAGE = "https://status.claude.com";
  const panelId = $props.id();

  const headline = $derived(statusHeadline(status));
  const context = $derived(statusContextLine(status, now));
  const lastCheck = $derived(date(status.lastUpdated));
  const expanded = $derived(status.hasIssue && detailsOpen);

  function updatedText(iso: string | null): string | null {
    const d = date(iso);
    return d ? `Updated ${relativeTime(d, now)}` : null;
  }
</script>

<div class="status card">
  <div class="row">
    <span
      class="dot"
      class:pulse={status.hasIssue}
      style:background={`var(--${statusColor(status.effectiveIndicator)})`}
      data-color={statusColor(status.effectiveIndicator)}
      aria-hidden="true"
    ></span>
    <div class="text">
      <div class="caption headline">{headline}</div>
      {#if context}<div class="context">{context}</div>{/if}
    </div>
    {#if status.hasIssue}
      <button
        type="button"
        class="toggle"
        aria-expanded={detailsOpen}
        aria-controls={`${panelId}-details`}
        onclick={() => (detailsOpen = !detailsOpen)}
      >{detailsOpen ? "Hide ▴" : "Details ▾"}</button>
    {/if}
  </div>

  {#if expanded}
    <div class="details reveal" id={`${panelId}-details`}>
      {#each status.incidents as incident (incident.id)}
        {@const badge = badgeColor(incident.status)}
        {@const updated = updatedText(incident.updatedAt)}
        <div class="incident">
          <div class="name">{incident.name}</div>
          <div class="meta">
            <span
              class="badge"
              class:faded={incident.status === "investigating"}
              style:background={`var(--${badge})`}
              data-color={badge}
            >{incident.status.toUpperCase()}</span>
            {#if updated}<span class="small">{updated}</span>{/if}
          </div>
          {#if incident.latestUpdate}<p class="body">{incident.latestUpdate}</p>{/if}
        </div>
      {/each}

      {#if status.incidents.length === 0 && status.affected.length > 0}
        <div class="affected">
          <div class="small heading">Affected services</div>
          <ul>
            {#each status.affected as c (c.id)}
              <li>
                <span class="mini-dot" aria-hidden="true"></span>
                <span class="cname">{shortName(c.name)}</span>
                <span class="small clabel">{componentLabel(c.status)}</span>
              </li>
            {/each}
          </ul>
        </div>
      {/if}

      <hr class="divider" />

      <div class="footer">
        {#if lastCheck}<span class="small">Checked {relativeTime(lastCheck, now)}</span>{/if}
        <button type="button" class="link open" onclick={() => ipc.openUrl(STATUS_PAGE)}>Open status page →</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .status { display: flex; flex-direction: column; gap: 8px; }
  .row { display: flex; align-items: flex-start; gap: 8px; }
  .dot { width: 8px; height: 8px; border-radius: 50%; flex: none; margin-top: 5px; }
  .text { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .headline { overflow-wrap: anywhere; }
  /* A soft ring that breathes while a tracked service has an issue. */
  .dot.pulse { position: relative; }
  .dot.pulse::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: 50%;
    background: inherit;
    animation: ring 2s var(--ease-out) infinite;
  }
  @keyframes ring {
    from { transform: scale(1); opacity: 0.6; }
    to { transform: scale(2.6); opacity: 0; }
  }
  @media (prefers-reduced-motion: reduce) { .dot.pulse::after { animation: none; } }
  .context { font-size: var(--fs-small); color: var(--text-3); line-height: 1.4; overflow-wrap: anywhere; }
  .toggle {
    flex: none;
    border: none;
    background: none;
    padding: 0 2px;
    color: var(--accent);
    font-size: var(--fs-small);
  }
  .toggle:hover { text-decoration: underline; }

  .details {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 10px;
    background: var(--warn-soft);
    border-radius: var(--radius);
  }
  .incident { display: flex; flex-direction: column; gap: 6px; }
  .name { font-size: 12px; font-weight: 600; overflow-wrap: anywhere; }
  .meta { display: flex; align-items: center; gap: 8px; }
  .badge {
    font-size: 9px;
    font-weight: 700;
    color: #fff;
    padding: 2px 6px;
    border-radius: 3px;
    letter-spacing: 0.02em;
  }
  .badge.faded { opacity: 0.8; }
  .body { margin: 2px 0 0; font-size: var(--fs-caption); color: var(--text); overflow-wrap: anywhere; user-select: text; }

  .affected { display: flex; flex-direction: column; gap: 4px; }
  .heading { font-weight: 600; color: var(--text-2); }
  .affected ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .affected li { display: flex; align-items: center; gap: 6px; font-size: var(--fs-small); }
  .mini-dot { width: 5px; height: 5px; border-radius: 50%; background: var(--orange); flex: none; }
  .cname { flex: 1; min-width: 0; }
  .clabel { margin-left: auto; text-align: right; }

  .footer { display: flex; align-items: center; gap: 8px; }
  .open { margin-left: auto; font-size: var(--fs-small); }
</style>
