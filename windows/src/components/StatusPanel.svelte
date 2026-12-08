<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0). Implementation: wave 2.
  import type { StatusView } from "../lib/types";
  interface Props { status: StatusView; now: Date; detailsOpen: boolean }
  let { status, now, detailsOpen = $bindable(false) }: Props = $props();
</script>

<div class="todo" data-component="StatusPanel"></div>
