<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0).
  // E2: a tiny inline SVG of recent usage (no chart library). Draws the session
  // percent when the latest point has one, else the weekly percent, across the
  // stored window (Rust keeps 7 days). The y axis is fixed at 0-100% so low usage
  // reads as low rather than being stretched to fill the box. Renders nothing
  // with fewer than two points.
  import type { HistoryPoint } from "../lib/types";
  import { sparklinePoints, sparklineSeries } from "../lib/visibility";
  interface Props { history: HistoryPoint[] }
  let { history }: Props = $props();

  const W = 100;
  const H = 28;

  let points = $derived(sparklinePoints(history));
  let series = $derived(sparklineSeries(history));
  let seriesName = $derived(series === "session" ? "Session" : "Weekly");

  let geometry = $derived.by(() => {
    if (points.length < 2) return null;
    const t0 = points[0].t;
    const span = Math.max(1, points[points.length - 1].t - t0);
    const y = (v: number) => H - (Math.max(0, Math.min(100, v)) / 100) * H;
    const coords = points.map((p) => `${(((p.t - t0) / span) * W).toFixed(2)},${y(p.v).toFixed(2)}`);
    const line = `M${coords.join(" L")}`;
    return { line, area: `${line} L${W},${H} L0,${H} Z`, span };
  });

  let stats = $derived.by(() => {
    if (points.length < 2) return null;
    const vs = points.map((p) => p.v);
    return { min: Math.min(...vs), max: Math.max(...vs), latest: vs[vs.length - 1] };
  });

  function spanText(ms: number): string {
    const mins = Math.round(ms / 60_000);
    if (mins < 60) return `${Math.max(1, mins)} min`;
    const hours = Math.round(mins / 60);
    if (hours < 48) return `${hours} hour${hours === 1 ? "" : "s"}`;
    const days = Math.round(hours / 24);
    return `${days} days`;
  }

  let caption = $derived(geometry ? `${seriesName} usage, last ${spanText(geometry.span)}` : "");
  let range = $derived(stats ? (stats.min === stats.max ? `${stats.max}%` : `${stats.min}–${stats.max}%`) : "");
  let summary = $derived(
    stats ? `${caption}: low ${stats.min}%, high ${stats.max}%, latest ${stats.latest}%` : "",
  );
</script>

{#if geometry && stats}
  <figure class="spark">
    <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" role="img" aria-label={summary}>
      <path class="area" d={geometry.area} />
      <path class="line" d={geometry.line} />
    </svg>
    <figcaption class="small" aria-hidden="true">
      <span>{caption}</span>
      <span>{range}</span>
    </figcaption>
  </figure>
{/if}

<style>
  .spark {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  svg {
    display: block;
    width: 100%;
    height: 28px;
    overflow: visible;
    border-bottom: 1px solid var(--border);
  }
  .line {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.5;
    stroke-linejoin: round;
    stroke-linecap: round;
    vector-effect: non-scaling-stroke;
  }
  .area {
    fill: var(--accent-soft);
    stroke: none;
  }
  figcaption {
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }
</style>
