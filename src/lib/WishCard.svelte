<script lang="ts">
  // A wished card's options (Lists › Wishlist, round 39): in a sheet on the phone, in the pane beside
  // the list elsewhere (the PC shows it under the card's art). How many, Buy first, the printing (any
  // or a chosen one), the deck it is for, Cardmarket (opened in the browser), card details, remove.
  // Swipe it sideways for the next or previous card.
  import { cn } from "$lib/cardnames.svelte";
  import X from "@lucide/svelte/icons/x";
  import { t } from "$lib/i18n";
  const tl = t.lists;
  import Star from "@lucide/svelte/icons/star";
  import Minus from "@lucide/svelte/icons/minus";
  import Plus from "@lucide/svelte/icons/plus";
  import Info from "@lucide/svelte/icons/info";
  import Trash from "@lucide/svelte/icons/trash-2";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import ShoppingBag from "@lucide/svelte/icons/shopping-bag";
  import BoughtSheet from "$lib/BoughtSheet.svelte";
  import {
    cardImage,
    cardPrintings,
    openUrl,
    removeWishes,
    setWishBuyFirst,
    setWishDeck,
    updateWish,
    type HomeDeck,
    type PrintingChoice,
    type WishEntry,
  } from "$lib/api";
  import { euros } from "$lib/euros";
  import { cardSwipe } from "$lib/cardswipe";
  import { preload } from "$lib/images";

  let {
    entry,
    decks,
    layout,
    closable = false,
    onclose,
    onchanged,
    ondetails,
    can,
    step,
    keys = false,
  }: {
    entry: WishEntry;
    decks: HomeDeck[];
    layout: "sheet" | "pane" | "bleed";
    closable?: boolean;
    onclose?: () => void;
    onchanged: () => void;
    ondetails: (oracleId: string) => void;
    can: (dir: 1 | -1) => boolean;
    step: (dir: 1 | -1) => void;
    keys?: boolean;
  } = $props();

  let message = $state("");
  let printings = $state<PrintingChoice[] | null>(null);
  let choosing = $state(false);
  let buying = $state(false);
  // Another card: close the printings and the message.
  $effect(() => {
    void entry.id;
    choosing = false;
    printings = null;
    message = "";
  });

  const pin = () => (entry.pinned ? entry.scryfall_id : null);
  async function act(what: () => Promise<unknown>) {
    message = "";
    try {
      await what();
      onchanged();
    } catch (e) {
      message = String(e);
    }
  }
  async function showPrintings() {
    choosing = !choosing;
    if (!choosing || printings) return;
    try {
      printings = await cardPrintings(entry.oracle_id);
    } catch (e) {
      message = tl.noPrintings(String(e));
      choosing = false;
    }
  }
  const choose = (p: PrintingChoice | null) => ((choosing = false), act(() => updateWish(entry.id, entry.qty, p?.scryfall_id ?? null)));
  const art = $derived(cardImage(entry.scryfall_id, "art_crop"));
  const picture = $derived(cardImage(entry.scryfall_id, "normal"));
  $effect(() => void preload(layout === "bleed" ? art : picture));
</script>

<div class="wc {layout}" use:cardSwipe={{ vertical: false, horizontal: true, can, step }}>
  {#if layout === "bleed"}
    <div class="art"><img src={art} alt="" /></div>
  {/if}
  {#if closable && layout !== "sheet"}
    <button class="round x" onclick={onclose} aria-label={t.common.close}><X size={18} /></button>
  {/if}
  <div class="info">
    <div class="top">
      {#if layout !== "bleed"}
        <img class="card" src={picture} alt={cn(entry.name, entry.oracle_id)} />
      {/if}
      <div class="what">
        <h3>{cn(entry.name, entry.oracle_id)}</h3>
        <small class="muted">{entry.type_line}</small>
        <b class="price">{entry.price != null ? euros(entry.price) : tl.noPrice}</b>
        <small class="muted">{tl.each(entry.pinned)}</small>
        <span class="qty">
          <span class="muted">{tl.howMany}</span>
          <span class="stepper">
            <button disabled={entry.qty <= 1} onclick={() => act(() => updateWish(entry.id, entry.qty - 1, pin()))} aria-label={tl.oneLess}
              ><Minus size={15} /></button
            >
            <b>{entry.qty}</b>
            <button onclick={() => act(() => updateWish(entry.id, entry.qty + 1, pin()))} aria-label={tl.oneMore}><Plus size={15} /></button>
          </span>
        </span>
      </div>
    </div>

    <label class="trow">
      <span class="star" class:on={entry.buy_first}><Star size={18} /> {tl.buyFirst}</span>
      <input
        class="toggle"
        type="checkbox"
        role="switch"
        checked={entry.buy_first}
        onchange={(e) => act(() => setWishBuyFirst([entry.id], (e.currentTarget as HTMLInputElement).checked))}
      />
    </label>
    <button class="trow" onclick={showPrintings}>
      <span>{tl.printing}</span>
      <span class="muted">{entry.pinned ? `${entry.set_code.toUpperCase()} #${entry.collector_number}` : tl.anyCheapest} <ChevronRight size={15} /></span>
    </button>
    {#if choosing}
      <div class="prints">
        {#if !printings}
          <p class="muted">{tl.gettingPrintings}</p>
        {:else}
          <button class="print" class:on={!entry.pinned} onclick={() => choose(null)}>
            <span class="pt"><strong>{tl.anyPrinting}</strong><small class="muted">{tl.theCheapest}</small></span>
          </button>
          {#each printings as p (p.scryfall_id)}
            <button class="print" class:on={entry.pinned && entry.scryfall_id === p.scryfall_id} onclick={() => choose(p)}>
              <img src={cardImage(p.scryfall_id)} alt="" loading="lazy" />
              <span class="pt">
                <strong>{p.set_code.toUpperCase()} #{p.collector_number}</strong>
                <small class="muted">{p.set_name}{p.owned ? ` · ${tl.owned(p.owned)}` : ""}</small>
              </span>
              <span>{p.price_eur != null ? euros(p.price_eur) : "–"}</span>
            </button>
          {/each}
        {/if}
      </div>
    {/if}
    <label class="trow">
      <span>{tl.forDeckLabel}</span>
      <select
        value={entry.deck_id ?? ""}
        onchange={(e) => {
          const v = (e.currentTarget as HTMLSelectElement).value;
          act(() => setWishDeck(entry.id, v ? Number(v) : null));
        }}
      >
        <option value="">{tl.noDeck}</option>
        {#each decks as d (d.id)}<option value={d.id}>{d.name}{d.planned ? tl.plannedTag : ""}</option>{/each}
      </select>
    </label>

    <div class="acts">
      <button class="primary" onclick={() => openUrl(entry.cardmarket_url).catch((e) => (message = String(e)))}
        ><ExternalLink size={16} /> {tl.openCardmarket}</button
      >
      <button class="pill" onclick={() => (buying = true)}><ShoppingBag size={16} /> {tl.iBought}</button>
      <button class="pill" onclick={() => ondetails(entry.oracle_id)}><Info size={16} /> {tl.cardDetails}</button>
      <button class="pill danger" onclick={() => act(() => removeWishes([entry.id]))}><Trash size={16} /> {tl.remove}</button>
    </div>
    {#if message}<p class="msg">{message}</p>{/if}
    {#if keys}
      <p class="keys muted"><kbd>↑</kbd><kbd>↓</kbd> {tl.cardKeys[0]} · <kbd>S</kbd> {tl.cardKeys[1]} · <kbd>+</kbd><kbd>−</kbd> {tl.cardKeys[2]} · <kbd>{t.common.key.enter}</kbd> {tl.cardKeys[3]} · <kbd>{t.common.key.del}</kbd> {tl.cardKeys[4]}</p>
    {:else if layout !== "sheet"}
      <p class="keys muted">{tl.swipeHint}</p>
    {/if}
  </div>
</div>

{#if buying}
  <BoughtSheet
    name={cn(entry.name, entry.oracle_id)}
    oracleId={entry.oracle_id}
    scryfallId={entry.scryfall_id}
    qty={entry.qty}
    decks={entry.deck_id != null ? [{ id: entry.deck_id, name: entry.deck_name ?? "" }] : []}
    wishId={entry.id}
    onclose={() => (buying = false)}
    ondone={() => ((buying = false), onchanged())}
  />
{/if}

<style>
  .wc {
    position: relative;
    min-height: 100%;
    display: flow-root;
  }
  .wc.pane {
    padding: 16px;
  }
  .wc.bleed {
    padding: 0 18px 18px;
  }
  .art {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: 320px;
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    mask-image: linear-gradient(#000 55%, transparent);
    -webkit-mask-image: linear-gradient(#000 55%, transparent);
  }
  .bleed .info {
    position: relative;
    max-width: 560px;
    margin: 210px auto 0;
    padding: 16px;
    border-radius: calc(22px * var(--rp));
    background: var(--bg2);
    border: 1px solid var(--edge);
  }
  .bleed .x {
    background: rgba(0, 0, 0, 0.5);
    color: #fff;
  }
  .x {
    position: absolute;
    right: 12px;
    top: 12px;
    z-index: 2;
    width: 36px;
    height: 36px;
  }
  .top {
    display: flex;
    gap: 14px;
    align-items: flex-start;
  }
  .pane .top {
    flex-direction: column;
    align-items: stretch;
  }
  .card {
    width: 120px;
    aspect-ratio: 488 / 680;
    border-radius: calc(7px * var(--rs));
    flex: none;
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.4);
  }
  .pane .card {
    width: min(240px, 70%);
    align-self: center;
    border-radius: calc(11px * var(--rs));
    margin-top: 28px;
  }
  .what {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }
  h3 {
    margin: 0;
    font-size: 20px;
    font-weight: 500;
  }
  .price {
    font-size: 24px;
    font-weight: 600;
    margin-top: 10px;
  }
  .what small {
    font-size: 12.5px;
  }
  .qty {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 12px;
    font-size: 14px;
  }
  .trow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    width: 100%;
    padding: 12px 0;
    border: none;
    border-bottom: 1px solid var(--edge);
    border-radius: 0;
    background: none;
    color: var(--text);
    font-size: 15px;
    text-align: left;
  }
  .top + .trow {
    margin-top: 12px;
    border-top: 1px solid var(--edge);
  }
  .trow > span:last-child {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }
  .star {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .star.on :global(svg) {
    color: #e0b64a;
    fill: #e0b64a;
  }
  select {
    max-width: 60%;
    background: var(--glass);
    color: var(--text);
    border: 1px solid var(--edge);
    border-radius: calc(10px * var(--rs));
    padding: 6px 8px;
    font: inherit;
    font-size: 14px;
  }
  .prints {
    max-height: 260px;
    overflow-y: auto;
    padding: 6px 0;
    border-bottom: 1px solid var(--edge);
  }
  .print {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 6px;
    border-radius: calc(10px * var(--rs));
    border: 1px solid transparent;
    background: none;
    color: var(--text);
    text-align: left;
    font-size: 14px;
  }
  .print.on {
    border-color: var(--a1);
  }
  .print img {
    width: 36px;
    border-radius: 3px;
  }
  .pt {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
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
  .danger {
    color: var(--danger);
  }
  .msg {
    color: var(--danger);
    font-size: 13px;
  }
  .keys {
    font-size: 12px;
    text-align: center;
    margin: 16px 0 0;
  }
  kbd {
    font: inherit;
    padding: 0 5px;
    border: 1px solid var(--edge);
    border-radius: calc(5px * var(--rs));
  }
</style>
