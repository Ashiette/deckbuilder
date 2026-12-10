<script lang="ts">
  // Placeholder shell: the main tabs and a footer showing what this build contains.
  // The real screens and the visual style come in later phases.
  import { onMount } from "svelte";
  import { appInfo, type AppInfo } from "$lib/api";
  import ImportView from "$lib/ImportView.svelte";
  import CollectionView from "$lib/CollectionView.svelte";
  import DecksView from "$lib/DecksView.svelte";
  import SettingsView from "$lib/SettingsView.svelte";
  import ListsView from "$lib/ListsView.svelte";
  import BuildView from "$lib/BuildView.svelte";
  import { swipe } from "$lib/swipe";
  const TABS = ["collection", "decks", "build", "lists", "import", "settings"] as const;
  const stepTab = (d: number) => {
    const i = TABS.indexOf(tab) + d;
    if (i >= 0 && i < TABS.length) tab = TABS[i];
  };
  import { keep, remember, syncSettings } from "$lib/api";
  import { sync } from "$lib/sync.svelte";
  import "mana-font/css/mana.min.css";

  // Remembered, so the app comes back to the same tab after a restart or a reload.
  let tab = $state<(typeof TABS)[number]>(remember("tab", "collection"));
  $effect(() => keep("tab", tab));
  let info = $state<AppInfo | null>(null);
  let error = $state("");

  onMount(async () => {
    try {
      info = await appInfo();
    } catch (e) {
      error = String(e);
      return;
    }
    if (info.sync_enabled) {
      sync.enabled = true;
      sync.conflicts = (await syncSettings()).conflicts;
      sync.run(null, true);
      document.addEventListener("visibilitychange", () => {
        if (document.visibilityState === "visible") sync.run(null, true);
      });
    }
  });

  // First sync needs a choice: show where it is asked.
  $effect(() => {
    if (sync.needsChoice !== null) tab = "settings";
  });
</script>

<div class="app">
  <header>
    <div class="top">
      <h1>Deckbuilder</h1>
      {#if sync.enabled}
        <button class="sync" class:bad={!!sync.error && !!sync.label} onclick={() => (tab = "settings")}>
          {sync.label}{#if sync.conflicts}<span class="badge">{sync.conflicts}</span>{/if}
        </button>
      {/if}
    </div>
    <nav>
      <button class:active={tab === "collection"} onclick={() => (tab = "collection")}>Collection</button>
      <button class:active={tab === "decks"} onclick={() => (tab = "decks")}>Decks</button>
      <button class:active={tab === "build"} onclick={() => (tab = "build")}>Build</button>
      <button class:active={tab === "lists"} onclick={() => (tab = "lists")}>Lists</button>
      <button class:active={tab === "import"} onclick={() => (tab = "import")}>Import</button>
      <button class:active={tab === "settings"} onclick={() => (tab = "settings")}>Settings</button>
    </nav>
  </header>

  <main use:swipe={{ left: () => stepTab(1), right: () => stepTab(-1) }}>
    <!-- Received sync data or a restored backup: the screens start again from fresh data. -->
    {#key sync.dataVersion}
      {#if tab === "collection"}
        <CollectionView />
      {:else if tab === "decks"}
        <DecksView />
      {:else if tab === "build"}
        <BuildView />
      {:else if tab === "lists"}
        <ListsView />
      {:else if tab === "import"}
        <ImportView />
      {:else}
        <SettingsView />
      {/if}
    {/key}
  </main>

  <footer>
    {#if info}
      v{info.version} · {info.platform} · sync {info.sync_enabled ? "on" : "off"}
    {:else if error}
      Could not reach the Rust side: {error}
    {:else}
      Loading…
    {/if}
  </footer>
</div>

<style>
  :global(html, body) {
    margin: 0;
    height: 100%;
    background: #17171a;
    color: #e8e6e3;
    font-family: system-ui, sans-serif;
  }

  .app {
    display: flex;
    flex-direction: column;
    min-height: 100vh;
  }

  header {
    padding: 1rem 1rem 0;
    border-bottom: 1px solid #2c2c31;
  }

  .top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 0.75rem;
  }

  h1 {
    margin: 0;
    font-size: 1.4rem;
  }

  .sync {
    background: none;
    border: none;
    color: #8b8a88;
    font: inherit;
    font-size: 0.8rem;
    cursor: pointer;
  }

  .sync.bad {
    color: #e07a6a;
  }

  .badge {
    background: #e0a526;
    color: #17171a;
    border-radius: 9px;
    padding: 0 0.4rem;
    margin-left: 0.4rem;
  }

  nav {
    display: flex;
    gap: 0.25rem;
    overflow-x: auto;
    scrollbar-width: none;
  }

  nav button {
    flex: 1 0 auto;
    max-width: 12rem;
    padding: 0.6rem 0.7rem;
    white-space: nowrap;
    border: none;
    border-bottom: 3px solid transparent;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  nav button.active {
    border-bottom-color: #e0a526;
    color: #e0a526;
  }

  main {
    flex: 1;
    padding: 1rem;
  }

  footer {
    padding: 0.5rem 1rem;
    font-size: 0.8rem;
    color: #8b8a88;
    border-top: 1px solid #2c2c31;
  }
</style>
