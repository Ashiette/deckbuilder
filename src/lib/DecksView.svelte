<script lang="ts">
  // Decks tab: a grid of commander tiles. Tapping one opens the deck.
  import { onMount } from "svelte";
  import { cardImage, deckTiles, keep, refreshCardLists, remember, type DeckTile } from "$lib/api";
  import DeckView from "$lib/DeckView.svelte";

  let tiles = $state<DeckTile[]>([]);
  let loaded = $state(false);
  let error = $state("");
  // The open deck is remembered, so coming back to the tab (or the app) lands on it again.
  let open = $state<number | null>(remember("openDeck", null));

  async function load() {
    try {
      tiles = await deckTiles();
      if (open !== null && !tiles.some((t) => t.id === open)) open = null;
      loaded = true;
    } catch (e) {
      error = String(e);
    }
  }

  $effect(() => keep("openDeck", open));

  const notHere = (t: DeckTile) => t.in_box + t.other_deck + t.missing;

  function warning(t: DeckTile): string {
    const parts = [];
    if (t.other_deck) parts.push(`${t.other_deck} in other decks`);
    if (t.in_box) parts.push(`${t.in_box} in boxes`);
    if (t.missing) parts.push(`${t.missing} missing`);
    return parts.join(", ");
  }

  // The rule checks need Scryfall's lists of commanders etc.: fetched in the background when a week old.
  function refreshLists() {
    refreshCardLists(false)
      .then((r) => {
        if (r.refreshed.length && open === null) load();
      })
      .catch(() => {
        /* offline: the checks that need the lists say "not checked yet" */
      });
  }

  const pips = (identity: string) => (identity ? identity.toLowerCase().split("") : ["c"]);

  onMount(() => {
    load();
    refreshLists();
  });
</script>

{#if open !== null}
  <DeckView
    deckId={open}
    onback={() => {
      open = null;
      load();
    }}
  />
{:else if error}
  <p class="error">{error}</p>
{:else if loaded && tiles.length === 0}
  <p class="hint">No decks yet: import a decklist from the Import tab.</p>
{:else}
  <div class="grid">
    {#each tiles as t (t.id)}
      <button class="tile" onclick={() => (open = t.id)}>
        <div class="art" class:pair={t.commanders.length > 1}>
          {#each t.commanders as c (c.oracle_id)}
            <img src={cardImage(c.scryfall_id, "art_crop")} alt={c.name} loading="lazy" />
          {:else}
            <div class="noart">No commander</div>
          {/each}
          <span class="badges">
            {#if t.failed_rules.length}
              <span class="rules" title={t.failed_rules.join("\n")}>✗ {t.failed_rules.length} rule{t.failed_rules.length > 1 ? "s" : ""}</span>
            {/if}
            {#if notHere(t)}
              <span class="warn" title={warning(t)}>⚠ {notHere(t)}</span>
            {/if}
          </span>
        </div>
        {#if t.commanders.length}
          <small class="artist">
            Art: {t.commanders.map((c) => c.artist ?? "unknown").join(" · ")}
          </small>
        {/if}
        <span class="name">{t.name}</span>
        <span class="meta">
          <span class="pips">{#each pips(t.color_identity) as p}<i class="ms ms-{p} ms-cost ms-shadow"></i>{/each}</span>
          <span class="count">{t.cards} cards</span>
        </span>
        {#if notHere(t)}<small class="why">{warning(t)}</small>{/if}
        {#if t.failed_rules.length}<small class="why bad">Fails: {t.failed_rules.join("; ")}</small>{/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 14rem), 1fr));
    gap: 1rem;
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    padding: 0 0 0.6rem;
    background: #1f1f23;
    border: 1px solid #2c2c31;
    border-radius: 10px;
    overflow: hidden;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .tile:hover {
    border-color: #4a4a52;
  }
  .art {
    position: relative;
    display: flex;
    aspect-ratio: 626 / 457; /* Scryfall's art crop shape */
    background: #26262b;
  }
  .art img {
    flex: 1;
    min-width: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .art.pair img {
    width: 50%;
  }
  .noart {
    margin: auto;
    color: #8b8a88;
  }
  .badges {
    position: absolute;
    top: 6px;
    right: 6px;
    display: flex;
    gap: 4px;
  }
  .rules {
    background: #8a2a2a;
    color: #fff;
    font-size: 0.8rem;
    font-weight: 700;
    padding: 0.1rem 0.45rem;
    border-radius: 4px;
  }
  .warn {
    background: #8a5a12;
    color: #fff;
    font-size: 0.8rem;
    font-weight: 700;
    padding: 0.1rem 0.45rem;
    border-radius: 4px;
  }
  .artist {
    color: #8b8a88;
    font-size: 0.7rem;
    padding: 0 0.6rem;
  }
  .name {
    font-weight: 700;
    padding: 0.1rem 0.6rem 0;
  }
  .meta {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0 0.6rem;
  }
  .pips {
    display: inline-flex;
    gap: 2px;
  }
  .count {
    color: #b9b7b3;
    font-size: 0.85rem;
  }
  .why.bad {
    color: #e0a08f;
  }
  .why {
    color: #d9a650;
    font-size: 0.75rem;
    padding: 0 0.6rem;
  }
  .hint {
    color: #8b8a88;
  }
  .error {
    color: #e07a6a;
  }
</style>
