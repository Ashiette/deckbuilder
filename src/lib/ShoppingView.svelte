<script lang="ts">
  // Lists › Shopping (round 39): what the chosen decks need that the collection does not have (real copies
  // anywhere count; basic lands and maybeboards left out), at the cheapest printing's Cardmarket price.
  // Each deck gets its own copy unless "One copy of each card" is on (then you move it between decks).
  // Nothing is stored: it is worked out again each time; "All to the wishlist" keeps it.
  // Tap a card: its details on the phone, the pane beside the list elsewhere. Keys: ↑ ↓, Enter, Del, Esc.
  import { cn } from "$lib/cardnames.svelte";
  import { onMount } from "svelte";
  import { t } from "$lib/i18n";
  const tsh = t.shop;
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import Copy from "@lucide/svelte/icons/copy";
  import Heart from "@lucide/svelte/icons/heart";
  import Info from "@lucide/svelte/icons/info";
  import EyeOff from "@lucide/svelte/icons/eye-off";
  import X from "@lucide/svelte/icons/x";
  import ShoppingBag from "@lucide/svelte/icons/shopping-bag";
  import BoughtSheet from "$lib/BoughtSheet.svelte";
  import {
    addToWishlist,
    cardImage,
    deckList,
    keep,
    openUrl,
    remember,
    shoppingList,
    shoppingToWishlist,
    type HomeDeck,
    type ShopCard,
    type ShoppingList,
  } from "$lib/api";
  import { euros } from "$lib/euros";
  import { offerLocalUndo, onDataChanged } from "$lib/undo.svelte";
  import { swipeAway } from "$lib/swipeaway";
  import { cardSwipe } from "$lib/cardswipe";
  import { screen } from "$lib/size.svelte";
  import { tabActive } from "$lib/tabs";
  import { forList, reveal, stepIn } from "$lib/listkeys";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import ListPanes from "$lib/ListPanes.svelte";

  let { shown = true, oncount }: { shown?: boolean; oncount?: (n: number) => void } = $props();
  const active = tabActive();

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
  function skip(c: ShopCard) {
    skipped = [...skipped, c.oracle_id];
    offerLocalUndo(tsh.leftOut(cn(c.name, c.oracle_id)), () => (skipped = skipped.filter((x) => x !== c.oracle_id)));
  }
  const cards = $derived((list?.cards ?? []).filter((c) => !skipped.includes(c.oracle_id)));
  const hiddenHere = $derived((list?.cards.length ?? 0) - cards.length);
  const count = $derived(cards.reduce((n, c) => n + c.qty, 0));
  $effect(() => void (list && oncount?.(count)));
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
      message = tsh.copied;
    } catch (e) {
      message = String(e);
    }
  }
  async function toWishlist() {
    busy = true;
    try {
      const n = await shoppingToWishlist(chosen, oneEach, skipped);
      message = n ? tsh.addedN(n) : tsh.allWished;
      await load();
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }
  async function wishOne(c: ShopCard) {
    try {
      await addToWishlist(c.oracle_id, c.qty);
      message = tsh.added(cn(c.name, c.oracle_id));
      await load();
    } catch (e) {
      message = String(e);
    }
  }

  // "I bought it" on a card.
  let buying = $state<ShopCard | null>(null);

  // The card in the pane (tablet, phone sideways, PC): the one tapped, else the first.
  let focusId = $state<string | null>(null);
  const focus = $derived(cards.find((c) => c.oracle_id === focusId) ?? null);
  const paneCard = $derived(focus ?? cards[0] ?? null);
  const paneAt = $derived(paneCard ? cards.indexOf(paneCard) : -1);
  const can = (d: 1 | -1) => paneAt + d >= 0 && paneAt + d < cards.length;
  function step(d: 1 | -1) {
    if (!can(d)) return;
    focusId = cards[paneAt + d].oracle_id;
    reveal(`[data-shop="${focusId}"]`);
  }
  function tap(c: ShopCard) {
    if (screen.panes) focusId = c.oracle_id;
    else detail = c.oracle_id;
  }

  function keys(e: KeyboardEvent) {
    if (!shown || !active()) return;
    if (e.key === "Escape") {
      if (focusId && !document.querySelector("[role=dialog], .overlay")) focusId = null;
      return;
    }
    if (!forList(e)) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const next = stepIn(cards, focus, e.key === "ArrowDown" ? 1 : -1);
      if (next) (focusId = next.oracle_id), reveal(`[data-shop="${next.oracle_id}"]`);
    } else if (!paneCard) return;
    else if (e.key === "Enter") detail = paneCard.oracle_id;
    else if (e.key === "Delete" || e.key === "Backspace") skip(paneCard);
  }
</script>

<svelte:window onkeydown={keys} />

{#snippet pane()}
  {#if paneCard}
    {@const c = paneCard}
    <div class="pane" use:cardSwipe={{ vertical: false, horizontal: true, can, step }}>
      {#if focusId}<button class="round x" onclick={() => (focusId = null)} aria-label={t.common.close}><X size={18} /></button>{/if}
      {#if c.scryfall_id}<img loading="lazy" decoding="async" class="card" src={cardImage(c.scryfall_id, "normal")} alt={cn(c.name, c.oracle_id)} />{/if}
      <h3>{c.qty > 1 ? `${c.qty}× ` : ""}{cn(c.name, c.oracle_id)}</h3>
      <b class="price">{c.price != null ? euros(c.price * c.qty) : tsh.noPrice}</b>
      <small class="muted">{c.qty > 1 && c.price != null ? tsh.each(euros(c.price)) : ""}{tsh.cheapest}</small>
      <p class="needs"><span class="muted">{tsh.neededBy}</span> {c.decks.join(", ")}</p>
      {#if c.wished}<p class="muted small">{tsh.alreadyWished}</p>{/if}
      <div class="acts">
        <button class="primary" onclick={() => openUrl(c.cardmarket_url).catch((e) => (message = String(e)))}
          ><ExternalLink size={16} /> {tsh.openCardmarket}</button
        >
        {#if c.scryfall_id}<button class="pill" onclick={() => (buying = c)}><ShoppingBag size={16} /> {tsh.iBought}</button>{/if}
        {#if !c.wished}<button class="pill" onclick={() => wishOne(c)}><Heart size={16} /> {tsh.toWishlist}</button>{/if}
        <button class="pill" onclick={() => (detail = c.oracle_id)}><Info size={16} /> {tsh.cardDetails}</button>
        <button class="pill" onclick={() => skip(c)}><EyeOff size={16} /> {tsh.leaveOut}</button>
      </div>
      <p class="keys muted">
        {#if screen.size === "pc" && !screen.finger}<kbd>↑</kbd><kbd>↓</kbd> {tsh.keys[0]} · <kbd>{t.common.key.enter}</kbd> {tsh.keys[1]} · <kbd>{t.common.key.del}</kbd> {tsh.keys[2]}{:else}{tsh.swipeHint}{/if}
      </p>
    </div>
  {:else}
    <p class="muted empty-pane">{tsh.nothingForDecks}</p>
  {/if}
{/snippet}

{#snippet body()}
  <div class="lpanel first">
    <div class="lhead">
      <span class="ltt"><b>{tsh.forDecks}</b><small>{tsh.chosen(chosen.length, decks.length)}</small></span>
      <button class="link" onclick={() => (off = [])}>{tsh.all}</button>
      <span class="muted">·</span>
      <button class="link" onclick={() => (off = decks.map((d) => d.id))}>{tsh.none}</button>
    </div>
    <div class="dchips wrap">
      {#each decks as d (d.id)}
        <button class="dchip" class:on={!off.includes(d.id)} class:off={off.includes(d.id)} onclick={() => toggle(d.id)}>
          {#if d.commanders[0]?.scryfall_id}<img decoding="async" src={cardImage(d.commanders[0].scryfall_id, "art_crop")} alt="" />{/if}
          {d.name}{d.planned ? tsh.planned : ""}
        </button>
      {/each}
    </div>
    <label class="switch">
      <span>
        {tsh.oneEach}
        <small class="muted">
          {oneEach ? tsh.oneEachOn : tsh.oneEachOff}
        </small>
      </span>
      <input class="toggle" type="checkbox" role="switch" bind:checked={oneEach} />
    </label>
  </div>

  {#if error}
    <p class="error">{error}</p>
  {:else if list}
    <div class="lpanel ltotal">
      <span class="lsum">
        <small>{tsh.toBuy(count, unpriced)}</small>
        <b>{euros(total)}</b>
      </span>
      {#if cards.length}
        <button class="lrb" onclick={copy} aria-label={tsh.copyText}><Copy size={16} /></button>
        <button class="primary towish" disabled={busy} onclick={toWishlist}><Heart size={16} /> {tsh.allToWishlist}</button>
      {/if}
    </div>
    {#if message}<button class="msg" onclick={() => (message = "")}>{message}</button>{/if}
    {#if hiddenHere}
      <p class="lnote">
        {tsh.hidden(hiddenHere)}
        <button onclick={() => (skipped = skipped.filter((x) => !list?.cards.some((c) => c.oracle_id === x)))}>{tsh.showAgain}</button>
      </p>
    {/if}
    {#if cards.length}
      <div class="lpanel rows">
        {#each cards as c (c.oracle_id)}
          <div class="lrow" class:sel={screen.panes && paneCard?.oracle_id === c.oracle_id} data-shop={c.oracle_id} use:swipeAway={() => skip(c)}>
            <button class="rowmain" onclick={() => tap(c)}>
              {#if c.scryfall_id}<img class="lth" src={cardImage(c.scryfall_id, "art_crop")} alt="" loading="lazy" />{/if}
              <span class="lt">
                <span>{c.qty > 1 ? `${c.qty}× ` : ""}{cn(c.name, c.oracle_id)}</span>
                <small>{c.decks.join(", ")}{c.wished ? tsh.onWishlist : ""}</small>
              </span>
              <span class="lpr">{c.price != null ? euros(c.price * c.qty) : "–"}</span>
            </button>
            {#if c.scryfall_id}
              <button class="cm" onclick={() => (buying = c)} aria-label={tsh.iBought} title={tsh.iBought}><ShoppingBag size={16} /></button>
            {/if}
            <button class="cm" onclick={() => openUrl(c.cardmarket_url).catch((e) => (message = String(e)))} aria-label="Cardmarket" title="Cardmarket">
              <ExternalLink size={16} />
            </button>
          </div>
        {/each}
      </div>
    {:else}
      <p class="lnote">{tsh.ownAll}</p>
    {/if}
    <p class="lnote foot">{tsh.foot}</p>
  {/if}
{/snippet}

<ListPanes list={body} {pane} />

{#if buying?.scryfall_id}
  {@const b = buying}
  <BoughtSheet
    name={b.name}
    oracleId={b.oracle_id}
    scryfallId={b.scryfall_id ?? ""}
    qty={b.qty}
    decks={b.deck_ids.map((id, i) => ({ id, name: b.decks[i] }))}
    onclose={() => (buying = null)}
    ondone={(m) => ((buying = null), (message = m), load())}
  />
{/if}
{#if detail}<CardDetailView page="lists" oracleId={detail} list={cards.map((c) => c.oracle_id)} onclose={() => (detail = null)} />{/if}

<style>
  .first {
    margin-top: 0;
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--a1);
    font-size: 13px;
  }
  .switch {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-top: 10px;
    padding-top: 10px;
    border-top: 1px solid var(--edge);
    font-size: 15px;
  }
  .switch small {
    display: block;
    font-size: 12px;
  }
  .towish {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 9px 14px;
    font-size: 14px;
  }
  .rows {
    padding-top: 2px;
  }
  .rows .lrow:first-child {
    border-top-color: transparent;
  }
  .rowmain {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    padding: 0;
    color: inherit;
    border-radius: 0;
  }
  .cm {
    background: none;
    border: none;
    color: var(--muted);
    padding: 6px;
  }
  .msg {
    display: block;
    margin: 10px 4px 0;
    background: none;
    border: none;
    padding: 0;
    text-align: left;
    color: var(--win);
    font-size: 13px;
  }
  .error {
    color: var(--danger);
  }
  .foot {
    margin-bottom: 24px;
  }
  .pane {
    position: relative;
    padding: 16px;
    display: flex;
    flex-direction: column;
  }
  .x {
    position: absolute;
    right: 12px;
    top: 12px;
    width: 36px;
    height: 36px;
  }
  .card {
    width: min(240px, 70%);
    aspect-ratio: 488 / 680;
    align-self: center;
    border-radius: calc(11px * var(--rs));
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
    margin: 28px 0 14px;
  }
  h3 {
    margin: 0;
    font-size: 20px;
    font-weight: 500;
  }
  .price {
    font-size: 24px;
    font-weight: 600;
    margin-top: 8px;
  }
  .needs {
    margin: 12px 0 0;
    font-size: 14px;
  }
  .small {
    font-size: 13px;
    margin: 6px 0 0;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 14px;
  }
  .acts button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 9px 14px;
    font-size: 14px;
  }
  .keys {
    font-size: 12px;
    text-align: center;
    margin-top: 16px;
  }
  kbd {
    font: inherit;
    padding: 0 5px;
    border: 1px solid var(--edge);
    border-radius: calc(5px * var(--rs));
  }
  .empty-pane {
    padding: 24px;
    text-align: center;
  }
</style>
