<script lang="ts">
  // Root layout (hotspot: Main only). Holds the AppState pushed by Rust, the
  // minute ticker, theme attributes, the open/closed state of expandable panels,
  // window height reporting and Esc-to-close. Panels render; they hold no logic.
  import { onMount, tick } from "svelte";
  import type { AppState, Section } from "./lib/types";
  import * as ipc from "./lib/ipc";
  import { playEnter, playExit, type Edge } from "./lib/motion";
  import PinTip from "./components/PinTip.svelte";
  import Banner from "./components/Banner.svelte";
  import AccountMenu from "./components/AccountMenu.svelte";
  import UsagePanel from "./components/UsagePanel.svelte";
  import StatusPanel from "./components/StatusPanel.svelte";
  import UpdatedRow from "./components/UpdatedRow.svelte";
  import CookiePanel from "./components/CookiePanel.svelte";
  import About from "./components/About.svelte";
  import SettingsPanel from "./components/SettingsPanel.svelte";

  let app = $state<AppState | null>(null);
  let now = $state(new Date());
  let cookieOpen = $state(false);
  let settingsOpen = $state(false);
  let statusDetailsOpen = $state(false);
  let content: HTMLElement | undefined = $state();
  let lastFocusSeq = -1;
  let edge: Edge = "bottom";

  function apply(s: AppState) {
    const firstState = app === null;
    app = s;
    const root = document.documentElement;
    root.dataset.theme = s.system.dark ? "dark" : "light";
    root.dataset.hc = s.system.highContrast ? "1" : "0";
    root.dataset.backdrop = s.system.win11 && !s.system.highContrast ? "mica" : "solid";
    if (s.ui.openCookiePanel && (firstState || s.auth === "expired")) cookieOpen = true;
    if (s.ui.focusSeq !== lastFocusSeq) {
      lastFocusSeq = s.ui.focusSeq;
      if (s.ui.focusSection) void focus(s.ui.focusSection);
    }
  }

  async function focus(section: Section) {
    if (section === "settings") settingsOpen = true;
    if (section === "cookie") cookieOpen = true;
    if (section === "status") statusDetailsOpen = true;
    await tick();
    // Let panels expand before scrolling (macOS waits 0.3 s for Settings).
    setTimeout(() => {
      document.getElementById(`section-${section}`)?.scrollIntoView({ behavior: "smooth", block: section === "settings" ? "end" : "nearest" });
    }, section === "settings" ? 300 : 50);
  }

  onMount(() => {
    let unlisten: (() => void) | undefined;
    let unShown: (() => void) | undefined;
    let unHiding: (() => void) | undefined;
    ipc.onState(apply).then((u) => (unlisten = u));
    ipc.getState().then(apply);
    // Open/close animation (see lib/motion.ts and flyout.rs).
    ipc.onShown((e) => {
      edge = (["bottom", "top", "left", "right"].includes(e) ? e : "bottom") as Edge;
      playEnter(content, edge);
    }).then((u) => (unShown = u));
    ipc.onHiding(() => playExit(content, edge)).then((u) => (unHiding = u));

    const ticker = setInterval(() => (now = new Date()), 60_000);
    const onVisible = () => { if (!document.hidden) now = new Date(); };
    document.addEventListener("visibilitychange", onVisible);
    window.addEventListener("focus", onVisible);

    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") { e.preventDefault(); void ipc.hideFlyout(); }
    };
    window.addEventListener("keydown", onKey);

    // Report content height so the window can fit it (Rust clamps to 600).
    let lastH = 0;
    const ro = new ResizeObserver(() => {
      const h = Math.ceil(content?.scrollHeight ?? 0);
      if (h > 0 && h !== lastH) { lastH = h; void ipc.flyoutResize(h); }
    });
    if (content) ro.observe(content);

    return () => {
      unlisten?.();
      unShown?.();
      unHiding?.();
      clearInterval(ticker);
      document.removeEventListener("visibilitychange", onVisible);
      window.removeEventListener("focus", onVisible);
      window.removeEventListener("keydown", onKey);
      ro.disconnect();
    };
  });

  // Opening Settings scrolls it into view.
  $effect(() => { if (settingsOpen) void focusSettingsScroll(); });
  async function focusSettingsScroll() {
    await tick();
    setTimeout(() => document.getElementById("section-settings-end")?.scrollIntoView({ behavior: "smooth", block: "end" }), 300);
  }
</script>

<main class="scroller">
  <div class="content" bind:this={content}>
    {#if app}
      <header class="head">
        <h1>Claude Usage</h1>
        <AccountMenu accounts={app.accounts} />
      </header>

      {#if app.ui.showPinTip}
        <PinTip />
      {/if}

      {#if app.banner}
        <section id="section-banner"><Banner banner={app.banner} install={app.updateInstall} /></section>
      {/if}

      <section id="section-usage"><UsagePanel {app} {now} /></section>

      {#if app.status}
        <section id="section-status"><StatusPanel status={app.status} {now} bind:detailsOpen={statusDetailsOpen} /></section>
      {/if}

      {#if app.usage}
        <UpdatedRow {app} {now} />
      {/if}

      <div class="actions">
        <section id="section-cookie"><CookiePanel {app} bind:open={cookieOpen} /></section>
        <section id="section-settings"><SettingsPanel {app} bind:open={settingsOpen} /></section>
        <div id="section-settings-end"></div>
      </div>
      <About version={app.appVersion} />
    {/if}
  </div>
</main>

<style>
  .scroller {
    height: 100vh;
    overflow-y: auto;
    overflow-x: hidden;
  }
  .content {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: var(--pad) var(--pad) 12px;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: -2px;
  }
  .actions { display: flex; flex-direction: column; gap: 4px; }
  h1 {
    font-family: var(--font-display);
    font-size: var(--fs-title);
    font-weight: 600;
    margin: 0;
  }
  section { display: contents; }
</style>
