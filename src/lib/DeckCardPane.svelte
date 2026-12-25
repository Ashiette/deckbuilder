<script lang="ts">
  // A deck's card in the left pane (tablet, phone sideways, PC; round 37): the art at the top fading
  // down, then a panel with the name, cost, type, power/toughness, rules text, flavour and where the
  // copies are. × goes back to the commander. Swipe it up or down (`vertical`) for the next or previous
  // card of the list: it follows the finger, then the next card comes in from the other side.
  import { cn, flavourOf, textFaces, typeLine } from "$lib/cardnames.svelte";
  import X from "@lucide/svelte/icons/x";
  import { t } from "$lib/i18n";
  const tk = t.deck;
  import Info from "@lucide/svelte/icons/info";
  import ImageIcon from "@lucide/svelte/icons/image";
  import { prefs } from "$lib/prefs.svelte";
  import { cardDetail, cardImage, type CardDetail, type SlotView } from "$lib/api";
  import ManaCost from "$lib/ManaCost.svelte";
  import RulesText from "$lib/RulesText.svelte";
  import { slotPill, slotWhere } from "$lib/slots";
  import { preload } from "$lib/images";
  import { cardSwipe } from "$lib/cardswipe";

  let {
    slot,
    onclose,
    ondetails,
    can,
    step,
    vertical = false,
    neighbours = [],
    bleed = false,
    closable = true,
  }: {
    slot: SlotView;
    onclose: () => void;
    /** The full card details (sheet). */
    ondetails: (oracleId: string) => void;
    /** There is a card that way (1 = next). */
    can: (dir: 1 | -1) => boolean;
    step: (dir: 1 | -1) => void;
    vertical?: boolean;
    /** The previous and next cards: their pictures and details are fetched ahead. */
    neighbours?: SlotView[];
    /** PC (round 23): the art fills the pane from the window's edge, the details sheet sits at the bottom. */
    bleed?: boolean;
    /** × shown (not when the pane shows the commander by default). */
    closable?: boolean;
  } = $props();

  let details = $state<Record<string, CardDetail>>({});
  const d = $derived(details[slot.oracle_id]);
  $effect(() => {
    for (const s of [slot, ...neighbours]) {
      if (s !== slot) preload(cardImage(s.scryfall_id, whole ? "normal" : "art_crop"));
      if (!details[s.oracle_id]) cardDetail(s.oracle_id)
          .then((x) => {
            details[s.oracle_id] = x;
          })
          .catch(() => {});
    }
  });
  // Settings › Cards (Decks): the art or the whole card; all the details or only the picture.
  const look = $derived(prefs.card("decks"));
  const whole = $derived(look.picture === "card");
  const stats = $derived.by(() => {
    if (!d) return null;
    const f = d.faces[0] ?? d;
    if (d.power !== null || f.power) return `${d.power ?? f.power} / ${d.toughness ?? f.toughness}`;
    if (d.loyalty ?? f.loyalty) return tk.loyalty(String(d.loyalty ?? f.loyalty));
    if (d.defense) return tk.defence(d.defense);
    return null;
  });

</script>

<div class="pane" class:bleed role="group" aria-label={cn(slot.name, slot.oracle_id)} use:cardSwipe={{ vertical, can, step }}>
  <div class="art" class:whole>
    {#if whole}
      <img src={cardImage(slot.scryfall_id, "normal")} alt={cn(slot.name, slot.oracle_id)} />
    {:else}
      <img src={cardImage(slot.scryfall_id, "art_crop")} alt={cn(slot.name, slot.oracle_id)} />
    {/if}
    <div class="tools">
      <button class="round" onclick={() => prefs.setCard("decks", { picture: whole ? "art" : "card" })} aria-label={whole ? tk.showArt : tk.showWhole} title={whole ? tk.theArt : tk.theWhole}><ImageIcon size={18} /></button>
      {#if closable}<button class="round" onclick={onclose} aria-label={tk.backToCommander}><X size={18} /></button>{/if}
    </div>
  </div>
  <div class="panel glass">
    <div class="name">
      <strong>{cn(slot.name, slot.oracle_id)}</strong>
      <ManaCost cost={slot.mana_cost} />
    </div>
    <div class="type">
      <span>{typeLine(slot.type_line, d)}</span>
      {#if stats}<span class="pt">{stats}</span>{/if}
    </div>
    {#if d && look.details === "all"}
      {#each textFaces(d) as f, fi (fi)}
        {#if d.faces.length > 1}<p class="face">{f.name}{#if f.type_line} · {f.type_line}{/if}</p>{/if}
        <RulesText text={f.oracle_text} />
      {/each}
      {#if flavourOf(d)}<p class="flavour">{flavourOf(d)}</p>{/if}
    {/if}
    <div class="where"><span class="status {slot.status}">{slotPill(slot)}</span><small>{slotWhere(slot)}</small></div>
    <small class="credit">{slot.set_code} #{slot.collector_number}{#if slot.artist}{tk.artBy(slot.artist)}{/if}</small>
    <button class="pill more" onclick={() => ondetails(slot.oracle_id)}><Info size={15} /> {tk.cardDetails}</button>
  </div>
  {#if vertical && (can(1) || can(-1))}<p class="hint">{tk.swipeVertical}</p>{/if}
</div>

<style>
  .pane {
    position: relative;
    min-height: 100%;
    display: flex;
    flex-direction: column;
    touch-action: pan-y;
  }
  /* The art takes the room the text leaves (at least its own shape), fading down behind the panel. */
  .art {
    position: relative;
    flex: 1 0 auto;
    min-height: 200px;
    margin: 0 0 -70px;
  }
  .art img {
    display: block;
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    border-radius: calc(20px * var(--rp)) calc(20px * var(--rp)) 0 0;
    -webkit-mask-image: linear-gradient(180deg, #000 55%, transparent);
    mask-image: linear-gradient(180deg, #000 55%, transparent);
  }
  /* The whole card: never cropped, at its own shape, above the panel. */
  .art.whole {
    flex: 0 0 auto;
    min-height: 0;
    margin: 0 0 10px;
    padding: 12px 56px 0;
    display: flex;
    justify-content: center;
  }
  .art.whole img {
    position: static;
    width: auto;
    max-width: 100%;
    max-height: 62vh;
    aspect-ratio: 63 / 88;
    border-radius: 4.75% / 3.4%;
    -webkit-mask-image: none;
    mask-image: none;
  }
  .tools {
    position: absolute;
    top: 10px;
    right: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .tools .round {
    background: rgba(0, 0, 0, 0.5);
    color: #fff;
    border-color: rgba(255, 255, 255, 0.25);
  }
  .panel {
    position: relative;
    padding: 14px 16px;
    margin: 0 8px;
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
  .type {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    font-size: 14px;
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
  }
  .flavour {
    font-style: italic;
    color: var(--muted);
    border-top: 1px solid var(--edge);
    padding-top: 8px;
  }
  .where {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 10px 0 4px;
  }
  .status {
    flex: none;
    text-align: center;
    font-size: 12px;
    padding: 2px 10px;
    border-radius: var(--r-pill);
    border: 1px solid currentColor;
    white-space: nowrap;
  }
  .status.here {
    color: var(--st-here);
  }
  .status.proxy {
    color: var(--a1);
  }
  .status.in_box {
    color: var(--st-box);
  }
  .status.other_deck {
    color: var(--st-other);
  }
  .status.missing {
    color: var(--danger);
  }
  .where small,
  .credit {
    font-size: 13px;
    color: var(--muted);
  }
  .more {
    margin-top: 12px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .hint {
    margin: 10px 0 0;
    text-align: center;
    font-size: 12px;
    color: var(--muted);
  }
  /* PC: the art fills the pane, fading down and towards the list; the sheet at the bottom. */
  .pane.bleed {
    height: 100%;
    justify-content: flex-end;
  }
  .bleed .close {
    right: 30px;
  }
  .bleed .art {
    position: absolute;
    inset: 0 0 25%;
    margin: 0;
    min-height: 0;
  }
  .bleed .art img {
    border-radius: 0;
    -webkit-mask-image: linear-gradient(180deg, #000 50%, transparent), linear-gradient(90deg, transparent, #000 30%);
    -webkit-mask-composite: source-in;
    mask-image: linear-gradient(180deg, #000 50%, transparent), linear-gradient(90deg, transparent, #000 30%);
    mask-composite: intersect;
  }
  /* Centred in the pane, not wider than a comfortable read. */
  .bleed .panel {
    margin: 0 auto;
    width: calc(100% - 40px);
    max-width: 560px;
    max-height: 70%;
    overflow-y: auto;
  }
</style>
