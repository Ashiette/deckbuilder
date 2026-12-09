<script lang="ts">
  // Phase 2 test panel: look cards up on Scryfall and check that images are cached.
  // It will be replaced by the real Collection screen in phase 4.
  import { onMount } from "svelte";
  import {
    cardImage,
    libraryStats,
    lookupCards,
    refreshCardData,
    type LibraryStats,
    type PrintingSummary,
  } from "$lib/api";

  let text = $state(
    [
      "Ratadrabik of Urborg",
      "Sheoldred, Whispering One",
      "1a9945ec-0996-434e-b177-97203eabaf24",
      "a8b85386-462b-46f8-9412-fd47ed1dc1da",
      "Krenko, Mob Boss",
    ].join("\n"),
  );
  let cards = $state<PrintingSummary[]>([]);
  let message = $state("");
  let busy = $state(false);
  let stats = $state<LibraryStats | null>(null);
  let open = $state<PrintingSummary | null>(null);
  let showBack = $state(false);

  async function loadStats() {
    stats = await libraryStats();
  }

  async function lookup() {
    busy = true;
    message = "Asking Scryfall…";
    const started = performance.now();
    try {
      const r = await lookupCards(text.split("\n"));
      cards = r.found;
      const secs = ((performance.now() - started) / 1000).toFixed(1);
      message = `${r.found.length} found in ${secs} s.`;
      if (r.not_found.length) message += ` Not found: ${r.not_found.join(", ")}.`;
      if (r.missing_images) message += ` ${r.missing_images} thumbnails failed.`;
      await loadStats();
    } catch (e) {
      message = `Error: ${e}`;
    } finally {
      busy = false;
    }
  }

  async function refresh() {
    busy = true;
    try {
      const r = await refreshCardData(0);
      message = `Refreshed ${r.updated} of ${r.checked} printings.`;
      await loadStats();
    } catch (e) {
      message = `Error: ${e}`;
    } finally {
      busy = false;
    }
  }

  onMount(loadStats);
</script>

<section>
  <h2>Scryfall test</h2>
  <p class="hint">One card name or Scryfall ID per line.</p>
  <textarea bind:value={text} rows="6"></textarea>
  <div class="actions">
    <button onclick={lookup} disabled={busy}>Look up</button>
    <button onclick={refresh} disabled={busy}>Refresh all card data</button>
  </div>
  {#if message}<p>{message}</p>{/if}
  {#if stats}
    <p class="hint">
      In the database: {stats.cards} cards, {stats.printings} printings · Image cache: {stats.image_files} files,
      {stats.image_megabytes} MB
    </p>
  {/if}

  <div class="grid">
    {#each cards as c (c.scryfall_id)}
      <button class="card" onclick={() => ((open = c), (showBack = false))}>
        <img src={cardImage(c.scryfall_id)} alt={c.name} loading="lazy" />
        <span>{c.name}</span>
        <small>{c.set_code} {c.collector_number} · {c.rarity}{c.price_eur != null ? ` · ${c.price_eur} €` : ""}</small>
      </button>
    {/each}
  </div>
</section>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="overlay" onclick={() => (open = null)}>
    <img src={cardImage(open.scryfall_id, "normal", showBack)} alt={open.name} />
    {#if open.has_back}
      <button onclick={(e) => (e.stopPropagation(), (showBack = !showBack))}>Turn over</button>
    {/if}
  </div>
{/if}

<style>
  textarea {
    width: 100%;
    max-width: 40rem;
    box-sizing: border-box;
    background: #222226;
    color: inherit;
    border: 1px solid #3a3a40;
    border-radius: 6px;
    padding: 0.5rem;
    font: inherit;
  }
  .actions {
    display: flex;
    gap: 0.5rem;
    margin: 0.5rem 0;
  }
  button {
    background: #2c2c31;
    color: inherit;
    border: 1px solid #3a3a40;
    border-radius: 6px;
    padding: 0.5rem 0.9rem;
    font: inherit;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
  }
  .hint {
    color: #8b8a88;
    font-size: 0.85rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(146px, 1fr));
    gap: 0.75rem;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    padding: 0.4rem;
    text-align: left;
  }
  .card img {
    width: 100%;
    aspect-ratio: 146 / 204;
    border-radius: 5px;
    background: #222226;
  }
  .card small {
    color: #8b8a88;
  }
  .overlay {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.8);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 1rem;
  }
  .overlay img {
    max-width: 90vw;
    max-height: 80vh;
    border-radius: 12px;
  }
</style>
