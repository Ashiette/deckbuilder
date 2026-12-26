<script lang="ts">
  // The colours turn round the total; under them the cards turn like a wheel, type by type, from mythic to common
  // (several colours: guild by guild, shard by shard). The words between the two go straight to a type or a guild.
  import { cardImage } from "$lib/api";
  import { cn } from "$lib/cardnames.svelte";
  import { locale, t } from "$lib/i18n";
  import { untrack } from "svelte";
  import { screen } from "$lib/size.svelte";
  import { own, type CollectionProps } from "../own.svelte";
  import Turn from "../Turn.svelte";
  import Stage from "../Stage.svelte";
  import { animate, clamp, finger, out, TAU, tween, wrap, type Spot } from "../tools";
  import { capitalise, rarityGroup } from "$lib/grouping";
  import Chips from "../Chips.svelte";
  import Moon from "./Moon.svelte";

  let { piles, open, hold }: CollectionProps = $props();
  const CX = 206, CY = 124, R = 92, FY = 786, FR = 622, STEP = 0.262;
  let key = $state("");
  const at = $derived(Math.max(0, piles.findIndex((p) => p.key === key)));
  const pile = $derived(piles[at] ?? null);
  const most = $derived(Math.max(1, ...piles.map((p) => p.n)));
  let turn = $state(0);
  let pos = $state(0);
  let midEl: HTMLElement | undefined = $state();
  let round: { stop: () => void } | null = null, fan: { stop: () => void } | null = null;
  function show(i: number, first = false) {
    key = piles[i].key;
    const from = turn, by = wrap(-(i / piles.length) * TAU - turn);
    round?.stop();
    round = tween(first ? 1 : 800, (k) => (turn = from + by * k), out);
    const rest = Math.min(2, piles[i].cards.length - 1);
    fan?.stop();
    fan = tween(900, (k) => (pos = rest - 4.5 * (1 - k)), out);
    animate(midEl, [{ opacity: 0, transform: "scale(.8)" }, {}], { duration: 360 });
    show2(Math.max(0, rest));
  }
  $effect(() => {
    if (!key && piles.length) untrack(() => show(0, true));
  });
  // Only the cards in sight are drawn: a colour can have hundreds.
  const near = $derived(pile ? pile.cards.map((c, j) => ({ c, j })).slice(Math.max(0, Math.floor(pos) - 4), Math.max(0, Math.floor(pos) + 6)) : []);
  let from = 0, a0 = 0;
  const angle = (p: Spot) => Math.atan2(p.x - 206, FY - p.y);
  const goTo = (to: number) => {
    const was = pos, end = clamp(Math.round(to), 0, (pile?.cards.length ?? 1) - 1);
    fan?.stop();
    fan = tween(560, (k) => (pos = was + (end - was) * k), out);
  };
  /** Beside the wheel, the pane shows the card in the middle. */
  const show2 = (j: number) => screen.panes && pile && open(pile.cards[j].oracle_id, pile.cards.map((c) => c.oracle_id));
  // The arrows chose another card: the wheel turns to it.
  $effect(() => {
    const o = own.card;
    if (!o) return;
    untrack(() => {
      const j = pile?.cards.findIndex((c) => c.oracle_id === o) ?? -1;
      if (j >= 0 && j !== Math.round(pos)) goTo(j);
    });
  });
  // Where each guild and each type starts on the wheel.
  const marks = $derived.by(() => {
    let i = 0;
    return (pile?.parts ?? []).flatMap((p) => p.dividers.map((d) => ({ part: p, d, at: (i += d.cards.length) - d.cards.length })));
  });
  const here = $derived([...marks].reverse().find((m) => m.at <= Math.round(pos)) ?? marks[0] ?? null);
  const now = $derived(pile?.cards[clamp(Math.round(pos), 0, pile.cards.length - 1)] ?? null);
  const jump = (m: { at: number } | undefined) => m && (goTo(m.at), show2(m.at));
  const cardAt = (p: Spot) => clamp(Math.round(pos + angle(p) / STEP), 0, (pile?.cards.length ?? 1) - 1);
  const step = (d: number) => {
    const j = clamp(Math.round(pos) + d, 0, (pile?.cards.length ?? 1) - 1);
    goTo(j), show2(j);
  };
  const touch = {
    start: (p: Spot) => (fan?.stop(), (from = pos), (a0 = angle(p))),
    move: (p: Spot) => (pos = clamp(from - ((angle(p) - a0) / STEP) * 1.15, -0.4, (pile?.cards.length ?? 1) - 0.6)),
    end: (p: { vx: number }) => goTo(pos - p.vx * 0.16),
    tap: (p: Spot) => {
      const j = cardAt(p);
      if (!pile) return;
      if (j === Math.round(pos)) open(pile.cards[j].oracle_id, pile.cards.map((c) => c.oracle_id));
      else goTo(j), show2(j);
    },
    hold: (p: Spot) => pile && hold(pile.cards[cardAt(p)]),
  };
</script>

<div class="own fanned">
  <Stage height={250} max={1}>
    <svg width="412" height="250" fill="none" aria-hidden="true"><circle cx={CX} cy={CY} r={R} stroke="var(--line-strong)" stroke-width="1.5" /></svg>
    {#each piles as p, i (p.key)}
      {@const a = -Math.PI / 2 + (i / piles.length) * TAU + turn}
      <button class="col" class:on={i === at} aria-pressed={i === at} aria-label="{p.name}: {p.n}" style:left="{CX + Math.cos(a) * R}px" style:top="{CY + Math.sin(a) * R}px" onclick={() => show(i)}><span><Moon size={Math.round(30 + 26 * (p.n / most))} share={1} fill={p.colour} shade={0.3} /></span></button>
    {/each}
    {#if pile}<div class="mid" bind:this={midEl}><strong>{pile.n.toLocaleString(locale)}</strong><span>{pile.name}</span></div>{/if}
  </Stage>
  {#if pile && pile.parts.length > 1}<Chips items={pile.parts.map((p) => ({ key: p.key, label: p.label, n: p.count, symbols: p.symbols }))} on={here?.part.key ?? ""} go={(k) => jump(marks.find((m) => m.part.key === k))} />{/if}
  {#if here}<Chips items={here.part.dividers.map((d) => ({ key: d.key, label: d.label, n: d.count }))} on={here.d.key} go={(k) => jump(marks.find((m) => m.part === here.part && m.d.key === k))} />{/if}
  <Stage height={384} max={1}>
    <div class="fan" use:finger={touch} data-noswipe>
      {#each near as { c, j } (c.oracle_id)}
        {@const a = (j - pos) * STEP}
        {@const k = Math.abs(j - pos)}
        <button
          class="card"
          style:transform="translate({206 + Math.sin(a) * FR - 108}px, {FY - Math.cos(a) * FR - 151}px) rotate({a}rad) scale({1 - Math.min(0.14, k * 0.08)})"
          style:z-index={20 - Math.round(k * 2)}
          style:visibility={k > (screen.panes ? 3.4 : 2.7) ? "hidden" : undefined}
          aria-label={cn(c.name, c.oracle_id)}
          onkeydown={(e) => e.key === "Enter" && open(c.oracle_id, pile!.cards.map((x) => x.oracle_id))}><img src={cardImage(c.scryfall_id, "normal")} alt="" draggable="false" />{#if c.qty > 1}<b>×{c.qty}</b>{/if}</button
        >
      {/each}
    </div>
    {#if pile}<p>{#if now}<i class="gem {rarityGroup(now.rarity)}"></i>{capitalise(t.own.rarity[rarityGroup(now.rarity)])} · {/if}{t.own.cardOf(Math.round(clamp(pos, 0, pile.cards.length - 1)) + 1, pile.cards.length)}</p>{/if}
  </Stage>
  {#if pile}<Turn cards {step} at={Math.round(clamp(pos, 0, pile.cards.length - 1))} n={pile.cards.length} />{/if}
</div>

<style>
  .fanned {
    overflow: clip;
  }
  svg {
    position: absolute;
    left: 0;
    top: 0;
  }
  .col {
    position: absolute;
    width: 60px;
    height: 60px;
    margin: -30px;
    display: grid;
    place-items: center;
  }
  .col span {
    border-radius: 50%;
    transition: scale 0.4s;
  }
  .col.on span {
    scale: 1.3;
    box-shadow: 0 0 0 3px var(--bg), 0 0 0 4.5px var(--fill);
  }
  .mid {
    position: absolute;
    left: 126px;
    top: 88px;
    width: 160px;
    text-align: center;
    pointer-events: none;
  }
  .mid strong {
    display: block;
    font-size: 36px;
    font-weight: 600;
    letter-spacing: -0.04em;
    line-height: 1;
    font-variant-numeric: tabular-nums;
  }
  .mid span {
    font-size: 18px;
    font-weight: 600;
  }
  .fan {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: 346px;
    overflow: hidden;
    touch-action: pan-y;
  }
  /* A wide page has room for more of them. */
  :global(.panes) .fan {
    overflow: visible;
  }
  .card {
    position: absolute;
    left: 0;
    top: 0;
    width: 216px;
    height: 302px;
  }
  .card img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
    border-radius: 5% / 3.6%;
    pointer-events: none;
  }
  .card b {
    position: absolute;
    right: 10px;
    top: 30px;
    padding: 2px 9px;
    border-radius: 12px;
    background: var(--fill);
    color: var(--on-accent);
  }
  .gem {
    display: inline-block;
    width: 9px;
    height: 9px;
    margin-right: 6px;
    border-radius: 50%;
    background: #6d6d6d;
  }
  .gem.mythic {
    background: #f06a2c;
  }
  .gem.rare {
    background: #e0b64a;
  }
  .gem.uncommon {
    background: #b9c6d4;
  }
  p {
    position: absolute;
    left: 0;
    right: 0;
    top: 352px;
    margin: 0;
    text-align: center;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
</style>
