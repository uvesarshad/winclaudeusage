<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0). Implementation: wave 2.
  import type { AppState } from "../lib/types";
  interface Props { app: AppState; open: boolean }
  let { app, open = $bindable(false) }: Props = $props();
</script>

<div class="todo" data-component="SettingsPanel"></div>
