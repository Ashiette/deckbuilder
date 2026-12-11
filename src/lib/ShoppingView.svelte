<script lang="ts">
  // Lists › Shopping: what the chosen decks need that the collection does not have (real copies
  // anywhere count; basic lands and maybeboards left out), at the cheapest printing's Cardmarket price.
  // Each deck gets its own copy unless "One copy of each card" is ticked (then you move it between decks).
  import { onMount } from "svelte";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import { cardImage, deckList, keep, openUrl, remember, shoppingList, shoppingToWishlist, type HomeDeck, type ShoppingList } from "$lib/api";
  import { euros } from "$lib/euros";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import { onDataChanged } from "$lib/undo.svelte";
  import { swipeAway } from "$lib/swipeaway";

  let decks = $state<HomeDeck[]>([]);
  // Unticked decks are remembered (a new deck is ticked).
  let off = $state<number[]>(remember("shopOff", []));
  let oneEach = $state(remember("shopOneEach", false));
  $effect(() => keep("shopOff", off));
  $effect(() => keep("shopOneEach", oneEach));
  let list = $state<ShoppingList | null>(null);
  let error = $state("");
  let message = $state("");
  let busy = $state(false);
  let detail = $state<string | null>(null);

  const chosen = $derived(decks.filter((d) => !off.includes(d.id)).map((d) => d.id));
  // Rows swiped away ("not buying this one", e.g. already ordered): left out of the list, its total
  // and the text, remembered on this device until shown again.
  let skipped = $state<string[]>(remember("shopSkip", []));
  $effect(() => keep("shopSkip", skipped));
  let lastSkip = $state<{ id: string; name: string } | null>(null);
  let skipTimer: ReturnType<typeof setTimeout> | undefined;
  function skip(id: string, name: string) {
    skipped = [...skipped, id];
    lastSkip = { id, name };
    clearTimeout(skipTimer);
    skipTimer = setTimeout(() => (lastSkip = null), 8000);
  }
  const cards = $derived((list?.cards ?? []).filter((c) => !skipped.includes(c.oracle_id)));
  const hiddenHere = $derived((list?.cards.length ?? 0) - cards.length);
  const count = $derived(cards.reduce((n, c) => n + c.qty, 0));
  const total = $derived(cards.reduce((n, c) => n + (c.price ?? 0) * c.qty, 0));
  const unpriced = $derived(cards.filter((c) => c.price == null).length);

  async function load() {
    try {
      list = await shoppingList(chosen, oneEach);
      error = "";
    } catch (e) {
      error = String(e);
    }
  }
  onMount(async () => {
    try {
      decks = await deckList();
    } catch (e) {
      error = String(e);
    }
  });
  $effect(() => {
    void chosen;
    void oneEach;
    if (decks.length) load();
  });
  onMount(() => onDataChanged(load));

  const toggle = (id: number) => (off = off.includes(id) ? off.filter((x) => x !== id) : [...off, id]);
  const text = () => cards.map((c) => `${c.qty} ${c.name.split(" // ")[0]}`).join("\n") + "\n";
  async function copy() {
    try {
      await navigator.clipboard.writeText(text());
      message = "Copied: paste it into a Cardmarket wants list.";
    } catch (e) {
      message = String(e);
    }
  }
  async function toWishlist() {
    busy = true;
    try {
      const n = await shoppingToWishlist(chosen, oneEach);
      message = n ? `${n} card${n === 1 ? "" : "s"} added to the wishlist.` : "They are all on the wishlist already.";
      await load();
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="decks">
  {#each decks as d (d.id)}
    <button class="pill" class:sel={!off.includes(d.id)} onclick={() => toggle(d.id)}>
      {#if d.commanders[0]?.scryfall_id}<img src={cardImage(d.commanders[0].scryfall_id, "art_crop")} alt="" />{/if}
      {d.name}{d.planned ? " · planned" : ""}
    </button>
  {/each}
</div>
<div class="opts">
  <button class="link" onclick={() => (off = [])}>All decks</button>
  <button class="link" onclick={() => (off = decks.map((d) => d.id))}>None</button>
  <label><input type="checkbox" bind:checked={oneEach} /> One copy of each card</label>
</div>
<p class="muted small">
  {oneEach
    ? "A card several decks use is bought once: you move it between them."
    : "Each deck gets its own copy (two decks with Sol Ring: two Sol Rings)."}
  Real copies you own anywhere count; basic lands left out.
</p>

{#if error}
  <p class="error">{error}</p>
{:else if list}
  <div class="total glass">
    <span><small class="muted">To buy</small><b>{euros(total)}</b></span>
    <span class="muted">{count} card{count === 1 ? "" : "s"}{unpriced ? ` · ${unpriced} without a price` : ""}</span>
  </div>
  {#if list.cards.length}
    <div class="acts">
      <button class="pill" onclick={copy}>Copy as text</button>
      <button class="pill" disabled={busy} onclick={toWishlist}>Add to the wishlist</button>
    </div>
  {/if}
  {#if message}<button class="message" onclick={() => (message = "")}>{message}</button>{/if}
  {#if lastSkip}
    {@const ls = lastSkip}
    <p class="skip-note" role="status">
      {ls.name} left out.
      <button class="link" onclick={() => ((skipped = skipped.filter((x) => x !== ls.id)), (lastSkip = null))}>Undo</button>
    </p>
  {:else if hiddenHere}
    <p class="skip-note muted">
      {hiddenHere} left out (swiped away).
      <button class="link" onclick={() => (skipped = skipped.filter((x) => !list?.cards.some((c) => c.oracle_id === x)))}>Show again</button>
    </p>
  {/if}
  <ul>
    {#each cards as c (c.oracle_id)}
      <li use:swipeAway={() => skip(c.oracle_id, c.name)}>
        <button class="main" onclick={() => (detail = c.oracle_id)}>
          {#if c.scryfall_id}<img src={cardImage(c.scryfall_id, "art_crop")} alt="" loading="lazy" />{/if}
          <span class="txt">
            <span class="nm">{c.qty > 1 ? `${c.qty}× ` : ""}{c.name}</span>
            <small class="muted">{c.decks.join(", ")}{c.wished ? " · on the wishlist" : ""}</small>
          </span>
          <span class="price">{c.price != null ? euros(c.price * c.qty) : "–"}</span>
        </button>
        <button class="cm" onclick={() => openUrl(c.cardmarket_url).catch((e) => (message = String(e)))} aria-label="Cardmarket" title="Cardmarket">
          <ExternalLink size={16} />
        </button>
      </li>
    {:else}
      <li class="muted none">{chosen.length ? "Nothing to buy: you own every card of these decks." : "Choose decks above."}</li>
    {/each}
  </ul>
{/if}

{#if detail}
  <CardDetailView
    oracleId={detail}
    scryfallId={list?.cards.find((c) => c.oracle_id === detail)?.scryfall_id ?? null}
    list={list?.cards.map((c) => c.oracle_id) ?? []}
    printingFor={(o) => list?.cards.find((c) => c.oracle_id === o)?.scryfall_id ?? null}
    onclose={() => (detail = null)}
  />
{/if}

<style>
  .skip-note {
    font-size: 14px;
    margin: 6px 2px;
  }
  .decks {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .decks .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    opacity: 0.6;
  }
  .decks .pill.sel {
    opacity: 1;
    background: color-mix(in srgb, var(--a1) 20%, transparent);
    border-color: color-mix(in srgb, var(--a1) 65%, transparent);
  }
  .decks img {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    object-fit: cover;
  }
  .opts {
    display: flex;
    align-items: center;
    gap: 14px;
    margin: 10px 0 0;
    flex-wrap: wrap;
  }
  .opts label {
    display: flex;
    gap: 6px;
    align-items: center;
    margin-left: auto;
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--a1);
    cursor: pointer;
  }
  .small {
    font-size: 13px;
    margin: 6px 0 12px;
  }
  .total {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    border-radius: 16px;
    padding: 12px 16px;
  }
  .total > span:first-child {
    display: flex;
    flex-direction: column;
  }
  .total b {
    font-size: 26px;
  }
  .acts {
    display: flex;
    gap: 8px;
    margin: 10px 0;
  }
  .acts .pill {
    cursor: pointer;
  }
  .message {
    display: block;
    background: none;
    border: none;
    color: var(--a1);
    padding: 0;
    margin: 0 0 8px;
    text-align: left;
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 6px;
    border-bottom: 1px solid var(--edge);
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    background: none;
    border: none;
    border-radius: 0;
    padding: 8px 0;
    text-align: left;
    color: var(--text);
    cursor: pointer;
  }
  .main img {
    width: 52px;
    height: 38px;
    border-radius: 6px;
    object-fit: cover;
    flex: none;
  }
  .txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .nm,
  .txt small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .txt small {
    font-size: 12px;
  }
  .price {
    white-space: nowrap;
    font-weight: 600;
  }
  .cm {
    background: none;
    border: none;
    color: var(--muted);
    padding: 8px;
    cursor: pointer;
  }
  .none {
    padding: 14px 0;
    border: none;
  }
  .error {
    color: var(--danger);
  }
</style>
