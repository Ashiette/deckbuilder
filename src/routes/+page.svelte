<script lang="ts">
  // App shell (phase 13): Home, Collection, Decks, Build, Lists, with Settings (and Import) behind the gear.
  // Icon bar at the bottom on the phone, at the top on the PC. Tab changes slide (lib/transition.ts).
  import { onMount } from "svelte";
  import House from "@lucide/svelte/icons/house";
  import LibraryBig from "@lucide/svelte/icons/library-big";
  import Layers from "@lucide/svelte/icons/layers";
  import Hammer from "@lucide/svelte/icons/hammer";
  import ListChecks from "@lucide/svelte/icons/list-checks";
  import Settings from "@lucide/svelte/icons/settings";
  import "@fontsource-variable/mulish";
  import "mana-font/css/mana.min.css";
  import "../app.css";
  import { appInfo, keep, remember, syncSettings } from "$lib/api";
  import { sync } from "$lib/sync.svelte";
  import { startTheme } from "$lib/theme.svelte";
  import { transition } from "$lib/transition";
  import { swipe } from "$lib/swipe";
  import HomeView from "$lib/HomeView.svelte";
  import CollectionView from "$lib/CollectionView.svelte";
  import DecksView from "$lib/DecksView.svelte";
  import SettingsView from "$lib/SettingsView.svelte";
  import ListsView from "$lib/ListsView.svelte";
  import BuildView from "$lib/BuildView.svelte";

  startTheme();

  const TABS = [
    { id: "home", label: "Home", icon: House },
    { id: "collection", label: "Collection", icon: LibraryBig },
    { id: "decks", label: "Decks", icon: Layers },
    { id: "build", label: "Build", icon: Hammer },
    { id: "lists", label: "Lists", icon: ListChecks },
  ] as const;
  type Tab = (typeof TABS)[number]["id"] | "settings";
  const order = (t: Tab) => (t === "settings" ? TABS.length : TABS.findIndex((x) => x.id === t));

  // Remembered, so the app comes back to the same tab after a restart. Import now lives in Settings.
  const saved = remember<string>("tab", "home");
  let tab = $state<Tab>(saved === "import" ? "settings" : order(saved as Tab) >= 0 ? (saved as Tab) : "home");
  let settingsPage = $state<"main" | "import">(saved === "import" ? "import" : "main");
  $effect(() => keep("tab", tab));

  function go(next: Tab | "import") {
    if (next === "import") {
      settingsPage = "import";
      next = "settings";
    } else if (next === "settings") settingsPage = "main";
    if (next === tab) return;
    const to = next;
    transition(() => (tab = to), order(to) > order(tab) ? "forward" : "back");
  }
  const step = (d: number) => {
    const i = order(tab) + d;
    if (tab !== "settings" && i >= 0 && i < TABS.length) go(TABS[i].id);
  };

  // Phone or PC layout: the bar's place follows the window width.
  let wide = $state(false);
  let notice = $state("");
  let error = $state("");
  onMount(() => {
    const m = window.matchMedia("(min-width: 900px)");
    wide = m.matches;
    m.addEventListener("change", (e) => (wide = e.matches));
    (async () => {
      try {
        const info = await appInfo();
        if (info.sync_enabled) {
          sync.enabled = true;
          sync.conflicts = (await syncSettings()).conflicts;
          sync.run(null, true);
          document.addEventListener("visibilitychange", () => {
            if (document.visibilityState === "visible") sync.run(null, true);
          });
        }
      } catch (e) {
        error = String(e);
      }
    })();
  });

  // First sync needs a choice: show where it is asked.
  $effect(() => {
    if (sync.needsChoice !== null) go("settings");
  });
</script>

{#snippet tabs()}
  {#each TABS as t (t.id)}
    <button class="tab" class:on={tab === t.id} onclick={() => go(t.id)} aria-label={t.label}>
      <span class="ic"><t.icon size={20} /></span>
      <span class="label">{t.label}</span>
    </button>
  {/each}
{/snippet}

<div class="app" class:wide>
  <header class="top" class:glass={wide}>
    <button class="brand" onclick={() => go("home")}>
      <span class="logo"><Layers size={20} /></span>
      <span class="name">
        <strong>Deckbuilder</strong>
        {#if sync.enabled && sync.label}
          <small class:bad={!!sync.error}>{sync.label}{#if sync.conflicts} · {sync.conflicts} to check{/if}</small>
        {/if}
      </span>
    </button>
    {#if wide}<nav class="tabs">{@render tabs()}</nav>{/if}
    <button class="round" class:on={tab === "settings"} onclick={() => go("settings")} aria-label="Settings">
      <Settings size={20} />
    </button>
  </header>

  {#if error}<p class="error">Could not reach the Rust side: {error}</p>{/if}
  {#if notice}<button class="notice glass" onclick={() => (notice = "")}>{notice}</button>{/if}

  <main use:swipe={{ left: () => step(1), right: () => step(-1) }}>
    <!-- Received sync data or a restored backup: the screens start again from fresh data. -->
    {#key sync.dataVersion}
      {#if tab === "home"}
        <HomeView {go} {wide} onplay={() => (notice = "Play a game comes in the next update.")} />
      {:else if tab === "collection"}
        <CollectionView />
      {:else if tab === "decks"}
        <DecksView />
      {:else if tab === "build"}
        <BuildView />
      {:else if tab === "lists"}
        <ListsView />
      {:else}
        <SettingsView bind:page={settingsPage} />
      {/if}
    {/key}
  </main>

  {#if !wide}<nav class="bar glass">{@render tabs()}</nav>{/if}
</div>

<style>
  .app {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
  }
  .top {
    position: sticky;
    top: 0;
    z-index: 20;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: calc(10px + env(safe-area-inset-top)) 16px 10px;
    background: linear-gradient(180deg, var(--bg) 40%, transparent);
  }
  .wide .top {
    margin: 14px 20px 0;
    padding: 10px 14px;
    border-radius: 20px;
    top: 14px;
    background: var(--glass);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    background: none;
    border: none;
    padding: 0;
    text-align: left;
    min-width: 0;
  }
  .wide .brand {
    width: 240px;
  }
  .logo {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--on-accent);
    background: linear-gradient(135deg, var(--a1), var(--a2));
    box-shadow: 0 0 14px var(--glow);
    flex: none;
  }
  .name {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name strong {
    font-size: 17px;
  }
  .name small {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name small.bad {
    color: var(--danger);
  }
  .top > .round {
    margin-left: auto;
  }
  .top > .round.on {
    color: var(--a1);
    border-color: var(--a1);
  }
  main {
    flex: 1;
    padding: 6px 14px calc(100px + env(safe-area-inset-bottom));
    view-transition-name: main;
  }
  .wide main {
    padding: 18px 20px 24px;
  }
  .error {
    color: var(--danger);
    padding: 0 16px;
  }
  .notice {
    position: fixed;
    z-index: 30;
    left: 50%;
    top: 90px;
    transform: translateX(-50%);
    padding: 10px 16px;
    border-radius: 14px;
  }

  /* Phone: icon bar at the bottom. */
  .bar {
    position: fixed;
    left: 12px;
    right: 12px;
    bottom: calc(12px + env(safe-area-inset-bottom));
    z-index: 20;
    height: 66px;
    display: flex;
    justify-content: space-around;
    align-items: center;
    border-radius: 24px;
    background: var(--glass-strong);
    padding: 0 6px;
  }
  .tab {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    background: none;
    border: none;
    padding: 4px 0;
    font-size: 11px;
    color: var(--muted);
  }
  .tab .ic {
    width: 42px;
    height: 32px;
    border-radius: 12px;
    display: grid;
    place-items: center;
    transition: background 0.2s;
  }
  .tab.on {
    color: var(--text);
  }
  .tab.on .ic {
    background: linear-gradient(135deg, var(--a1), var(--a2));
    color: var(--on-accent);
    box-shadow: 0 0 16px var(--glow);
  }

  /* PC: the same tabs in the top bar, icon and label side by side. */
  .tabs {
    flex: 1;
    display: flex;
    justify-content: center;
    gap: 6px;
  }
  .wide .tab {
    flex: none;
    flex-direction: row;
    gap: 8px;
    padding: 8px 16px;
    border-radius: 999px;
    font-size: 15px;
  }
  .wide .tab .ic {
    width: auto;
    height: auto;
    background: none !important;
    box-shadow: none !important;
    color: inherit;
  }
  .wide .tab.on {
    background: linear-gradient(135deg, var(--a1), var(--a2));
    color: var(--on-accent);
    box-shadow: 0 0 14px var(--glow);
  }
</style>
