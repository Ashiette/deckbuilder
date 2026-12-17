<script lang="ts">
  // "+ Add card" in a deck: find cards (the ones Warren owns in the deck's colours first, then
  // Scryfall), tick one or several, then "Where is it?" (WhereSheet) says where they are.
  import { onMount } from "svelte";
  import SearchIcon from "@lucide/svelte/icons/search";
  import Check from "@lucide/svelte/icons/check";
  import Sheet from "$lib/Sheet.svelte";
  import { cardImage, ownedInIdentity, searchCards, type DeckView, type Suggestion } from "$lib/api";
  import type { WhereCard } from "$lib/WhereSheet.svelte";

  let { deck, onclose, onnext }: { deck: DeckView; onclose: () => void; onnext: (cards: WhereCard[]) => void } = $props();

  // A deck without a commander yet: any colour.
  const identity = $derived(deck.commanders.length ? deck.color_identity : "WUBRG");
  let owned = $state<Suggestion[]>([]);
  let found = $state<Suggestion[] | null>(null);
  let q = $state("");
  let busy = $state(false);
  let error = $state("");
  let picked = $state<Suggestion[]>([]);
  let input: HTMLInputElement | undefined = $state();

  onMount(async () => {
    input?.focus();
    try {
      owned = await ownedInIdentity(identity);
    } catch (e) {
      error = String(e);
    }
  });

  const words = $derived(q.toLowerCase().split(/\s+/).filter(Boolean));
  const inDeck = $derived(new Map(deck.slots.filter((s) => s.board !== "maybe").map((s) => [s.oracle_id, s.qty])));
  const mine = $derived(words.length ? owned.filter((c) => words.every((w) => c.name.toLowerCase().includes(w))).slice(0, 40) : []);
  // Scryfall's answers, without the cards already listed under "Yours".
  const others = $derived((found ?? []).filter((c) => c.oracle_id && !mine.some((m) => m.oracle_id === c.oracle_id)));

  async function scryfall() {
    if (q.trim().length < 2) return;
    busy = true;
    error = "";
    try {
      found = await searchCards(q.trim(), identity);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  const isPicked = (c: Suggestion) => picked.some((p) => p.oracle_id === c.oracle_id);
  const toggle = (c: Suggestion) => (picked = isPicked(c) ? picked.filter((p) => p.oracle_id !== c.oracle_id) : [...picked, c]);

  function next() {
    onnext(
      picked.map((c) => ({
        oracle_id: c.oracle_id!,
        name: c.name,
        scryfall_id: c.scryfall_id ?? "",
        qty: 1,
        in_boxes: c.in_boxes,
        in_decks: c.in_decks,
      })),
    );
  }
  const where = (c: Suggestion) =>
    c.owned === 0
      ? "Not owned"
      : [c.in_boxes ? `${c.in_boxes} in ${c.in_boxes > 1 ? "boxes" : "a box"}` : "", c.in_decks.length ? `in ${c.in_decks.join(", ")}` : ""].filter(Boolean).join(" · ");
</script>

{#snippet row(c: Suggestion)}
  <li>
    <button class:on={isPicked(c)} onclick={() => toggle(c)}>
      <img src={cardImage(c.scryfall_id ?? "", "art_crop")} alt="" loading="lazy" />
      <span class="nm">
        <b>{c.name}</b>
        <small class="muted">{where(c)}{inDeck.has(c.oracle_id!) ? ` · ×${inDeck.get(c.oracle_id!)} in this deck` : ""}</small>
      </span>
      <span class="tick">{#if isPicked(c)}<Check size={16} />{/if}</span>
    </button>
  </li>
{/snippet}

<Sheet label="Add cards" {onclose} width={560}>
  <h3 class="sheet-title">Add cards to {deck.name}</h3>
  <form class="find" onsubmit={(e) => (e.preventDefault(), scryfall())}>
    <SearchIcon size={16} />
    <input bind:this={input} type="search" bind:value={q} oninput={() => (found = null)} placeholder="Card name" aria-label="Card name" />
  </form>
  {#if words.length}
    {#if mine.length}
      <h4>Yours</h4>
      <ul>{#each mine as c (c.oracle_id)}{@render row(c)}{/each}</ul>
    {:else if owned.length}
      <p class="muted small">None of your cards in these colours matches.</p>
    {/if}
    {#if found === null}
      <button class="pill more" disabled={busy || q.trim().length < 2} onclick={scryfall}><SearchIcon size={15} /> {busy ? "Searching…" : "Search every card (Scryfall)"}</button>
    {:else if others.length}
      <h4>Every card</h4>
      <ul>{#each others as c (c.oracle_id)}{@render row(c)}{/each}</ul>
    {:else}
      <p class="muted small">Scryfall has nothing else in the deck's colours.</p>
    {/if}
  {:else}
    <p class="muted small">Your cards in the deck's colours come first; Enter searches every card.</p>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
  <div class="sheet-acts">
    <button class="primary" disabled={!picked.length} onclick={next}>{picked.length > 1 ? `Next · ${picked.length} cards` : "Next"}</button>
    <button onclick={onclose}>Cancel</button>
  </div>
</Sheet>

<style>
  .sheet-title {
    margin: 0 0 10px;
  }
  .sheet-acts {
    position: sticky;
    bottom: 0;
    display: flex;
    gap: 8px;
    margin-top: 12px;
    padding: 10px 0 4px;
    background: var(--bg);
  }
  .find {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    border-radius: 999px;
    border: 1px solid var(--edge);
    background: var(--glass);
  }
  .find input {
    flex: 1;
    min-width: 0;
    border: none;
    background: none;
    padding: 10px 0;
    font: inherit;
    color: inherit;
    outline: none;
  }
  h4 {
    margin: 14px 0 4px;
    font-size: 13px;
    color: var(--muted);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 6px;
    border: none;
    border-radius: 10px;
    background: none;
    text-align: left;
    color: inherit;
    font: inherit;
  }
  li button.on {
    background: color-mix(in srgb, var(--a1) 16%, transparent);
  }
  img {
    width: 56px;
    height: 41px;
    object-fit: cover;
    border-radius: 8px;
    flex: none;
  }
  .nm {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .nm b {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tick {
    width: 24px;
    height: 24px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 50%;
    border: 1px solid var(--edge);
    color: var(--a1);
  }
  .more {
    margin-top: 12px;
  }
  .small {
    font-size: 12.5px;
  }
  .error {
    color: var(--danger);
  }
</style>
