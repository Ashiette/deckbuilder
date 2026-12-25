<script lang="ts">
  // Import tab: first what is imported (a deck or a box), then the steps for it
  // (the deck import screen, DeckImportView / BoxImport). Below: the boxes and decks already there, shared cards, card data.
  import { onMount } from "svelte";
  import { t } from "$lib/i18n";
  import { cn, refreshFrench } from "$lib/cardnames.svelte";
  const tm = t.misc;
  import {
    deleteLocation,
    keep,
    libraryStats,
    listLocations,
    refreshCardData,
    remember,
    type LibraryStats,
    type LocationSummary,
  } from "$lib/api";
  import SharedCards from "$lib/SharedCards.svelte";
  import DeckImportView from "$lib/DeckImportView.svelte";
  import BoxImport from "$lib/BoxImport.svelte";

  let what = $state<"deck" | "box" | null>(remember("importWhat", null));
  $effect(() => keep("importWhat", what));
  let locations = $state<LocationSummary[]>([]);
  let busy = $state("");
  let message = $state("");
  let stats = $state<LibraryStats | null>(null);
  let confirmDelete = $state<number | null>(null);
  let sharedKey = $state(0); // bumped to reload the shared-cards list
  let flowKey = $state(0); // bumped to start the steps again with fresh lists
  let importing = $state(false);

  const boxList = $derived(locations.filter((l) => l.kind === "box"));
  const deckList = $derived(locations.filter((l) => l.kind === "deck"));

  async function reload() {
    locations = await listLocations();
    stats = await libraryStats();
  }

  async function done(m: string) {
    message = m;
    sharedKey++;
    await reload();
    void refreshFrench();
  }

  async function remove(id: number) {
    locations = await deleteLocation(id);
    confirmDelete = null;
    sharedKey++;
    flowKey++;
  }

  async function refresh() {
    busy = tm.refreshing;
    try {
      const r = await refreshCardData(0);
      message = tm.refreshed(r.updated, r.checked);
      stats = await libraryStats();
    } catch (e) {
      message = tm.error(String(e));
    }
    busy = "";
  }

  onMount(reload);
</script>

{#if importing}
  <DeckImportView onclose={(d) => ((importing = false), d && done(d.message))} />
{/if}

<div class="view">
  {#if busy}<p class="busy">{busy}</p>{/if}
  {#if message}<p class="message">{message}</p>{/if}

  <section>
    <h2>{tm.whatImport}</h2>
    <div class="choice">
      <button class:on={what === "deck"} onclick={() => ((what = "deck"), (message = ""))}>
        {tm.aDeck}<small>{tm.aDeckSub}</small>
      </button>
      <button class:on={what === "box"} onclick={() => ((what = "box"), (message = ""))}>
        {tm.aBox}<small>{tm.aBoxSub}</small>
      </button>
    </div>
    {#key flowKey}
      {#if what === "deck"}
        <button class="primary open" onclick={() => (importing = true)}>{t.importDeck.title}</button>
      {:else if what === "box"}
        <BoxImport ondone={done} />
      {/if}
    {/key}
  </section>

  <section>
    <h2>{tm.yourDecks} <small>{deckList.length}</small></h2>
    <ul class="locations">
      {#each deckList as l (l.id)}
        <li>
          <span>
            <strong>{l.name}</strong> · {tm.deckLine(l.cards, l.proxies)}
            {#if l.commanders.length}<br /><small>{l.commanders.map((x) => cn(x)).join(" + ")}</small>{/if}
          </span>
          {#if confirmDelete === l.id}
            <button class="danger" onclick={() => remove(l.id)}>{tm.deleteIt}</button>
            <button onclick={() => (confirmDelete = null)}>{tm.keep}</button>
          {:else}
            <button class="link" onclick={() => (confirmDelete = l.id)}>{tm.delete}</button>
          {/if}
        </li>
      {:else}
        <li class="hint">{tm.noneYet}</li>
      {/each}
    </ul>
  </section>

  <section>
    <h2>{tm.yourBoxes} <small>{boxList.length}</small></h2>
    <ul class="locations">
      {#each boxList as l (l.id)}
        <li>
          <span><strong>{l.name}</strong> · {tm.nCards(l.cards)}</span>
          {#if confirmDelete === l.id}
            <button class="danger" onclick={() => remove(l.id)}>{tm.deleteIt}</button>
            <button onclick={() => (confirmDelete = null)}>{tm.keep}</button>
          {:else}
            <button class="link" onclick={() => (confirmDelete = l.id)}>{tm.delete}</button>
          {/if}
        </li>
      {:else}
        <li class="hint">{tm.noneYet}</li>
      {/each}
    </ul>
  </section>

  <!-- ---------- Shared cards ---------- -->
  {#key sharedKey}
    <SharedCards onchange={reload} />
  {/key}

  <!-- ---------- Card data ---------- -->
  <section>
    <h2>{tm.cardData}</h2>
    {#if stats}
      <p class="hint">
        {tm.dataLine(stats.cards, stats.printings, stats.image_files, stats.image_megabytes)}
      </p>
    {/if}
    <button onclick={refresh} disabled={!!busy}>{tm.refresh}</button>
  </section>
</div>

<style>
  .choice {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.6rem;
    margin-bottom: 1rem;
  }
  .choice button {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    padding: 0.8rem;
    font-weight: 600;
    text-align: left;
  }
  .choice button small {
    font-weight: normal;
    color: var(--muted);
    font-size: 0.8rem;
  }
  .choice button.on {
    border-color: var(--a1);
    background: color-mix(in srgb, var(--a1) 14%, transparent);
  }
  .message {
    color: var(--win);
  }
  .hint {
    opacity: 0.7;
    font-size: 0.9em;
  }
  .view {
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
    max-width: 50rem;
  }
  h2 {
    margin: 0 0 0.5rem;
    font-size: 1.15rem;
  }
  h2 small {
    font-weight: normal;
    color: var(--muted);
    font-size: 0.8rem;
  }
  button {
    background: var(--line);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: calc(6px * var(--rs));
    padding: 0.5rem 0.9rem;
    font: inherit;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
  }
  button.danger {
    background: #8a2c2c;
    border: none;
  }
  button.link {
    background: none;
    border: none;
    padding: 0.2rem 0;
    color: var(--muted);
    text-decoration: underline;
  }
  .locations {
    list-style: none;
    padding: 0;
    margin: 0.75rem 0 0;
  }
  .locations li {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.45rem 0;
    border-bottom: 1px solid var(--line);
  }
  .locations li span {
    flex: 1;
  }
  .locations small,
  .hint {
    color: var(--muted);
  }
  .busy {
    color: var(--a1);
  }
  .open {
    margin-top: 12px;
  }
</style>
