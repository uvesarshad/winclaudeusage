<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0).
  // Port of macOS UsageBar + PaceTooltip (app/ClaudeUsageBar.swift 83-161): a 6 px
  // rounded track, a band-coloured fill and an optional neutral pace tick. Hovering
  // anywhere on the bar (a 1.5 px tick is nothing to aim at) shows the pace bubble,
  // anchored to the bar's left edge rather than the tick so it never runs off the
  // right of the 360 px flyout.
  import type { Band, PaceMarker } from "../lib/format";
  interface Props { value: number; band: Band; pace?: PaceMarker | null; label?: string }
  let { value, band, pace = null, label = "" }: Props = $props();

  const clamp = (x: number) => Math.max(0, Math.min(1, Number.isFinite(x) ? x : 0));

  let hovering = $state(false);
  let fill = $derived(clamp(value));
  let pct = $derived(Math.round(fill * 100));
  let valueText = $derived(pace ? `${pct}%. ${pace.tooltip}` : `${pct}%`);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="bar"
  onmouseenter={() => (hovering = true)}
  onmouseleave={() => (hovering = false)}
>
  <div
    class="track"
    role="progressbar"
    aria-label={label || undefined}
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={pct}
    aria-valuetext={valueText}
  >
    <div class="fill" style:width="{fill * 100}%" style:background="var(--{band})"></div>
    {#if pace}
      <div class="tick" data-testid="pace-tick" style:left="calc({clamp(pace.expected) * 100}% - 0.75px)"></div>
    {/if}
  </div>
  {#if pace && hovering}
    <div class="tooltip" role="tooltip">{pace.tooltip}</div>
  {/if}
</div>

<style>
  .bar {
    position: relative;
    /* Taller hover target than the 8 px track without changing layout. */
    padding: 4px 0;
    margin: -4px 0;
  }
  .track {
    position: relative;
    height: 8px;
    border-radius: 4px;
    background: var(--track);
    /* Clips the fill and trims a tick near either end against the rounded cap. */
    overflow: hidden;
  }
  .fill {
    height: 100%;
    border-radius: 4px;
    /* New data slides the fill rather than jumping. */
    transition: width 500ms var(--ease-out), background-color 300ms ease-out;
  }
  .tick { transition: left 500ms var(--ease-out); }
  .tooltip { animation: tip 120ms ease-out; }
  @keyframes tip { from { opacity: 0; transform: translateY(2px); } }
  @media (prefers-reduced-motion: reduce) {
    .fill, .tick { transition: none; }
    .tooltip { animation: none; }
  }
  /* High contrast: system colours, so the fill can't vanish into the track. */
  :global(:root[data-hc="1"]) .fill { background: Highlight !important; }
  .tick {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1.5px;
    background: var(--text);
    opacity: 0.7;
  }
  .tooltip {
    position: absolute;
    left: 0;
    bottom: calc(100% + 2px);
    z-index: 10;
    white-space: nowrap;
    pointer-events: none;
    font-size: var(--fs-small);
    color: var(--text);
    background: var(--tooltip-bg);
    border: 1px solid var(--border);
    border-radius: 5px;
    padding: 4px 7px;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.28);
  }
</style>
