<script lang="ts">
  // Placeholder shell: two main tabs and a footer showing what this build contains.
  // The real screens and the visual style come in later phases.
  import { onMount } from "svelte";
  import { appInfo, listLocations, type AppInfo, type LocationSummary } from "$lib/api";
  import ImportView from "$lib/ImportView.svelte";

  let tab = $state<"collection" | "decks" | "import">("collection");
  let locations = $state<LocationSummary[]>([]);

  $effect(() => {
    if (tab !== "import") listLocations().then((l) => (locations = l));
  });
  let info = $state<AppInfo | null>(null);
  let error = $state("");

  onMount(async () => {
    try {
      info = await appInfo();
    } catch (e) {
      error = String(e);
    }
  });
</script>

<div class="app">
  <header>
    <h1>Deckbuilder</h1>
    <nav>
      <button class:active={tab === "collection"} onclick={() => (tab = "collection")}>Collection</button>
      <button class:active={tab === "decks"} onclick={() => (tab = "decks")}>Decks</button>
      <button class:active={tab === "import"} onclick={() => (tab = "import")}>Import</button>
    </nav>
  </header>

  <main>
    {#if tab === "collection"}
      <p class="placeholder">The Collection screen comes in phase 4.</p>
      <ul>
        {#each locations.filter((l) => l.kind === "box") as l (l.id)}<li>{l.name}: {l.cards} cards</li>{/each}
      </ul>
    {:else if tab === "decks"}
      <p class="placeholder">The Decks screen comes in phase 5.</p>
      <ul>
        {#each locations.filter((l) => l.kind === "deck") as l (l.id)}
          <li>{l.name}: {l.cards} cards{l.commanders.length ? ` (${l.commanders.join(" + ")})` : ""}</li>
        {/each}
      </ul>
    {:else}
      <ImportView />
    {/if}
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

  h1 {
    margin: 0 0 0.75rem;
    font-size: 1.4rem;
  }

  nav {
    display: flex;
    gap: 0.25rem;
  }

  nav button {
    flex: 1;
    max-width: 12rem;
    padding: 0.6rem 1rem;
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

  .placeholder {
    color: #8b8a88;
  }

  footer {
    padding: 0.5rem 1rem;
    font-size: 0.8rem;
    color: #8b8a88;
    border-top: 1px solid #2c2c31;
  }
</style>
