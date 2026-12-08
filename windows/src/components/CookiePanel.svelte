<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0). Implementation: wave 2.
  // Session-cookie entry (macOS ClaudeUsageBar.swift 2291-2376, donate link dropped).
  // App owns `open` (auto-opens on first run / expiry); this panel only toggles it.
  import type { AppState } from "../lib/types";
  import * as ipc from "../lib/ipc";
  interface Props { app: AppState; open: boolean }
  let { app, open = $bindable(false) }: Props = $props();

  const TUTORIAL_URL = "https://github.com/Artzainnn/ClaudeUsageBar/blob/main/setup-guide.png";
  const USAGE_URL = "https://claude.ai/settings/usage";
  const panelId = "cookie-panel-body";

  let text = $state("");
  let saving = $state(false);
  // Local feedback for things Rust never sees (empty field, rejected command).
  let localError = $state<string | null>(null);

  const toggleLabel = $derived(open ? "Hide Cookie" : app.cookie.present ? "Update Session Cookie" : "Set Session Cookie");
  // Never put the masked value into the field itself: it would be saved back as a cookie.
  const placeholder = $derived(app.cookie.present && app.cookie.masked ? `Saved: ${app.cookie.masked}` : "Paste cookie here...");
  // "not set" / "expired" already head the flyout (and expiry has its own callout
  // in this panel), so don't repeat them under the paste box.
  const redundant = (e: string | null) =>
    !!e && (e === "Session cookie not set" || e.startsWith("Cookie expired"));
  const errorLine = $derived(localError ?? (redundant(app.fetch.error) ? null : app.fetch.error));
  const infoLine = $derived(errorLine ? null : app.fetch.info);

  async function save() {
    const cookie = text.trim();
    if (!cookie) { localError = "Cookie field is empty!"; return; }
    if (saving) return;
    saving = true;
    localError = null;
    try {
      await ipc.saveCookie(cookie);
      text = "";
    } catch (e) {
      localError = typeof e === "string" ? e : e instanceof Error ? e.message : "Could not save the cookie.";
    } finally {
      saving = false;
    }
  }

  async function clear() {
    localError = null;
    text = "";
    try { await ipc.clearCookie(); } catch (e) {
      localError = typeof e === "string" ? e : "Could not clear the cookie.";
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); void save(); }
  }
</script>

<div class="cookie">
  <button type="button" class="navrow" aria-expanded={open} aria-controls={panelId} onclick={() => (open = !open)}>
    <span>{toggleLabel}</span>
    <svg class="chev" viewBox="0 0 10 6" width="10" height="6" aria-hidden="true" focusable="false"><path d="M1 1 L5 5 L9 1" /></svg>
  </button>

  {#if open}
    <div class="card panel" id={panelId}>
      {#if app.auth === "expired"}
        <p class="expired" role="status">Your cookie has expired. Paste a fresh one to resume updates.</p>
      {/if}

      <div class="head">
        <span class="caption title">How to get your session cookie:</span>
        <button type="button" class="link inline" onclick={() => ipc.openUrl(TUTORIAL_URL)}>View tutorial →</button>
      </div>

      <ol class="steps small">
        <li>1. Open Settings &gt; Usage on <button type="button" class="link inline" onclick={() => ipc.openUrl(USAGE_URL)}>claude.ai</button></li>
        <li>2. Press F12 (or Ctrl+Shift+I)</li>
        <li>3. Go to the Network tab</li>
        <li>4. Refresh the page, click the 'usage' request</li>
        <li>5. Find 'Cookie' under Request Headers</li>
        <li>6. Copy the full cookie value (starts with anthropic-device-id=...)</li>
      </ol>

      <label class="small" for="cookie-input">Paste full cookie string:</label>
      <textarea
        id="cookie-input"
        bind:value={text}
        {placeholder}
        spellcheck="false"
        autocomplete="off"
        autocapitalize="off"
        onkeydown={onKey}
        oninput={() => (localError = null)}
      ></textarea>

      <div class="buttons">
        <button type="button" class="btn primary" disabled={saving} onclick={save}>Save &amp; Fetch</button>
        {#if app.cookie.present}
          <button type="button" class="btn" onclick={clear}>Clear</button>
        {/if}
      </div>

      {#if errorLine}
        <p class="result error" role="alert">{errorLine}</p>
      {:else if infoLine}
        <p class="result info" role="status">{infoLine}</p>
      {/if}

      <div class="signin">
        <button type="button" class="link" onclick={() => ipc.startSignIn()}>Or sign in to claude.ai in a window →</button>
        <p class="small note">Email sign-in works; Google sign-in may be blocked in embedded windows.</p>
      </div>
    </div>
  {/if}
</div>

<style>
  .cookie { display: flex; flex-direction: column; gap: 6px; }
  .panel { display: flex; flex-direction: column; gap: 8px; width: 100%; }
  .expired {
    margin: 0;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: var(--warn-soft);
    color: var(--error-text);
    font-size: var(--fs-caption);
    font-weight: 600;
  }
  .head { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; }
  .title { font-weight: 600; color: var(--text); }
  .inline { font-size: inherit; }
  .steps { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  textarea { width: 100%; height: 60px; resize: none; margin-top: -4px; }
  .buttons { display: flex; gap: 8px; }
  .result { margin: 0; font-size: var(--fs-caption); word-break: break-word; }
  .result.info { color: var(--text-2); }
  .result.error { color: var(--error-text); }
  .signin { display: flex; flex-direction: column; gap: 2px; }
  .note { margin: 0; }
</style>
