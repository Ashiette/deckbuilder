<script lang="ts">
  // A pool: the more a deck is played, the larger its drop. They push each other; a sideways drag moves one.
  import { untrack } from "svelte";
  import { cardImage } from "$lib/api";
  import { t } from "$lib/i18n";
  import type { DecksProps } from "../own.svelte";
  import Stage from "../Stage.svelte";
  import { artOf, clamp, finger, loop, need, type Spot } from "../tools";
  import Goo from "./Goo.svelte";

  let { decks, open, hold, named }: DecksProps = $props();
  type Drop = { id: number; x: number; y: number; hx: number; hy: number; vx: number; vy: number; r: number; held: boolean };
  let drops = $state.raw<Drop[]>([]);
  let H = $state(560);
  let awake = 0;
  $effect(() => {
    const list = decks.map((d) => ({ id: d.id, r: 38 + Math.min(50, d.record.games * 4.2) }));
    untrack(() => {
      // Row after row, then the drops settle by themselves.
      const out: Drop[] = [];
      let x = 0, y = 0, tall = 0;
      for (const { id, r } of list) {
        if (x + 2 * r + 24 > 412) ((x = 0), (y += tall), (tall = 0));
        const was = drops.find((d) => d.id === id), hx = x + r + 16 + (out.length % 3) * 6, hy = y + r + 14;
        out.push(was ? { ...was, r } : { id, r, x: hx, y: hy, hx, hy, vx: 0, vy: 0, held: false });
        x += 2 * r + 20;
        tall = Math.max(tall, 2 * r + 34);
      }
      H = Math.max(480, y + tall + 30);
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
        if (q < m) ((a.vx += (dx / q) * (m - q) * 0.06), (a.vy += (dy / q) * (m - q) * 0.06));
      }
      if (a.x < a.r + 10) a.vx += (a.r + 10 - a.x) * 0.05;
      if (a.x > 402 - a.r) a.vx -= (a.x - 402 + a.r) * 0.05;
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
  $effect(() =>
    loop(() => {
      if (awake <= 0) return;
      awake = step() > 0.03 || drops.some((d) => d.held) ? 60 : awake - 1;
      drops = [...drops];
    }),
  );
  const touch = (o: Drop) => ({
    start: () => ((o.held = true), (awake = 60)),
    move: (p: Spot) => ((o.x = clamp(p.x, 20, 392)), (o.y = clamp(p.y, 20, H - 20))),
    end: () => ((o.held = false), (o.hx = o.x), (o.hy = o.y)),
    tap: () => ((o.held = false), open(o.id)),
    hold: () => {
      o.held = false;
      const d = decks.find((x) => x.id === o.id);
      if (d) hold(d);
    },
  });
</script>

<div class="own" data-noswipe>
  <Stage height={H}>
    <Goo>{#each drops as o (o.id)}<i style="width:{2 * o.r + 18}px;height:{2 * o.r + 18}px;background:var({decks.find((d) => d.id === o.id)?.planned ? '--a1' : '--glass-strong'});transform:translate({o.x - o.r - 9}px,{o.y - o.r - 9}px)"></i>{/each}</Goo>
    {#each drops as o (o.id)}
      {@const d = decks.find((x) => x.id === o.id)}
      {#if d}
        {@const n = need(d)}
        <button class="drop" use:finger={touch(o)} onkeydown={(e) => e.key === "Enter" && open(d.id)} style:width="{2 * o.r}px" style:height="{2 * o.r}px" style:transform="translate({o.x - o.r}px, {o.y - o.r}px)">
          <span class="pic">{#if artOf(d)}<img src={cardImage(artOf(d)!, "art_crop")} alt="" draggable="false" style:view-transition-name={named === d.id ? "deck-art" : undefined} />{/if}</span>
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
  }
  .pic {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    overflow: hidden;
  }
  img {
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
