<script lang="ts">
  // A pool: the more a deck is played, the larger its drop. They push each other; a sideways drag moves one.
  import { untrack } from "svelte";
  import { cardImage } from "$lib/api";
  import { stillMotion } from "$lib/prefs.svelte";
  import type { DecksProps } from "../own.svelte";
  import Art from "../Art.svelte";
  import Stage from "../Stage.svelte";
  import { clamp, finger, loop, need, type Spot } from "../tools";
  import Goo from "./Goo.svelte";

  let { decks, open, hold, named }: DecksProps = $props();
  type Drop = { id: number; x: number; y: number; hx: number; hy: number; vx: number; vy: number; r: number; held: boolean };
  let drops = $state.raw<Drop[]>([]);
  let H = $state(560);
  // On a tablet or PC the pool is as wide as the page, at its real size, and its drops a little larger.
  let room = $state(0);
  const W = $derived(room >= 600 ? room : 412);
  let frame = $state(0);
  /** Where a drop is now (it moves without being replaced). */
  const spot = (o: Drop) => (void frame, { x: o.x - o.r, y: o.y - o.r });
  let awake = 0;
  const planned = $derived(new Set(decks.filter((d) => d.planned).map((d) => d.id)));
  $effect(() => {
    const wide = W > 412, across = W;
    // On a wide page the drops grow until they fill about half of what is seen.
    const area = decks.reduce((n, d) => n + (100 + Math.min(100, d.record.games * 8.4)) ** 2, 0);
    const big = wide ? clamp(Math.sqrt((W * window.innerHeight * 0.52) / Math.max(1, area)), 1, 1.9) : 1;
    const list = decks.map((d) => ({ id: d.id, r: (38 + Math.min(50, d.record.games * 4.2)) * big }));
    untrack(() => {
      // Row after row, then the drops settle by themselves.
      const out: Drop[] = [];
      let x = 0, y = 0, tall = 0, row: Drop[] = [];
      const centre = () => wide && row.forEach((o) => (o.x = o.hx = o.hx + (across - x) / 2 - 8));
      for (const { id, r } of list) {
        if (x + 2 * r + 24 > across) (centre(), (row = []), (x = 0), (y += tall), (tall = 0));
        const was = drops.find((d) => d.id === id), hx = x + r + 16 + (out.length % 3) * 6, hy = y + r + 14;
        const o = was && !wide ? { ...was, r } : { id, r, x: hx, y: hy, hx, hy, vx: 0, vy: 0, held: false };
        out.push(o);
        row.push(o);
        x += 2 * r + 20;
        tall = Math.max(tall, 2 * r + 34);
      }
      centre();
      H = Math.max(wide ? window.innerHeight - 190 : 480, y + tall + 30);
      drops = out;
      for (let i = 0; i < 120; i++) step();
      drops = [...drops];
      awake = 60;
    });
  });
  function step() {
    let moved = 0;
    for (const a of drops) {
      if (a.held) continue;
      a.vx += (a.hx - a.x) * 0.004;
      a.vy += (a.hy - a.y) * 0.004;
      for (const b of drops) {
        if (a === b) continue;
        const dx = a.x - b.x, dy = a.y - b.y, q = Math.hypot(dx, dy) || 1, m = a.r + b.r + 16;
        if (q < m) ((a.vx += (dx / q) * (m - q) * 0.06), (a.vy += (dy / q) * (m - q) * 0.06), (a.hx = clamp(a.hx + (dx / q) * (m - q) * 0.1, a.r + 10, W - 10 - a.r)), (a.hy = clamp(a.hy + (dy / q) * (m - q) * 0.1, a.r + 6, H - 20 - a.r))); // pushed away, it stays there
      }
      if (a.x < a.r + 10) a.vx += (a.r + 10 - a.x) * 0.05;
      if (a.x > W - 10 - a.r) a.vx -= (a.x - W + 10 + a.r) * 0.05;
      if (a.y < a.r + 6) a.vy += (a.r + 6 - a.y) * 0.05;
      if (a.y > H - 20 - a.r) a.vy -= (a.y - H + 20 + a.r) * 0.05;
      a.vx *= 0.9;
      a.vy *= 0.9;
      a.x += a.vx;
      a.y += a.vy;
      moved = Math.max(moved, Math.abs(a.vx) + Math.abs(a.vy));
    }
    return moved;
  }
  // Still water costs nothing: the pool only moves while something in it does.
  let water: ReturnType<typeof loop> | undefined;
  $effect(() => {
    water = loop(() => {
      awake = step() > 0.03 || drops.some((d) => d.held) ? 60 : awake - 1;
      frame++;
    }, () => awake > 0);
    return water.stop;
  });
  const touch = (o: Drop) => ({
    start: () => ((o.held = true), (awake = 60), water?.wake()),
    move: (p: Spot) => ((o.x = clamp(p.x, 20, W - 20)), (o.y = clamp(p.y, 20, H - 20)), frame++),
    end: () => {
      ((o.held = false), (o.hx = o.x), (o.hy = o.y));
      // Without animations the others make room at once.
      if (stillMotion()) for (let i = 0; i < 600 && (step() > 0.03 || i < 5); i++);
      frame++;
    },
    tap: () => ((o.held = false), open(o.id)),
    hold: () => {
      o.held = false;
      const d = decks.find((x) => x.id === o.id);
      if (d) hold(d);
    },
  });
</script>

<div class="own" data-noswipe bind:clientWidth={room}>
  <Stage height={H} width={W}>
    <Goo blobs={drops.map((o) => ({ x: spot(o).x - 9, y: spot(o).y - 9, d: 2 * o.r + 18, fill: planned.has(o.id) ? 'var(--a1)' : 'var(--glass-strong)' }))} />
    {#each drops as o (o.id)}
      {@const d = decks.find((x) => x.id === o.id)}
      {#if d}
        {@const n = need(d)}
        <button class="drop" use:finger={touch(o)} onkeydown={(e) => e.key === "Enter" && open(d.id)} style:width="{2 * o.r}px" style:height="{2 * o.r}px" style:transform="translate({spot(o).x}px, {spot(o).y}px)">
          <span class="pic"><Art of={d.commanders} name={named === d.id ? "deck-art" : undefined} /></span>
          <span class="tag" style:max-width="{Math.max(110, 2 * o.r + 26)}px">{d.name}{#if n.kind !== "here"}<b class={n.kind}>{n.text}</b>{/if}</span>
        </button>
      {/if}
    {/each}
  </Stage>
</div>

<style>
  .drop {
    position: absolute;
    left: 0;
    top: 0;
    touch-action: pan-y;
    will-change: transform;
  }
  .pic {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    overflow: hidden;
  }
  .pic :global(:is(img, art-pair)) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .tag {
    position: absolute;
    left: 50%;
    bottom: -14px;
    transform: translateX(-50%);
    width: max-content;
    padding: 4px 11px;
    border-radius: 15px;
    background: var(--glass);
    color: var(--text);
    font-size: 13.5px;
    font-weight: 700;
    line-height: 1.2;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tag b {
    display: block;
    font-size: 12px;
    font-weight: 600;
  }
</style>
