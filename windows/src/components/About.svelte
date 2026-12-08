<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0). Implementation: wave 2.
  interface Props { version: string }
  let { version }: Props = $props();
</script>

<div class="todo" data-component="About"></div>
