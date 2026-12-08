<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0). Implementation: wave 2.
  import type { AppState } from "../lib/types";
  interface Props { app: AppState; now: Date }
  let { app, now }: Props = $props();
</script>

<div class="todo" data-component="UpdatedRow"></div>
