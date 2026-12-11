<script lang="ts">
  // Home (phase 13). For now a launcher; the full Home (most played decks, recently played, Play a game,
  // quick actions, your games, Pending) arrives with the game log.
  import House from "@lucide/svelte/icons/house";
  import LibraryBig from "@lucide/svelte/icons/library-big";
  import Layers from "@lucide/svelte/icons/layers";
  import Hammer from "@lucide/svelte/icons/hammer";
  import ListChecks from "@lucide/svelte/icons/list-checks";
  import Download from "@lucide/svelte/icons/download";

  let { go }: { go: (tab: "collection" | "decks" | "build" | "lists" | "import") => void } = $props();
  const ITEMS = [
    { tab: "decks", icon: Layers, label: "Decks", sub: "Your decks and their cards" },
    { tab: "collection", icon: LibraryBig, label: "Collection", sub: "Every card you own" },
    { tab: "build", icon: Hammer, label: "Build", sub: "Start a deck from a commander" },
    { tab: "lists", icon: ListChecks, label: "Lists", sub: "Wishlist and proxies" },
    { tab: "import", icon: Download, label: "Import", sub: "A deck or a box" },
  ] as const;
</script>

<div class="home">
  <p class="muted note"><House size={16} /> The new Home comes with the game log. Meanwhile:</p>
  <div class="grid">
    {#each ITEMS as it (it.tab)}
      <button class="glass item" onclick={() => go(it.tab)}>
        <span class="ic"><it.icon size={30} /></span>
        <strong>{it.label}</strong>
        <small class="muted">{it.sub}</small>
      </button>
    {/each}
  </div>
</div>

<style>
  .home {
    max-width: 720px;
    margin: 0 auto;
  }
  .note {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 12px;
  }
  .item {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 18px 12px;
    border-radius: 18px;
    text-align: center;
  }
  .ic {
    color: var(--a1);
    filter: drop-shadow(0 0 10px var(--glow));
  }
  small {
    font-size: 12px;
  }
</style>
