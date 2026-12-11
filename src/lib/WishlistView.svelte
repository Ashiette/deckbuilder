<script lang="ts">
  import { swipeAway } from "$lib/swipeaway";
  // Wishlist: cards to buy. Prices are Scryfall's euro prices (Cardmarket trend).
  // Nothing is sent to Cardmarket: "Cardmarket" opens the card's page in the browser, and
  // "Copy as text" gives a list to paste into a Cardmarket wants list by hand.
  import { onDataChanged } from "$lib/undo.svelte";
  import { onMount } from "svelte";
  import {
    cardImage,
    cardPrintings,
    chooseSavePath,
    openUrl,
    removeWishes,
    saveText,
    updateWish,
    wishlist,
    wishlistText,
    type PrintingChoice,
    type WishEntry,
  } from "$lib/api";
  import CardDetailView from "$lib/CardDetailView.svelte";

  let entries = $state<WishEntry[]>([]);
  let error = $state("");
  let message = $state("");
  let busy = $state(false);
  let detail = $state<string | null>(null);
  let confirmClear = $state(false);
  // The entry whose printings are shown, to pin one.
  let choosing = $state<number | null>(null);
  let printings = $state<PrintingChoice[] | null>(null);

  async function choosePrinting(e: WishEntry) {
    if (choosing === e.id) return (choosing = null);
    choosing = e.id;
    printings = null;
    message = "";
    try {
      printings = await cardPrintings(e.oracle_id);
    } catch (x) {
      message = `Could not get the printings: ${x}`;
      choosing = null;
    }
  }

  async function pin(e: WishEntry, p: PrintingChoice) {
    choosing = null;
    await act(() => updateWish(e.id, e.qty, p.scryfall_id), `${e.name}: ${p.set_code.toUpperCase()} #${p.collector_number} pinned.`);
  }

  async function load() {
    try {
      entries = await wishlist();
      error = "";
    } catch (e) {
      error = String(e);
    }
  }

  async function act(what: () => Promise<unknown>, done = "") {
    busy = true;
    message = "";
    try {
      await what();
      message = done;
      await load();
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }

  const total = $derived(entries.reduce((n, e) => n + (e.price ?? 0) * e.qty, 0));
  const unpriced = $derived(entries.filter((e) => e.price == null).length);
  const count = $derived(entries.reduce((n, e) => n + e.qty, 0));
  const bought = $derived(entries.filter((e) => e.owned > 0));
  const euro = (n: number) => `${n.toFixed(2).replace(".", ",")} €`;

  async function copyText() {
    try {
      await navigator.clipboard.writeText(await wishlistText());
      message = "List copied: paste it into a Cardmarket wants list (Wants › Add cards from a list).";
    } catch (e) {
      message = String(e);
    }
  }

  async function saveTxt() {
    try {
      const path = await chooseSavePath(`wishlist-${new Date().toISOString().slice(0, 10)}.txt`, "Text", "txt");
      if (!path) return;
      await saveText(path, await wishlistText());
      message = "Wishlist saved.";
    } catch (e) {
      message = String(e);
    }
  }

  onMount(load);
  // Undo changed the data: show it again.
  onMount(() => onDataChanged(load));
</script>

{#if error}
  <p class="error">{error}</p>
{:else if !entries.length}
  <p class="hint">
    The wishlist is empty. Add cards from a card's detail (“Add to wishlist”) or from a deck (“Add missing cards to the
    wishlist”).
  </p>
{:else}
  <div class="bar">
    <p>
      <strong>{count} card{count === 1 ? "" : "s"}</strong> · about {euro(total)}{unpriced
        ? ` (${unpriced} without a price)`
        : ""}
    </p>
    <button disabled={busy} onclick={copyText}>Copy as text</button>
    <button disabled={busy} onclick={saveTxt}>Save as TXT…</button>
  </div>
  {#if bought.length}
    <p class="note">
      {bought.length} card{bought.length === 1 ? " is" : "s are"} already in the collection (bought since?).
      <button class="link" disabled={busy} onclick={() => act(() => removeWishes(bought.map((e) => e.id)), "Removed.")}
        >Remove {bought.length === 1 ? "it" : "them"}</button
      >
    </p>
  {/if}
  {#if message}<p class="message">{message}</p>{/if}

  <ul>
    {#each entries as e (e.id)}
      <!-- Swipe a row away: removed (Undo in the toast). -->
      <li use:swipeAway={() => act(() => removeWishes([e.id]))}>
        <button class="card" onclick={() => (detail = e.oracle_id)}>
          <img src={cardImage(e.scryfall_id)} alt="" loading="lazy" />
        </button>
        <div class="info">
          <strong>{e.name}</strong>
          <small>
            {e.pinned ? `${e.set_code.toUpperCase()} #${e.collector_number}` : "any printing"}{e.deck_name
              ? ` · for ${e.deck_name}`
              : ""}{e.owned ? ` · ${e.owned} owned` : ""}
          </small>
          <small>{e.price != null ? `${euro(e.price)} each${e.pinned ? "" : " (cheapest)"}` : "no price"}</small>
          <div class="row">
            <button disabled={busy || e.qty <= 1} onclick={() => act(() => updateWish(e.id, e.qty - 1, e.pinned ? e.scryfall_id : null))}
              >−</button
            >
            <span class="qty">{e.qty}</span>
            <button disabled={busy} onclick={() => act(() => updateWish(e.id, e.qty + 1, e.pinned ? e.scryfall_id : null))}>+</button>
            <button class="cm" onclick={() => openUrl(e.cardmarket_url).catch((x) => (message = String(x)))}>Cardmarket</button>
            <button class="link" disabled={busy} onclick={() => choosePrinting(e)}>
              {e.pinned ? "Other printing…" : "Choose a printing…"}
            </button>
            {#if e.pinned}
              <button class="link" disabled={busy} onclick={() => act(() => updateWish(e.id, e.qty, null))}>Any printing</button>
            {/if}
            <button class="link" disabled={busy} onclick={() => act(() => removeWishes([e.id]))}>Remove</button>
          </div>
          {#if choosing === e.id}
            {#if !printings}
              <p class="hint">Getting the printings from Scryfall…</p>
            {:else}
              <ul class="prints">
                {#each printings as p (p.scryfall_id)}
                  <li>
                    <button class="print" class:on={e.pinned && e.scryfall_id === p.scryfall_id} onclick={() => pin(e, p)}>
                      <img src={cardImage(p.scryfall_id)} alt="" loading="lazy" />
                      <span>
                        <strong>{p.set_code.toUpperCase()} #{p.collector_number}</strong>
                        <small>{p.set_name}{p.owned ? ` · ${p.owned} owned` : ""}</small>
                      </span>
                      <span class="price">{p.price_eur != null ? euro(p.price_eur) : "–"}</span>
                    </button>
                  </li>
                {/each}
              </ul>
            {/if}
          {/if}
        </div>
      </li>
    {/each}
  </ul>

  {#if confirmClear}
    <button class="danger" onclick={() => act(() => removeWishes(entries.map((e) => e.id)), "Wishlist emptied.").then(() => (confirmClear = false))}
      >Empty the whole wishlist</button
    >
    <button onclick={() => (confirmClear = false)}>Keep it</button>
  {:else}
    <button class="link" onclick={() => (confirmClear = true)}>Empty the wishlist…</button>
  {/if}
{/if}

{#if detail}
  <CardDetailView
    oracleId={detail}
    list={[...new Set(entries.map((e) => e.oracle_id))]}
    printingFor={(o) => entries.find((e) => e.oracle_id === o)?.scryfall_id ?? null}
    onclose={() => ((detail = null), load())}
  />
{/if}

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }
  .bar p {
    margin: 0;
    flex: 1;
  }
  ul {
    list-style: none;
    padding: 0;
  }
  li {
    display: flex;
    gap: 0.75rem;
    padding: 0.5rem 0;
    border-bottom: 1px solid var(--line);
  }
  .card {
    background: none;
    border: none;
    padding: 0;
    cursor: pointer;
  }
  .card img {
    width: 4.5rem;
    border-radius: 4px;
  }
  .info {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    flex: 1;
  }
  small {
    opacity: 0.75;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
    margin-top: 0.25rem;
  }
  .qty {
    min-width: 1.5rem;
    text-align: center;
  }
  .link {
    background: none;
    border: none;
    color: var(--info);
    cursor: pointer;
    padding: 0;
  }
  .note {
    color: var(--a1);
  }
  .message {
    color: var(--win);
  }
  .error {
    color: var(--danger);
  }
  .hint {
    opacity: 0.7;
  }
  .danger {
    background: #a33;
    color: white;
  }
  .prints li {
    padding: 0;
    border: none;
  }
  .print {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    width: 100%;
    text-align: left;
    background: var(--surface);
    color: inherit;
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 0.3rem;
    margin: 0.15rem 0;
    font: inherit;
    cursor: pointer;
  }
  .print.on {
    border-color: var(--a1);
  }
  .print img {
    width: 2.6rem;
    border-radius: 3px;
  }
  .print span:first-of-type {
    display: flex;
    flex-direction: column;
    flex: 1;
  }
  .price {
    white-space: nowrap;
  }
</style>
