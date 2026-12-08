<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0). Implementation: wave 3.
  import type { AccountView } from "../lib/types";
  interface Props { accounts: AccountView[] }
  let { accounts }: Props = $props();
</script>

<div class="todo" data-component="AccountMenu"></div>
