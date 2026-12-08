<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0). Implementation: wave 2.
  import type { BannerView, UpdateInstallView } from "../lib/types";
  interface Props { banner: BannerView; install: UpdateInstallView }
  let { banner, install }: Props = $props();
</script>

<div class="todo" data-component="Banner"></div>
