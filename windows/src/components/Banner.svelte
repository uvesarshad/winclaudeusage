<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0).
  // Message / update banner card (macOS ClaudeUsageBar.swift ~1845-1920, buttons ~2745-2764).
  // Windows addition: an "Install update" button with progress and error for update banners.
  import type { BannerButton, BannerView, UpdateInstallView } from "../lib/types";
  interface Props { banner: BannerView; install: UpdateInstallView }
  let { banner, install }: Props = $props();

  import * as ipc from "../lib/ipc";

  const isUpdate = $derived(banner.kind === "update");
  const installing = $derived(isUpdate && install.installing);
  const percent = $derived(
    install.progress === null ? null : Math.round(Math.min(1, Math.max(0, install.progress)) * 100),
  );

  function press(btn: BannerButton) {
    if (btn.url) void ipc.openUrl(btn.url);
    if (btn.action === "dismiss") void ipc.dismissBanner();
    if (btn.action === "install") void ipc.installUpdate();
  }
</script>

<div class="banner" data-kind={banner.kind}>
  <div class="head">
    {#if banner.kind === "update"}
      <span class="caption strong"><span aria-hidden="true">⬆️</span> Version {banner.version} available</span>
    {:else if banner.heading}
      <span class="caption strong">{banner.heading}</span>
    {/if}
    <button
      type="button"
      class="close"
      aria-label="Dismiss"
      disabled={installing}
      onclick={() => void ipc.dismissBanner()}
    >✕</button>
  </div>

  {#if banner.title}<div class="caption title">{banner.title}</div>{/if}
  {#if banner.body}<p class="small body">{banner.body}</p>{/if}

  {#if installing}
    <div class="install">
      <span class="small">Installing…{percent === null ? "" : ` ${percent}%`}</span>
      <div
        class="track"
        role="progressbar"
        aria-label="Installing update"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent ?? undefined}
      >
        {#if percent === null}
          <div class="fill indeterminate"></div>
        {:else}
          <div class="fill" style:width={`${percent}%`}></div>
        {/if}
      </div>
    </div>
  {/if}

  {#if isUpdate && install.error}
    <p class="error" role="alert">{install.error}</p>
  {/if}

  {#if (isUpdate && install.canInstall) || banner.buttons.length > 0}
    <div class="buttons">
      {#if isUpdate && install.canInstall}
        <button type="button" class="btn primary" disabled={installing} onclick={() => void ipc.installUpdate()}>
          Install update
        </button>
      {/if}
      {#each banner.buttons as btn, i (i)}
        <button
          type="button"
          class="btn"
          class:primary={btn.style === "primary"}
          disabled={installing}
          onclick={() => press(btn)}
        >{btn.label}</button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .banner {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    background: var(--accent-soft);
    border-radius: var(--radius);
  }
  .head { display: flex; align-items: center; gap: 6px; }
  .strong { font-weight: 600; color: var(--text); }
  .close {
    margin-left: auto;
    border: none;
    background: none;
    padding: 0 2px;
    font-size: 9px;
    font-weight: 600;
    color: var(--text-2);
    line-height: 16px;
  }
  .close:hover:not(:disabled) { color: var(--text); }
  .close:disabled { opacity: 0.5; }
  .title { color: var(--text); overflow-wrap: anywhere; }
  .body { margin: 0; overflow-wrap: anywhere; white-space: pre-line; user-select: text; }
  .buttons { display: flex; flex-wrap: wrap; gap: 6px; }

  .install { display: flex; flex-direction: column; gap: 4px; }
  .track { height: 3px; border-radius: 2px; background: var(--track); overflow: hidden; position: relative; }
  .fill { height: 100%; background: var(--accent); border-radius: 2px; transition: width 0.2s ease-out; }
  .fill.indeterminate { position: absolute; width: 35%; animation: slide 1.2s ease-in-out infinite; }
  @keyframes slide {
    from { left: -35%; }
    to { left: 100%; }
  }
  @media (prefers-reduced-motion: reduce) {
    .fill { transition: none; }
    .fill.indeterminate { animation: none; left: 0; width: 100%; opacity: 0.5; }
  }

  .error { margin: 0; font-size: var(--fs-small); color: var(--error-text); overflow-wrap: anywhere; }
</style>
