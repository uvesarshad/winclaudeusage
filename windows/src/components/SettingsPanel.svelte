<script lang="ts">
  // Settings (macOS ClaudeUsageBar.swift "Settings Section" + ChoicePills).
  // Renders AppState only; every change goes through ipc and Rust pushes the new
  // state back. Inputs are controlled: a click reverts the DOM to the current
  // state and the pushed state flips it, so a refused change (e.g. autostart the
  // OS rejected) never leaves a control showing something that isn't true.
  // Appearance stays last: App scrolls to the end of this panel when it opens.
  import { tick } from "svelte";
  import type { AppState, Appearance, ResetTimeStyle, SettingsPatch } from "../lib/types";
  import * as ipc from "../lib/ipc";
  import { display, fromKeyboardEvent, hasRequiredModifier } from "../lib/shortcut";

  // FROZEN PROPS CONTRACT (wave 0).
  interface Props { app: AppState; open: boolean }
  let { app, open = $bindable(false) }: Props = $props();

  const settings = $derived(app.settings);
  const thresholds = $derived([...settings.alertThresholds].sort((a, b) => a - b));

  let saveError = $state<string | null>(null);
  let capturing = $state(false);
  let captureHint = $state<string | null>(null);
  let newThreshold = $state("");
  let thresholdError = $state<string | null>(null);
  let changeButton: HTMLButtonElement | undefined = $state();
  let captureBox: HTMLElement | undefined = $state();

  async function send(patch: SettingsPatch) {
    try {
      await ipc.setSetting(patch);
      saveError = null;
    } catch (err) {
      saveError = typeof err === "string" ? err : "Couldn't save that setting.";
    }
  }

  /** Controlled checkbox: undo the native toggle, ask Rust, let state decide. */
  function toggle(e: Event, current: boolean, patch: (v: boolean) => SettingsPatch) {
    (e.currentTarget as HTMLInputElement).checked = current;
    void send(patch(!current));
  }

  function toggleComponent(e: Event, id: string, current: boolean) {
    (e.currentTarget as HTMLInputElement).checked = current;
    ipc.toggleComponent(id).catch(() => (saveError = "Couldn't update tracked services."));
  }

  // "25%, 50%, 75% and 90%"
  function joinPercents(list: number[]): string {
    const p = list.map((n) => `${n}%`);
    if (p.length <= 1) return p.join("");
    return `${p.slice(0, -1).join(", ")} and ${p[p.length - 1]}`;
  }

  // ---- thresholds (E3)
  function removeThreshold(n: number) {
    void send({ alertThresholds: thresholds.filter((t) => t !== n) });
  }

  function addThreshold() {
    const text = newThreshold.trim();
    const n = Number(text);
    if (!text || !Number.isInteger(n) || n < 1 || n > 100) {
      thresholdError = "Enter a whole number from 1 to 100.";
      return;
    }
    thresholdError = null;
    newThreshold = "";
    if (thresholds.includes(n)) return;
    void send({ alertThresholds: [...thresholds, n].sort((a, b) => a - b) });
  }

  // ---- shortcut capture
  async function startCapture() {
    captureHint = null;
    capturing = true;
    await tick();
    captureBox?.focus();
  }

  async function stopCapture() {
    capturing = false;
    captureHint = null;
    await tick();
    changeButton?.focus();
  }

  function onCaptureKey(e: KeyboardEvent) {
    const bare = !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey;
    if (e.key === "Tab" && bare) return; // keep Tab for moving focus
    // Swallow everything else so App's Esc-to-close and other handlers stay quiet.
    e.preventDefault();
    e.stopPropagation();
    e.stopImmediatePropagation();
    if (e.repeat) return;
    if ((e.key === "Escape" || e.code === "Escape") && bare) {
      void stopCapture();
      return;
    }
    const accel = fromKeyboardEvent(e);
    if (!accel) return; // modifier-only or unsupported key: keep listening
    if (!hasRequiredModifier(accel)) {
      captureHint = "Use at least Ctrl, Alt or Win with a key.";
      return;
    }
    void send({ shortcut: accel });
    void stopCapture();
  }

  // Window capture phase runs before App's window keydown listener.
  $effect(() => {
    if (!capturing) return;
    window.addEventListener("keydown", onCaptureKey, true);
    return () => window.removeEventListener("keydown", onCaptureKey, true);
  });

  // Closing the panel ends any capture in progress.
  $effect(() => {
    if (!open) capturing = false;
  });

  // ---- choice pills
  interface Choice { label: string; value: string }
  const resetChoices: Choice[] = [
    { label: "Time left", value: "countdown" },
    { label: "Date", value: "date" },
  ];
  const appearanceChoices: Choice[] = [
    { label: "System", value: "system" },
    { label: "Dark", value: "dark" },
    { label: "Light", value: "light" },
  ];

  function pillKey(e: KeyboardEvent, options: Choice[], value: string, select: (v: string) => void) {
    const i = Math.max(0, options.findIndex((o) => o.value === value));
    let next = i;
    if (e.key === "ArrowRight" || e.key === "ArrowDown") next = (i + 1) % options.length;
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp") next = (i - 1 + options.length) % options.length;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = options.length - 1;
    else return;
    e.preventDefault();
    const group = (e.currentTarget as HTMLElement).parentElement;
    (group?.children[next] as HTMLElement | undefined)?.focus();
    if (next !== i) select(options[next].value);
  }

  function choose(value: string, current: string, select: (v: string) => void) {
    if (value !== current) select(value);
  }
</script>

{#snippet pills(labelId: string, options: Choice[], value: string, select: (v: string) => void)}
  <div class="pills" role="radiogroup" aria-labelledby={labelId}>
    {#each options as o (o.value)}
      {@const selected = o.value === value}
      <button
        type="button"
        role="radio"
        class="pill"
        class:selected
        aria-checked={selected}
        tabindex={selected ? 0 : -1}
        onclick={() => choose(o.value, value, select)}
        onkeydown={(e) => pillKey(e, options, value, select)}
      >{o.label}</button>
    {/each}
  </div>
{/snippet}

{#snippet check(id: string, label: string, caption: string | null, checked: boolean, onchange: (e: Event) => void)}
  <!-- Name is the label only; the caption is a description, not part of it. -->
  <div class="check">
    <input {id} type="checkbox" {checked} {onchange} aria-describedby={caption ? `${id}-cap` : undefined} />
    <span class="text">
      <label class="label" for={id}>{label}</label>
      {#if caption}<span class="cap" id="{id}-cap">{caption}</span>{/if}
    </span>
  </div>
{/snippet}

<div class="settings">
  <button
    type="button"
    class="navrow"
    aria-expanded={open}
    aria-controls="settings-card"
    onclick={() => (open = !open)}
  ><span>{open ? "Hide Settings" : "Settings"}</span><svg class="chev" viewBox="0 0 10 6" width="10" height="6" aria-hidden="true" focusable="false"><path d="M1 1 L5 5 L9 1" /></svg></button>

  {#if open}
    <div class="card body" id="settings-card">
      {#if saveError}
        <p class="error" role="alert">{saveError}</p>
      {/if}

      <!-- 1. Start with Windows (real OS state) -->
      {@render check("set-autostart", "Start with Windows", "Launch automatically when you sign in to Windows",
        app.system.autostart, (e) => toggle(e, app.system.autostart, (v) => ({ startWithWindows: v })))}

      <!-- 2. Notifications -->
      <div class="group">
        {@render check("set-usage-alerts", "Enable usage notifications",
          thresholds.length
            ? `Get alerts at ${joinPercents(thresholds)} of your usage limit`
            : "No alert levels set",
          settings.usageAlerts, (e) => toggle(e, settings.usageAlerts, (v) => ({ usageAlerts: v })))}
        {@render check("set-status-alerts", "Enable status notifications",
          "Get alerts when tracked Claude services have an outage",
          settings.statusAlerts, (e) => toggle(e, settings.statusAlerts, (v) => ({ statusAlerts: v })))}

        <!-- 3. E3: editable thresholds -->
        <div class="field">
          <span class="label" id="set-thresholds-label">Alert at</span>
          <ul class="chips" aria-labelledby="set-thresholds-label">
            {#each thresholds as t (t)}
              <li class="chip">
                <span>{t}%</span>
                <button
                  type="button"
                  class="chip-x"
                  aria-label="Remove {t}%"
                  title={thresholds.length <= 1 ? "Keep at least one alert level" : `Remove ${t}%`}
                  disabled={thresholds.length <= 1}
                  onclick={() => removeThreshold(t)}
                >×</button>
              </li>
            {/each}
            <li class="add">
              <input
                type="number"
                min="1"
                max="100"
                step="1"
                placeholder="%"
                aria-label="New alert level (1 to 100 percent)"
                aria-invalid={thresholdError ? true : undefined}
                aria-describedby={thresholdError ? "set-threshold-err" : undefined}
                value={newThreshold}
                oninput={(e) => (newThreshold = e.currentTarget.value)}
                onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); addThreshold(); } }}
              />
              <button type="button" class="btn" onclick={addThreshold}>Add</button>
            </li>
          </ul>
          {#if thresholdError}
            <span class="cap error" id="set-threshold-err">{thresholdError}</span>
          {/if}
        </div>
        {@render check("set-per-limit", "Also alert for weekly Sonnet, weekly Fable and extra usage", null,
          settings.perLimitAlerts, (e) => toggle(e, settings.perLimitAlerts, (v) => ({ perLimitAlerts: v })))}

        <div>
          <button type="button" class="btn" onclick={() => { ipc.testNotification().catch(() => (saveError = "Couldn't send a test notification.")); }}>Test Notification</button>
        </div>
      </div>

      <hr class="divider" />

      <!-- 4. Reset times -->
      <div class="field">
        <span class="label" id="set-reset-label">Reset times</span>
        {@render pills("set-reset-label", resetChoices, settings.resetTimeStyle,
          (v) => void send({ resetTimeStyle: v as ResetTimeStyle }))}
        <span class="cap">Show reset times as time left or as a date</span>
      </div>

      <hr class="divider" />

      <!-- 5. Keyboard shortcut -->
      <div class="field">
        <div class="check">
          <input
            id="set-shortcut"
            type="checkbox"
            role="switch"
            class="switch"
            checked={settings.shortcutEnabled}
            aria-describedby="set-shortcut-cap"
            onchange={(e) => toggle(e, settings.shortcutEnabled, (v) => ({ shortcutEnabled: v }))}
          />
          <span class="text">
            <label class="label" for="set-shortcut">Keyboard shortcut</label>
            <span class="cap" id="set-shortcut-cap">Toggle the flyout from anywhere. Turn off if it clashes with another app.</span>
          </span>
        </div>

        <div class="combo-row">
          {#if capturing}
            <div
              class="capture"
              tabindex="-1"
              role="status"
              aria-live="polite"
              bind:this={captureBox}
            >
              <span>Press the new shortcut… Esc to cancel</span>
              {#if captureHint}<span class="cap error">{captureHint}</span>{/if}
            </div>
            <button type="button" class="btn" onclick={() => void stopCapture()}>Cancel</button>
          {:else}
            <span class="keys" aria-label="Current shortcut {display(settings.shortcut).join(' + ')}">
              {#each display(settings.shortcut) as cap, i (i)}
                {#if i > 0}<span class="plus" aria-hidden="true">+</span>{/if}
                <kbd aria-hidden="true">{cap}</kbd>
              {/each}
            </span>
            <button type="button" class="btn" bind:this={changeButton} onclick={() => void startCapture()}>Change</button>
          {/if}
        </div>

        {#if app.system.hotkeyError}
          <span class="cap error" role="alert">{app.system.hotkeyError}</span>
        {/if}
      </div>

      <hr class="divider" />

      <!-- 6. Tracked services -->
      <div class="field">
        <span class="label strong">Status alerts: services to track</span>
        <span class="cap">Only tick the Claude services you use. Status issues with unticked services won't be shown or trigger alerts.</span>
        {#if app.status}
          <div class="services">
            {#each app.status.components as c (c.id)}
              <label class="check small-check">
                <input type="checkbox" checked={c.tracked} onchange={(e) => toggleComponent(e, c.id, c.tracked)} />
                <span class="cap">{c.name}</span>
              </label>
            {/each}
          </div>
        {:else}
          <span class="cap">Services appear after the first status check.</span>
        {/if}
      </div>

      <hr class="divider" />

      <!-- 7. Pace marker -->
      {@render check("set-pace", "Show pace marker",
        "Mark where usage should be by now, based on how far into the reset window you are",
        settings.paceMarker, (e) => toggle(e, settings.paceMarker, (v) => ({ paceMarker: v })))}

      <hr class="divider" />

      <!-- 8. Appearance (keep last) -->
      <div class="field">
        <span class="label" id="set-appearance-label">Appearance</span>
        {@render pills("set-appearance-label", appearanceChoices, settings.appearance,
          (v) => void send({ appearance: v as Appearance }))}
        <span class="cap">Match Windows, or pick one</span>
      </div>
    </div>
  {/if}
</div>

<style>
  .settings {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .body {
    align-self: stretch;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .group, .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .group { gap: 10px; }

  .label { font-size: var(--fs-caption); color: var(--text); }
  .label.strong { font-weight: 600; }
  .cap { font-size: var(--fs-small); color: var(--text-3); line-height: 1.35; }
  .error { color: var(--error-text); }
  p.error { margin: 0; font-size: var(--fs-small); }

  /* Checkbox rows: control top-aligned with the label, caption below. */
  .check {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .check .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .small-check { align-items: center; gap: 6px; }
  .small-check input { margin: 0; }
  .services { display: flex; flex-direction: column; gap: 4px; }

  /* Fluent-style toggle switch over a native checkbox. */
  .switch {
    appearance: none;
    flex: none;
    width: 32px;
    height: 16px;
    margin: 1px 0 0;
    border-radius: 8px;
    border: 1px solid var(--text-3);
    background: transparent;
    position: relative;
  }
  .switch::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 3px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--text-2);
    transition: left 120ms ease;
  }
  .switch:checked { background: var(--accent); border-color: var(--accent); }
  .switch:checked::after { left: 18px; background: var(--accent-text); }
  @media (prefers-reduced-motion: reduce) {
    .switch::after { transition: none; }
  }

  /* ChoicePills: segmented control, accent fill on the selected pill. */
  .pills {
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border-radius: 7px;
    background: var(--track);
    align-self: flex-start;
  }
  .pill {
    min-width: 64px;
    padding: 3px 8px;
    border: none;
    border-radius: 5px;
    background: transparent;
    font-size: var(--fs-caption);
    color: var(--text-2);
  }
  .pill:hover:not(.selected) { background: var(--control-hover); }
  .pill.selected {
    background: var(--accent);
    color: var(--accent-text);
    font-weight: 600;
  }

  /* Threshold chips */
  .chips {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 1px 2px 1px 8px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--control);
    font-size: var(--fs-caption);
    font-variant-numeric: tabular-nums;
  }
  .chip-x {
    border: none;
    background: none;
    width: 18px;
    height: 18px;
    padding: 0;
    border-radius: 50%;
    line-height: 1;
    color: var(--text-3);
  }
  .chip-x:hover:not(:disabled) { background: var(--control-hover); color: var(--text); }
  .chip-x:disabled { opacity: 0.4; }
  .add { display: inline-flex; gap: 4px; align-items: center; }
  .add input {
    width: 52px;
    font: inherit;
    font-size: var(--fs-small);
    color: var(--text);
    background: var(--surface-strong);
    border: 1px solid var(--border);
    border-bottom-color: var(--text-3);
    border-radius: var(--radius-sm);
    padding: 3px 6px;
    user-select: text;
  }
  .add input[aria-invalid="true"] { border-bottom-color: var(--error-text); }

  /* Shortcut */
  .combo-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    padding-left: 40px;
  }
  .keys { display: inline-flex; align-items: center; gap: 3px; }
  kbd {
    font-family: var(--font);
    font-size: var(--fs-small);
    min-width: 20px;
    text-align: center;
    padding: 1px 5px;
    border: 1px solid var(--border);
    border-bottom-width: 2px;
    border-radius: var(--radius-sm);
    background: var(--control);
    color: var(--text);
  }
  .plus { font-size: var(--fs-small); color: var(--text-3); }
  .capture {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 3px 8px;
    border: 1px dashed var(--accent);
    border-radius: var(--radius-sm);
    background: var(--accent-soft);
    font-size: var(--fs-caption);
  }
</style>
