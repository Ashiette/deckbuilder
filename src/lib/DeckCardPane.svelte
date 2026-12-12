<script lang="ts">
  // A deck's card in the left pane (tablet, phone sideways, PC; round 37): the art at the top fading
  // down, then a panel with the name, cost, type, power/toughness, rules text, flavour and where the
  // copies are. × goes back to the commander. Swipe it up or down (`vertical`) for the next or previous
  // card of the list: it follows the finger, then the next card comes in from the other side.
  import X from "@lucide/svelte/icons/x";
  import Info from "@lucide/svelte/icons/info";
  import { cardDetail, cardImage, type CardDetail, type SlotView } from "$lib/api";
  import ManaCost from "$lib/ManaCost.svelte";
  import RulesText from "$lib/RulesText.svelte";
  import { slotPill, slotWhere } from "$lib/slots";
  import { preload } from "$lib/images";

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
      if (s !== slot) preload(cardImage(s.scryfall_id, "art_crop"));
      if (!details[s.oracle_id]) cardDetail(s.oracle_id).then((x) => (details[s.oracle_id] = x)).catch(() => {});
    }
  });
  const stats = $derived.by(() => {
    if (!d) return null;
    const f = d.faces[0] ?? d;
    if (d.power !== null || f.power) return `${d.power ?? f.power} / ${d.toughness ?? f.toughness}`;
    if (d.loyalty ?? f.loyalty) return `Loyalty ${d.loyalty ?? f.loyalty}`;
    if (d.defense) return `Defence ${d.defense}`;
    return null;
  });

  // ---- Vertical swipe (tablet) ----
  let el: HTMLElement | undefined = $state();
  let start: { x: number; y: number; t: number } | null = null;
  let mode: "undecided" | "drag" | "none" = "none";
  let dy = 0;
  let busy = false;
  const EASE = "cubic-bezier(0.2, 0.8, 0.2, 1)";
  const set = (y: number, animate: boolean, fade = false) => {
    if (!el) return;
    el.style.transition = animate ? `transform 220ms ${EASE}, opacity 220ms` : "none";
    el.style.transform = y ? `translate3d(0, ${y}px, 0)` : "";
    el.style.opacity = fade ? "0" : "";
  };
  function down(e: TouchEvent) {
    mode = "none";
    if (!vertical || busy || e.touches.length !== 1) return;
    if ((e.target as Element).closest("button, a, input")) return;
    start = { x: e.touches[0].clientX, y: e.touches[0].clientY, t: e.timeStamp };
    mode = "undecided";
    dy = 0;
  }
  function move(e: TouchEvent) {
    if (mode === "none" || !start) return;
    const t = e.touches[0];
    const x = t.clientX - start.x;
    const y = t.clientY - start.y;
    if (mode === "undecided") {
      if (Math.abs(x) < 10 && Math.abs(y) < 10) return;
      if (Math.abs(y) < Math.abs(x) * 1.2) return (mode = "none");
      // Only when the pane itself has nothing to scroll that way.
      const sc = el?.parentElement;
      if (sc && ((y < 0 && sc.scrollTop + sc.clientHeight < sc.scrollHeight - 2) || (y > 0 && sc.scrollTop > 0))) return (mode = "none");
      mode = "drag";
      start.y = t.clientY;
    }
    e.preventDefault();
    const raw = t.clientY - start.y;
    dy = can(raw < 0 ? 1 : -1) ? raw : raw * 0.3;
    set(dy, false);
  }
  async function up(e: TouchEvent) {
    if (mode !== "drag" || !start || !el) return (mode = "none");
    mode = "none";
    const h = el.clientHeight;
    const v = dy / Math.max(1, e.timeStamp - start.t);
    const dir: 1 | -1 = dy < 0 ? 1 : -1;
    if (!can(dir) || !(Math.abs(dy) > h / 4 || (Math.abs(v) > 0.4 && Math.abs(dy) > 30))) return set(0, true);
    busy = true;
    set(-dir * h * 0.5, true, true);
    await new Promise((r) => setTimeout(r, 200));
    step(dir);
    set(dir * h * 0.5, false, true);
    el.getBoundingClientRect();
    set(0, true);
    setTimeout(() => (busy = false), 230);
  }
  function nonPassive(node: HTMLElement) {
    node.addEventListener("touchmove", move, { passive: false });
    return { destroy: () => node.removeEventListener("touchmove", move) };
  }
</script>

<div class="pane" class:bleed role="group" aria-label={slot.name} bind:this={el} use:nonPassive ontouchstart={down} ontouchend={up} ontouchcancel={up}>
  <div class="art">
    <img src={cardImage(slot.scryfall_id, "art_crop")} alt={slot.name} />
    {#if closable}<button class="round close" onclick={onclose} aria-label="Back to the commander"><X size={18} /></button>{/if}
  </div>
  <div class="panel glass">
    <div class="name">
      <strong>{slot.name}</strong>
      <ManaCost cost={slot.mana_cost} />
    </div>
    <div class="type">
      <span>{slot.type_line}</span>
      {#if stats}<span class="pt">{stats}</span>{/if}
    </div>
    {#if d}
      {#each d.faces.length ? d.faces : [d] as f, fi (fi)}
        {#if d.faces.length > 1}<p class="face">{f.name}{#if f.type_line} · {f.type_line}{/if}</p>{/if}
        <RulesText text={f.oracle_text} />
      {/each}
      {#if d.flavor_text}<p class="flavour">{d.flavor_text}</p>{/if}
    {/if}
    <div class="where"><span class="status {slot.status}">{slotPill(slot)}</span><small>{slotWhere(slot)}</small></div>
    <small class="credit">{slot.set_code} #{slot.collector_number}{#if slot.artist} · Art: {slot.artist}{/if}</small>
    <button class="pill more" onclick={() => ondetails(slot.oracle_id)}><Info size={15} /> Card details</button>
  </div>
  {#if vertical && (can(1) || can(-1))}<p class="hint">Swipe up or down for the next or previous card</p>{/if}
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
    border-radius: 20px 20px 0 0;
    -webkit-mask-image: linear-gradient(180deg, #000 55%, transparent);
    mask-image: linear-gradient(180deg, #000 55%, transparent);
  }
  .close {
    position: absolute;
    top: 10px;
    right: 10px;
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
    border-radius: 8px;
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
    border-radius: 999px;
    border: 1px solid currentColor;
    white-space: nowrap;
  }
  .status.here {
    color: #3ccf9a;
  }
  .status.proxy {
    color: var(--a1);
  }
  .status.in_box {
    color: #5aa6cf;
  }
  .status.other_deck {
    color: #c9a95e;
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
  .bleed .panel {
    margin: 0 20px 0 0;
    max-height: 70%;
    overflow-y: auto;
  }
</style>
