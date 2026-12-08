<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0). Implementation: wave 2.
  // Credit line for the original macOS app. Deliberately no donate link (personal fork).
  import * as ipc from "../lib/ipc";
  interface Props { version: string }
  let { version }: Props = $props();

  const REPO_URL = "https://github.com/Artzainnn/ClaudeUsageBar";
  const LICENSE_URL = "https://github.com/Artzainnn/ClaudeUsageBar/blob/main/LICENSE";
</script>

<p class="small about">
  ClaudeUsageBar for Windows {version} · Windows port of
  <button type="button" class="link inline" onclick={() => ipc.openUrl(REPO_URL)}>ClaudeUsageBar by Artzainnn</button>
  · <button type="button" class="link inline" onclick={() => ipc.openUrl(LICENSE_URL)}>MIT licence</button>
</p>

<style>
  .about { margin: 0; line-height: 1.5; text-align: center; padding: 2px 8px 0; }
  .inline { font-size: inherit; }
</style>
