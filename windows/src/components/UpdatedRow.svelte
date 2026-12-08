<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0).
  // Port of the macOS "Last updated: … / Refresh" row (app/ClaudeUsageBar.swift
  // 2273-2289). Refresh asks Rust to refetch usage, status and the feed together.
  // `now` is part of the contract; the clock text is absolute, so nothing here
  // depends on it today.
  import type { AppState } from "../lib/types";
  import * as ipc from "../lib/ipc";
  import { date, formatTime } from "../lib/format";
  interface Props { app: AppState; now: Date }
  let { app }: Props = $props();

  let last = $derived(date(app.fetch.lastSuccess));
  let loading = $derived(app.fetch.loading);

  function onRefresh() {
    // The button stays mounted while loading so keyboard focus isn't lost.
    if (!loading) void ipc.refresh();
  }
</script>

<div class="updated small">
  <span>{last ? `Last updated: ${formatTime(last)}` : "Not updated yet"}</span>
  <button class="link" type="button" aria-disabled={loading} aria-busy={loading} onclick={onRefresh}>
    {#if loading}
      <span class="busy"><span class="spinner" aria-hidden="true"></span>Refreshing…</span>
    {:else}
      Refresh
    {/if}
  </button>
</div>

<style>
  .updated {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 18px;
    padding: 0 2px;
  }
  .updated .link { font-size: var(--fs-caption); font-weight: 600; }
  button[aria-disabled="true"] {
    color: var(--text-3);
    text-decoration: none;
  }
  .busy {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .spinner {
    width: 10px;
    height: 10px;
    border: 1.5px solid var(--track);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) {
    .spinner { animation-duration: 2.4s; }
  }
</style>
