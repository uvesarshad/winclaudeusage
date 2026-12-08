<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0). Implementation: wave 3.
  import type { HistoryPoint } from "../lib/types";
  interface Props { history: HistoryPoint[] }
  let { history }: Props = $props();
</script>

<div class="todo" data-component="Sparkline"></div>
