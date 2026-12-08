<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0). Implementation: wave 2.
  // First-run hint: Windows hides new tray icons in the overflow; show how to pin it.
  import * as ipc from "../lib/ipc";
  interface Props {}
  let {  }: Props = $props();
</script>

<div class="card tip" role="note" aria-label="Tip: pin the tray icon">
  <svg class="hint" viewBox="0 0 120 64" width="96" height="51" aria-hidden="true" focusable="false">
    <!-- overflow pop-up holding the app icon -->
    <rect x="58" y="4" width="34" height="22" rx="3" class="pop" />
    <rect x="66" y="9" width="12" height="12" rx="2" class="icon ghost" />
    <!-- drag path from the pop-up down to the taskbar -->
    <path d="M72 23 C 66 34, 50 38, 44 44" class="drag" />
    <!-- taskbar -->
    <rect x="2" y="42" width="116" height="20" rx="3" class="bar" />
    <!-- dropped icon -->
    <rect x="38" y="46" width="12" height="12" rx="2" class="icon" />
    <!-- ^ overflow arrow -->
    <path d="M70 55 L74 50 L78 55" class="caret" />
    <!-- clock -->
    <rect x="88" y="47" width="24" height="3" rx="1.5" class="clock" />
    <rect x="92" y="53" width="16" height="3" rx="1.5" class="clock" />
  </svg>
  <div class="body">
    <p class="caption text">Keep usage in view: click the ^ arrow by the clock, then drag the ClaudeUsageBar icon onto the taskbar.</p>
    <button type="button" class="btn" onclick={() => ipc.dismissPinTip()}>Got it</button>
  </div>
</div>

<style>
  .tip { display: flex; gap: 10px; align-items: center; }
  .hint { flex: none; }
  .body { display: flex; flex-direction: column; align-items: flex-start; gap: 8px; }
  .text { margin: 0; }
  .bar { fill: var(--surface-strong); stroke: var(--border); }
  .pop { fill: var(--surface-strong); stroke: var(--text-3); stroke-width: 0.8; }
  .icon { fill: var(--accent); }
  .ghost { opacity: 0.35; }
  .drag { fill: none; stroke: var(--accent); stroke-width: 1.4; stroke-dasharray: 3 2; }
  .caret { fill: none; stroke: var(--text); stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }
  .clock { fill: var(--text-3); }
</style>
