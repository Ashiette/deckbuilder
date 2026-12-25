<script lang="ts">
  // A Collection card beside the grid (round 38): tablet upright = the whole card (never cropped) over
  // its details; phone sideways = the card on the left, details on the right; PC = the art coming in
  // from the window's edge with the details at the bottom (like the deck screen). Your copies and
  // where they are, the price, Wishlist / Proxy / All details. Swipe left or right (and up or down on
  // the tablet) for the next or previous card.
  import { cn, textFaces, typeLine } from "$lib/cardnames.svelte";
  import X from "@lucide/svelte/icons/x";
  import { t } from "$lib/i18n";
  const tc = t.collection;
  import Info from "@lucide/svelte/icons/info";
  import ImageIcon from "@lucide/svelte/icons/image";
  import { prefs } from "$lib/prefs.svelte";
  import Heart from "@lucide/svelte/icons/heart";
  import Printer from "@lucide/svelte/icons/printer";
  import Package from "@lucide/svelte/icons/package";
  import Layers from "@lucide/svelte/icons/layers";
  import Hammer from "@lucide/svelte/icons/hammer";
  import { buildDeckWith } from "$lib/buildwith.svelte";
  import { addToProxies, addToWishlist, cardDetail, cardImage, proxyLang, type CardDetail, type CollectionEntry } from "$lib/api";
  import ManaCost from "$lib/ManaCost.svelte";
  import RulesText from "$lib/RulesText.svelte";
  import { preload } from "$lib/images";
  import { cardSwipe } from "$lib/cardswipe";
  import { capitalise, rarityGroup } from "$lib/grouping";
  import { euros } from "$lib/euros";

  let {
    entry,
    layout,
    closable,
    onclose,
    ondetails,
    can,
    step,
    neighbours = [],
    keys = false,
  }: {
    entry: CollectionEntry;
    layout: "card" | "side" | "bleed";
    closable: boolean;
    onclose: () => void;
    ondetails: (oracleId: string) => void;
    can: (dir: 1 | -1) => boolean;
    step: (dir: 1 | -1) => void;
    neighbours?: CollectionEntry[];
    /** Show the keyboard keys under the details (PC with a mouse). */
    keys?: boolean;
  } = $props();
  // Settings › Cards (Collection): on the PC the art comes in from the edge, or the whole card shows
  // as on the tablet; the tablet and the phone sideways always show the whole card (round 38).
  const look = $derived(prefs.card("collection"));
  const shape = $derived(layout === "bleed" && look.picture === "card" ? "card" : layout);

  let details = $state<Record<string, CardDetail>>({});
  const d = $derived(details[entry.oracle_id]);
  $effect(() => {
    for (const e of [entry, ...neighbours]) {
      if (e !== entry) preload(cardImage(e.scryfall_id, shape === "bleed" ? "art_crop" : "normal"));
      if (!details[e.oracle_id]) cardDetail(e.oracle_id)
          .then((x) => {
            details[e.oracle_id] = x;
          })
          .catch(() => {});
    }
  });
  const stats = $derived.by(() => {
    if (!d) return null;
    const f = d.faces[0] ?? d;
    if (d.power !== null || f.power) return `${d.power ?? f.power} / ${d.toughness ?? f.toughness}`;
    if (d.loyalty ?? f.loyalty) return tc.loyalty(String(d.loyalty ?? f.loyalty));
    if (d.defense) return tc.defence(d.defense);
    return null;
  });
  const copies = $derived(d?.copies ?? []);

  let message = $state("");
  $effect(() => {
    void entry.oracle_id;
    message = "";
  });
  async function quick(f: () => Promise<unknown>, done: string) {
    try {
      await f();
      message = done;
    } catch (e) {
      message = String(e);
    }
  }
</script>

<div class="pane {shape}" role="group" aria-label={cn(entry.name, entry.oracle_id)} use:cardSwipe={{ vertical: layout === "card", horizontal: true, can, step }}>
  {#if shape === "bleed"}
    <div class="art"><img src={cardImage(entry.scryfall_id, "art_crop")} alt="" /></div>
  {:else}
    <img class="card" src={cardImage(entry.scryfall_id, "normal")} alt={cn(entry.name, entry.oracle_id)} />
  {/if}
  <div class="tools">
    {#if layout === "bleed"}
      <button class="round" onclick={() => prefs.setCard("collection", { picture: shape === "bleed" ? "card" : "art" })} aria-label={shape === "bleed" ? tc.showWhole : tc.showArt} title={shape === "bleed" ? tc.theWhole : tc.theArt}><ImageIcon size={18} /></button>
    {/if}
    {#if closable}<button class="round" onclick={onclose} aria-label={t.common.close}><X size={18} /></button>{/if}
  </div>
  <div class="info" class:glass={shape === "bleed"}>
    <div class="name">
      <strong>{cn(entry.name, entry.oracle_id)}</strong>
      <ManaCost cost={entry.mana_cost} />
    </div>
    <div class="type">
      <span>{typeLine(entry.type_line, d)} · {tc.rarities[rarityGroup(entry.rarity)] ?? capitalise(rarityGroup(entry.rarity))}</span>
      {#if stats}<span class="pt">{stats}</span>{/if}
    </div>
    {#if look.details === "brief"}
      <!-- Settings › Cards: only the picture; the text is in All details. -->
    {:else if d}
      {#each textFaces(d) as f, fi (fi)}
        {#if d.faces.length > 1}<p class="face">{f.name}</p>{/if}
        <RulesText text={f.oracle_text} />
      {/each}
    {:else}
      <RulesText text={entry.oracle_text} />
    {/if}
    <div class="copies-head">
      <span>{tc.yourCopies}</span>
      <small>{entry.qty}{entry.proxies ? ` + ${tc.proxies(entry.proxies)}` : ""}{entry.price_eur ? ` · ${euros(entry.price_eur)}` : ""}</small>
    </div>
    {#each copies as c (c.copy_id)}
      <div class="copy">
        <span class="k">{#if c.location_kind === "deck"}<Layers size={15} />{:else}<Package size={15} />{/if}</span>
        <span class="where">
          {c.location_kind === "deck" ? tc.inDeck(c.location_name) : c.location_name}
          <small>· {c.qty > 1 ? `${c.qty} × ` : ""}{c.set_name}{c.finish !== "normal" ? ` · ${c.finish}` : ""}{c.is_proxy ? ` · ${tc.proxyTag}` : ""}</small>
        </span>
      </div>
    {/each}
    <div class="acts">
      <button class="pill" onclick={() => quick(() => addToWishlist(entry.oracle_id), tc.addedWishlist(cn(entry.name, entry.oracle_id)))}><Heart size={15} /> {tc.wishlist}</button>
      <button class="pill" onclick={() => quick(() => addToProxies("card", entry.scryfall_id, 1, null, proxyLang()), tc.addedProxies(cn(entry.name, entry.oracle_id)))}><Printer size={15} /> {tc.proxy}</button>
      <button class="pill" onclick={() => ondetails(entry.oracle_id)}><Info size={15} /> {tc.allDetails}</button>
      {#if d?.can_lead}<button class="pill" title={tc.buildDeckTitle} onclick={() => buildDeckWith(entry.oracle_id)}><Hammer size={15} /> {tc.buildDeck}</button>{/if}
    </div>
    {#if message}<p class="msg" role="status">{message}</p>{/if}
  </div>
  {#if keys}
    {@const k = tc.paneKeys}
    <p class="keys"><kbd>←</kbd><kbd>→</kbd><kbd>↑</kbd><kbd>↓</kbd> {k[0]} · <kbd>{t.common.key.enter}</kbd> {k[1]} · <kbd>{t.common.key.esc}</kbd> {k[2]} · <kbd>/</kbd> {k[3]} · <kbd>F</kbd> {k[4]} · <kbd>Ctrl</kbd> <kbd>+</kbd> <kbd>−</kbd> {k[5]}</p>
  {:else if shape !== "bleed" && (can(1) || can(-1))}
    <p class="hint">{tc.swipeHint}</p>
  {/if}
</div>

<style>
  .pane {
    position: relative;
    touch-action: pan-y;
  }
  .card {
    display: block;
    aspect-ratio: 488 / 680;
    border-radius: 4.75% / 3.5%;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
    background: var(--surface);
  }
  .pane.card {
    padding: 16px;
  }
  .pane.card .card {
    width: min(240px, 70%);
    margin: 0 auto 16px;
  }
  .pane.side {
    display: flex;
    gap: 12px;
    padding: 12px;
    align-items: flex-start;
  }
  .pane.side .card {
    width: 42%;
    max-width: 170px;
    flex: none;
  }
  .pane.side .info {
    min-width: 0;
    font-size: 13px;
  }
  .tools {
    position: absolute;
    top: 10px;
    right: 10px;
    z-index: 1;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .side .tools {
    top: 8px;
    right: 8px;
  }
  .side .tools .round {
    width: 36px;
    height: 36px;
  }
  .name {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
  }
  .name strong {
    font-size: 21px;
    font-weight: 600;
  }
  .side .name strong {
    font-size: 18px;
  }
  .side .name {
    padding-right: 40px;
  }
  .type {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    color: var(--muted);
    margin: 4px 0 8px;
  }
  .pt {
    flex: none;
    padding: 2px 10px;
    border: 1px solid var(--edge);
    border-radius: calc(8px * var(--rs));
    color: var(--text);
    font-weight: 600;
  }
  .face {
    font-weight: 600;
    margin: 8px 0 0;
  }
  .copies-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin: 14px 0 4px;
    font-size: 15px;
  }
  .copies-head small,
  .where small {
    color: var(--muted);
    font-size: 13px;
  }
  .copy {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 0;
    border-bottom: 1px solid var(--edge);
    font-size: 14px;
  }
  .copy:last-of-type {
    border-bottom: none;
  }
  .k {
    width: 30px;
    height: 30px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: calc(10px * var(--rs));
    background: var(--glass-strong);
    border: 1px solid var(--edge);
    color: var(--a1);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }
  .acts .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .msg {
    font-size: 13px;
    color: var(--muted);
    margin: 8px 0 0;
  }
  .hint,
  .keys {
    margin: 12px 0 0;
    text-align: center;
    font-size: 12px;
    color: var(--muted);
    line-height: 2;
  }
  kbd {
    font-family: inherit;
    font-size: 11px;
    padding: 1px 6px;
    border-radius: calc(6px * var(--rs));
    border: 1px solid var(--edge);
    background: var(--glass-strong);
    color: var(--text);
  }
  /* PC: the art fills the pane from the window's edge, fading down and towards the grid. */
  .pane.bleed {
    min-height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    padding: 0 20px 16px;
  }
  .bleed .art {
    position: absolute;
    inset: 0 0 25%;
  }
  .bleed .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    -webkit-mask-image: linear-gradient(180deg, #000 50%, transparent), linear-gradient(90deg, transparent, #000 30%);
    -webkit-mask-composite: source-in;
    mask-image: linear-gradient(180deg, #000 50%, transparent), linear-gradient(90deg, transparent, #000 30%);
    mask-composite: intersect;
  }
  .bleed .tools {
    right: 30px;
  }
  .bleed .tools .round {
    background: rgba(0, 0, 0, 0.5);
    color: #fff;
    border-color: rgba(255, 255, 255, 0.25);
  }
  /* Centred in the pane, not wider than a comfortable read. */
  .bleed .info {
    position: relative;
    width: 100%;
    max-width: 560px;
    margin: 200px auto 0;
    padding: 14px 16px;
  }
</style>
