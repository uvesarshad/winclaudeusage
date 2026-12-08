<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0). Implementation: wave 2.
  import type { Band, PaceMarker } from "../lib/format";
  interface Props { value: number; band: Band; pace?: PaceMarker | null; label?: string }
  let { value, band, pace = null, label = "" }: Props = $props();
</script>

<div class="todo" data-component="UsageBar"></div>
