<script lang="ts" module>
  export type WhereCard = {
    oracle_id: string;
    name: string;
    scryfall_id: string;
    /** Copies coming in. */
    qty: number;
    /** Real copies in boxes, and the other decks holding one. */
    in_boxes: number;
    in_decks: string[];
  };
</script>

<script lang="ts">
  // "Where is it?": asked when cards come into a deck ("+ Add card", the + button, an import).
  // Here, in the deck = real copies recorded in it; In a box = the list only (Warren fetches it by
  // hand, nothing moves); I don't have it = the list only, plus the wishlist or the proxy list if
  // ticked; Mixed (several cards) = a choice per card, ticking several at once.
  // The default: "Here" when every other card of the deck is already here (real or proxy),
  // otherwise "I don't have it". "In a box" is never the default.
  import { SvelteSet } from "svelte/reactivity";
  import Sheet from "$lib/Sheet.svelte";
  import { addCardsToDeck, addToProxies, addToWishlist, cardImage, keep, markHere, proxyLang, remember, type DeckView } from "$lib/api";

  type Where = "here" | "box" | "none";

  let {
    deck,
    cards,
    listed = false,
    title = "",
    onclose,
    ondone,
  }: {
    deck: DeckView;
    cards: WhereCard[];
    /** The cards are already on the deck's list (after an import): only where they are is recorded. */
    listed?: boolean;
    title?: string;
    onclose: () => void;
    ondone: (message: string) => void;
  } = $props();

  const incoming = $derived(new Set(cards.map((c) => c.oracle_id)));
  // "Built": every card the deck asks for (other than the ones coming in) is here, real or proxy.
  const built = $derived(
    deck.slots
      .filter((s) => s.board !== "maybe" && !incoming.has(s.oracle_id) && !/^Basic /.test(s.type_line))
      .every((s) => s.here + s.proxies >= s.qty),
  );
  // svelte-ignore state_referenced_locally
  const fallback: Where = built ? "here" : "none";
  let choice = $state<Where | "mixed">(fallback);
  // svelte-ignore state_referenced_locally
  let each = $state<Record<string, Where>>(Object.fromEntries(cards.map((c) => [c.oracle_id, fallback])));
  const ticked = new SvelteSet<string>();
  let wish = $state(remember("whereWish", false));
  let proxy = $state(remember("whereProxy", false));
  let busy = $state(false);
  let error = $state("");

  const total = $derived(cards.reduce((n, c) => n + c.qty, 0));
  const several = $derived(cards.length > 1);
  const final = $derived(cards.map((c) => [c, choice === "mixed" ? each[c.oracle_id] : choice] as const));
  const anyNone = $derived(final.some(([, w]) => w === "none"));
  const LABEL: Record<Where, string> = { here: "Here", box: "In a box", none: "Don't have it" };

  const note = (c: WhereCard) =>
    [c.in_boxes ? `${c.in_boxes} in ${c.in_boxes > 1 ? "boxes" : "a box"}` : "", c.in_decks.length ? `in ${c.in_decks.join(", ")}` : ""].filter(Boolean).join(" · ") ||
    "not in your collection";

  function setTicked(w: Where) {
    for (const o of ticked) each[o] = w;
    ticked.clear();
  }

  async function apply() {
    busy = true;
    error = "";
    try {
      const here = final.filter(([, w]) => w === "here").map(([c]) => c.oracle_id);
      if (!listed) await addCardsToDeck(deck.id, cards.map((c) => [c.oracle_id, c.qty]), here);
      else if (here.length) await markHere(deck.id, here);
      const none = final.filter(([, w]) => w === "none").map(([c]) => c);
      if (none.length) {
        keep("whereWish", wish);
        keep("whereProxy", proxy);
      }
      for (const c of none) {
        if (wish) await addToWishlist(c.oracle_id, c.qty, deck.id);
        if (proxy) await addToProxies("card", c.scryfall_id, c.qty, deck.id, proxyLang());
      }
      const what = several ? `${total} cards` : cards[0].name;
      const parts = [listed ? `${what}: done.` : `${what} added to ${deck.name}.`];
      if (here.length) parts.push(`${here.length === cards.length ? (several ? "All here" : "Here") : `${here.length} here`}.`);
      if (none.length && (wish || proxy)) parts.push(`${none.length} to the ${[wish && "wishlist", proxy && "proxy list"].filter(Boolean).join(" and ")}.`);
      ondone(parts.join(" "));
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<Sheet label="Where is it?" {onclose} width={560}>
  <h3 class="sheet-title">{title || (several ? `Where are these ${total} cards?` : `Where is ${cards[0].name}?`)}</h3>
  {#if !several}
    <div class="one">
      <img src={cardImage(cards[0].scryfall_id, "art_crop")} alt="" />
      <span><strong>{cards[0].name}{cards[0].qty > 1 ? ` ×${cards[0].qty}` : ""}</strong><small class="muted">{note(cards[0])}</small></span>
    </div>
  {/if}

  <div class="choices" role="radiogroup" aria-label="Where">
    <button role="radio" aria-checked={choice === "here"} class:on={choice === "here"} onclick={() => (choice = "here")}>
      <b>Here, in the deck</b><small>Recorded as real cards in {deck.name}</small>
    </button>
    <button role="radio" aria-checked={choice === "box"} class:on={choice === "box"} onclick={() => (choice = "box")}>
      <b>In a box</b><small>Only the list changes: fetch {several ? "them" : "it"} yourself, then “Pull it from box”</small>
    </button>
    <button role="radio" aria-checked={choice === "none"} class:on={choice === "none"} onclick={() => (choice = "none")}>
      <b>I don't have {several ? "them" : "it"}</b><small>Shown as missing</small>
    </button>
    {#if several}
      <button role="radio" aria-checked={choice === "mixed"} class:on={choice === "mixed"} onclick={() => (choice = "mixed")}>
        <b>Mixed</b><small>Choose for each card</small>
      </button>
    {/if}
  </div>

  {#if choice === "mixed"}
    <div class="mixbar">
      <button class="link" onclick={() => (ticked.size === cards.length ? ticked.clear() : cards.forEach((c) => ticked.add(c.oracle_id)))}>
        {ticked.size === cards.length ? "Unselect all" : "Select all"}
      </button>
      <span class="muted small">{ticked.size ? `${ticked.size} ticked →` : "Tick cards, then:"}</span>
      {#each ["here", "box", "none"] as const as w (w)}
        <button class="pill" disabled={!ticked.size} onclick={() => setTicked(w)}>{LABEL[w]}</button>
      {/each}
    </div>
    <ul class="mix">
      {#each cards as c (c.oracle_id)}
        <li>
          <label class:on={ticked.has(c.oracle_id)}>
            <input type="checkbox" checked={ticked.has(c.oracle_id)} onchange={() => (ticked.has(c.oracle_id) ? ticked.delete(c.oracle_id) : ticked.add(c.oracle_id))} />
            <img src={cardImage(c.scryfall_id, "art_crop")} alt="" loading="lazy" />
            <span class="nm"><b>{c.name}{c.qty > 1 ? ` ×${c.qty}` : ""}</b><small class="muted">{note(c)}</small></span>
          </label>
          <span class="tag {each[c.oracle_id]}">{LABEL[each[c.oracle_id]]}</span>
        </li>
      {/each}
    </ul>
  {/if}

  {#if anyNone}
    <div class="extra">
      <label><input type="checkbox" bind:checked={wish} /> Add {choice === "mixed" ? "the ones I don't have" : several ? "them" : "it"} to the wishlist</label>
      <label><input type="checkbox" bind:checked={proxy} /> Add {choice === "mixed" ? "the ones I don't have" : several ? "them" : "it"} to the proxy list</label>
    </div>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
  <div class="sheet-acts">
    <button class="primary" disabled={busy} onclick={apply}>{listed ? "Done" : several ? `Add ${total} cards` : "Add to the deck"}</button>
    <button onclick={onclose}>{listed ? "Later" : "Cancel"}</button>
  </div>
</Sheet>

<style>
  .sheet-title {
    margin: 0 0 10px;
  }
  .sheet-acts {
    display: flex;
    gap: 8px;
    margin-top: 14px;
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--a1);
    text-decoration: underline;
    font: inherit;
    font-size: 14px;
  }
  .error {
    color: var(--danger);
  }
  .one {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-bottom: 12px;
  }
  .one img,
  .mix img {
    width: 56px;
    height: 41px;
    object-fit: cover;
    border-radius: 8px;
    flex: none;
  }
  .one span,
  .nm {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .choices {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .choices button {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    text-align: left;
    padding: 12px 14px;
    border-radius: 14px;
    border: 1px solid var(--edge);
    background: var(--glass);
  }
  .choices button.on {
    border-color: var(--a1);
    background: color-mix(in srgb, var(--a1) 18%, transparent);
  }
  .choices small {
    color: var(--muted);
    font-size: 12.5px;
  }
  .mixbar {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-top: 14px;
    padding: 8px 10px;
    border-radius: 14px;
    border: 1px solid var(--edge);
    background: var(--bg);
  }
  .mix {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .mix li {
    display: flex;
    align-items: center;
    gap: 8px;
    border-bottom: 1px solid var(--edge);
  }
  .mix label {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 0;
    cursor: pointer;
  }
  .nm b {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tag {
    flex: none;
    font-size: 12px;
    padding: 3px 9px;
    border-radius: 999px;
    border: 1px solid var(--edge);
  }
  .tag.here {
    color: var(--win);
  }
  .tag.box {
    color: var(--info);
  }
  .tag.none {
    color: var(--danger);
  }
  .extra {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 14px;
  }
  .small {
    font-size: 12.5px;
  }
</style>
