<script lang="ts">
  // FROZEN PROPS CONTRACT (wave 0). Implementation: wave 3.
  // In-flyout account switcher (E6). Rename and remove are confirmed inline; never
  // window.confirm/prompt. Esc closes this menu first and must not also hide the
  // flyout, so the key handler runs in the window capture phase and stops propagation.
  import { tick } from "svelte";
  import type { AccountView } from "../lib/types";
  import * as ipc from "../lib/ipc";
  interface Props { accounts: AccountView[] }
  let { accounts }: Props = $props();

  let open = $state(false);
  let renamingId = $state<string | null>(null);
  let renameText = $state("");
  let confirmingId = $state<string | null>(null);
  let root: HTMLElement | undefined = $state();
  let trigger: HTMLButtonElement | undefined = $state();
  let menu: HTMLElement | undefined = $state();

  const active = $derived(accounts.find((a) => a.active) ?? accounts[0]);

  function items(): HTMLElement[] {
    return menu ? Array.from(menu.querySelectorAll<HTMLElement>('[role^="menuitem"]')) : [];
  }

  async function show() {
    open = true;
    await tick();
    const all = items();
    (all.find((el) => el.getAttribute("aria-checked") === "true") ?? all[0])?.focus();
  }

  function close(refocus = true) {
    open = false;
    renamingId = null;
    confirmingId = null;
    if (refocus) trigger?.focus();
  }

  function switchTo(a: AccountView) {
    if (!a.active) void ipc.switchAccount(a.id);
    close();
  }

  function startRename(a: AccountView) {
    confirmingId = null;
    renamingId = a.id;
    renameText = a.label;
  }

  function commitRename(a: AccountView) {
    const label = renameText.trim();
    if (label && label !== a.label) void ipc.renameAccount(a.id, label);
    renamingId = null;
  }

  function onRenameKey(e: KeyboardEvent, a: AccountView) {
    if (e.key === "Enter") { e.preventDefault(); commitRename(a); }
    // Esc is handled by the window capture listener below.
  }

  function confirmRemove(a: AccountView) {
    void ipc.removeAccount(a.id);
    confirmingId = null;
  }

  function add() {
    void ipc.addAccount();
    close();
  }

  function onMenuKey(e: KeyboardEvent) {
    if (renamingId) return; // arrow keys belong to the text field while renaming
    const all = items();
    if (all.length === 0) return;
    const i = all.indexOf(document.activeElement as HTMLElement);
    let next: number | null = null;
    if (e.key === "ArrowDown") next = i < 0 ? 0 : (i + 1) % all.length;
    else if (e.key === "ArrowUp") next = i < 0 ? all.length - 1 : (i - 1 + all.length) % all.length;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = all.length - 1;
    else if (e.key === "Tab") { close(false); return; }
    if (next !== null) { e.preventDefault(); all[next].focus(); }
  }

  function focusInput(node: HTMLInputElement) {
    node.focus();
    node.select();
  }

  // Outside click + Esc while the menu is open.
  $effect(() => {
    if (!open) return;
    const onPointer = (e: PointerEvent) => {
      if (root && !root.contains(e.target as Node)) close(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      if (renamingId) renamingId = null;
      else if (confirmingId) confirmingId = null;
      else close();
    };
    window.addEventListener("pointerdown", onPointer, true);
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("pointerdown", onPointer, true);
      window.removeEventListener("keydown", onKey, true);
    };
  });

  // An account list that empties while open (last one removed) closes the menu.
  $effect(() => { if (accounts.length === 0 && open) close(false); });
</script>

{#if accounts.length > 0 && active}
  <div class="account" bind:this={root}>
    <button
      type="button"
      class="trigger"
      bind:this={trigger}
      aria-haspopup="menu"
      aria-expanded={open}
      aria-label={`Account: ${active.label}`}
      onclick={() => (open ? close() : show())}
    >
      <span class="label">{active.label}</span>
      <svg class="chev" class:up={open} viewBox="0 0 10 6" width="10" height="6" aria-hidden="true" focusable="false">
        <path d="M1 1 L5 5 L9 1" />
      </svg>
    </button>

    {#if open}
      <div class="menu" role="menu" aria-label="Accounts" tabindex="-1" bind:this={menu} onkeydown={onMenuKey}>
        {#each accounts as a (a.id)}
          <div class="row" role="none">
            {#if renamingId === a.id}
              <input
                type="text"
                class="rename"
                aria-label={`New name for ${a.label}`}
                bind:value={renameText}
                spellcheck="false"
                autocomplete="off"
                onkeydown={(e) => onRenameKey(e, a)}
                use:focusInput
              />
              <button type="button" class="mini" onclick={() => commitRename(a)}>Save</button>
            {:else if confirmingId === a.id}
              <span class="confirm caption">Remove {a.label}?</span>
              <button type="button" class="mini danger" role="menuitem" onclick={() => confirmRemove(a)}>Yes</button>
              <button type="button" class="mini" role="menuitem" onclick={() => (confirmingId = null)}>No</button>
            {:else}
              <button
                type="button"
                class="switch"
                role="menuitemradio"
                aria-checked={a.active}
                onclick={() => switchTo(a)}
              >
                <span class="check" aria-hidden="true">{a.active ? "✓" : ""}</span>
                <span class="name">{a.label}</span>
              </button>
              <button type="button" class="mini" role="menuitem" aria-label={`Rename ${a.label}`} onclick={() => startRename(a)}>Rename</button>
              <button
                type="button"
                class="mini"
                role="menuitem"
                aria-label={`Remove ${a.label}`}
                onclick={() => { renamingId = null; confirmingId = a.id; }}
              >Remove</button>
            {/if}
          </div>
        {/each}
        <div class="sep" role="separator"></div>
        <button type="button" class="switch add" role="menuitem" onclick={add}>
          <span class="check" aria-hidden="true">+</span>
          <span class="name">Add account</span>
        </button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .account { position: relative; }
  .trigger {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 180px;
    padding: 2px 8px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: none;
    font-size: var(--fs-caption);
    color: var(--text-2);
  }
  .trigger:hover, .trigger[aria-expanded="true"] { background: var(--control-hover); border-color: var(--border); }
  .label { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chev { flex: none; fill: none; stroke: currentColor; stroke-width: 1.4; stroke-linecap: round; stroke-linejoin: round; transition: transform 120ms ease-out; }
  .chev.up { transform: rotate(180deg); }
  @media (prefers-reduced-motion: reduce) { .chev { transition: none; } }

  .menu {
    position: absolute;
    right: 0;
    top: calc(100% + 4px);
    z-index: 10;
    min-width: 240px;
    max-width: 300px;
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    background: var(--surface-strong);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.18);
    transform-origin: top right;
    animation: pop 150ms var(--ease-out);
  }
  @keyframes pop {
    from { opacity: 0; transform: scale(0.96) translateY(-4px); }
  }
  @media (prefers-reduced-motion: reduce) { .menu { animation: none; } }
  .menu:focus { outline: none; }
  .row { display: flex; align-items: center; gap: 2px; min-height: 28px; }
  .switch {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 6px;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    text-align: left;
    font-size: var(--fs-caption);
  }
  .switch:hover, .mini:hover { background: var(--control-hover); }
  .check { width: 12px; flex: none; text-align: center; color: var(--accent); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mini {
    flex: none;
    padding: 2px 6px;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    font-size: var(--fs-small);
    color: var(--text-3);
  }
  .mini.danger { color: var(--error-text); }
  .confirm { flex: 1; min-width: 0; padding-left: 6px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .rename { flex: 1; min-width: 0; }
  .sep { height: 1px; margin: 2px 4px; background: var(--border); }
</style>
