<script lang="ts">
  // The ring is the whole collection, cut by colour: turned, it changes colour.
  import { untrack } from "svelte";
  import { locale } from "$lib/i18n";
  import type { CollectionProps } from "../own.svelte";
  import Sections from "../Sections.svelte";
  import Stage from "../Stage.svelte";
  import { entrance, finger, TAU, tween, wrap } from "../tools";
  import { arc, click, tick, turner } from "./turner";

  let { piles, open, hold }: CollectionProps = $props();
  const CX = 206, CY = 190, R = 146;
  const total = $derived(Math.max(1, piles.reduce((n, p) => n + p.n, 0)));
  // A colour with few cards still has room for a finger.
  const spans = $derived.by(() => {
    const w = piles.map((p) => Math.max(0.035, p.n / total)), sum = w.reduce((a, b) => a + b, 0);
    let a = 0;
    return w.map((x) => [a, (a += (x / sum) * TAU)] as [number, number]);
  });
  const middle = (i: number) => (spans[i][0] + spans[i][1]) / 2;
  let turn = $state(untrack(() => (spans.length ? -middle(0) : 0)));
  let born = $state(1);
  const at = $derived.by(() => {
    const a = ((-turn % TAU) + TAU) % TAU;
    return Math.max(0, spans.findIndex(([x, y]) => a >= x && a < y));
  });
  const pile = $derived(piles[at]);
  let was = -1;
  $effect(() => {
    if (was >= 0 && at !== was) click();
    was = at;
  });
  let going: { stop: () => void } | null = null, from = 0;
  function to(i: number) {
    const a = turn, by = wrap(-middle(i) - turn);
    going?.stop();
    going = tween(520, (k) => (turn = a + by * k));
  }
  const touch = turner(CX, CY, {
    start: () => (going?.stop(), (from = turn)),
    turn: (s) => (turn = from + s),
    end: () => to(at),
    tap: (p) => {
      const a = (((Math.atan2(p.x - CX, CY - p.y) - turn) % TAU) + TAU) % TAU, i = spans.findIndex(([x, y]) => a >= x && a < y);
      if (i >= 0) to(i);
    },
  });
</script>

<div class="own split" use:entrance={() => void tween(900, (k) => (born = k))}>
  <div class="draw"><Stage height={372} max={1.1}>
    <div class="ring" use:finger={touch} data-noswipe>
      <svg width="412" height="372" fill="none" aria-hidden="true">
        <g style:transform="rotate({turn}rad)" style:transform-origin="{CX}px {CY}px">
          {#each piles as p, i (p.key)}
            {@const a = spans[i][0] + 0.02}
            {@const len = Math.max(0.01, (spans[i][1] - spans[i][0] - 0.04) * born)}
            <path d={arc(CX, CY, R, a, a + len)} stroke={p.colour} stroke-width={i === at ? 30 : 14} />
            {#each { length: Math.max(2, Math.round((spans[i][1] - spans[i][0]) * 14)) } as _, k (k)}<line {...tick(CX, CY, a + (len * k) / Math.max(1, Math.round((spans[i][1] - spans[i][0]) * 14) - 1), R - 28, R - 22)} stroke={i === at ? "var(--text)" : "var(--muted)"} stroke-width="1.3" />{/each}
          {/each}
        </g>
        <circle cx={CX} cy={CY} r="104" stroke="var(--line-strong)" />
        <path d="M{CX} {CY - R - 18}l-7 -12h14Z" fill="var(--fill)" />
      </svg>
      {#each piles as p, i (p.key)}<button class="sr" aria-label="{p.name}: {p.n}" aria-pressed={i === at} onfocus={() => to(i)}></button>{/each}
    </div>
    <div class="mid"><strong>{pile.n.toLocaleString(locale)}</strong><span>{pile.name}</span></div>
  </Stage></div>
  <div class="grid"><Sections parts={pile.parts} {piles} on={[pile.key]} pick={(k) => to(piles.findIndex((p) => p.key === k))} {open} {hold} enter={{ opacity: 0, transformOrigin: "50% -300px", transform: "rotate(16deg)" }} step={36} /></div>
</div>

<style>
  .ring {
    position: absolute;
    inset: 0;
    touch-action: pan-y;
  }
  svg {
    position: absolute;
  }
  path {
    transition: stroke-width 0.25s;
  }
  .mid {
    position: absolute;
    left: 106px;
    top: 144px;
    width: 200px;
    text-align: center;
    pointer-events: none;
  }
  .mid strong {
    display: block;
    font-size: 48px;
    font-weight: 600;
    line-height: 1.05;
    font-variant-numeric: tabular-nums;
  }
  .mid span {
    font-size: 19px;
    font-weight: 600;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    pointer-events: none;
  }
  .grid {
    min-width: 0;
  }
</style>
