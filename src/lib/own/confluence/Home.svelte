<script lang="ts">
  // The deck shown is a large drop, the others small ones under it. A tap: the two change places, on opposite
  // curves, and nothing else moves.
  import { untrack } from "svelte";
  import Play from "@lucide/svelte/icons/play";
  import ScanLine from "@lucide/svelte/icons/scan-line";
  import Swords from "@lucide/svelte/icons/swords";
  import type { HomeDeck } from "$lib/api";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import { t } from "$lib/i18n";
  import { press } from "$lib/press";
  import type { HomeProps } from "../own.svelte";
  import Arrows from "../Arrows.svelte";
  import Art from "../Art.svelte";
  import Stage from "../Stage.svelte";
  import { animate, clamp, inOut, need, recordText, tween } from "../tools";
  import Goo from "./Goo.svelte";

  let { decks, sel, select, open, hold, play, live, scan, log }: HomeProps = $props();
  let mid = $state(0);
  let order = $state<number[]>([]);
  let busy = $state(false);
  $effect(() => {
    const ids = decks.map((d) => d.id);
    untrack(() => {
      if (busy) return;
      mid = ids.includes(sel) ? sel : (ids[0] ?? 0);
      const kept = order.filter((i) => ids.includes(i) && i !== mid);
      order = [...kept, ...ids.filter((i) => i !== mid && !kept.includes(i))];
    });
  });
  const of = (id: number) => decks.find((d) => d.id === id);
  const deck = $derived(of(mid) ?? null);
  const said = $derived(deck ? need(deck) : null);
  type Box = { x: number; y: number; w: number; h: number };
  const BIG: Box = { x: 26, y: 4, w: 360, h: 350 };
  let flying = $state.raw<{ up: HomeDeck; down: HomeDeck; a: Box; b: Box } | null>(null);
  let bigEl: HTMLElement | undefined = $state();
  let strip: HTMLElement | undefined = $state();
  let poolEl: HTMLElement | undefined = $state();
  let whatEl: HTMLElement | undefined = $state();
  const wobble = [{ transform: "scale(1.02,.98)" }, { offset: 0.4, transform: "scale(.985,1.02)" }, { transform: "none" }];
  // Each follows a curve, on its own side, and stretches as it goes.
  const along = (p: Box, q: Box, k: number, side: number): Box => {
    const s = 1 + Math.sin(Math.PI * k) * 0.16, w = (p.w + (q.w - p.w) * k) / s, h = (p.h + (q.h - p.h) * k) * s;
    const cx = (p.x + p.w / 2) * (1 - k) + (q.x + q.w / 2) * k + side * Math.sin(Math.PI * k) * 62, cy = (p.y + p.h / 2) * (1 - k) + (q.y + q.h / 2) * k;
    return { x: cx - w / 2, y: cy - h / 2, w, h };
  };
  async function swap(j: number, e: MouseEvent) {
    const up = of(order[j]), down = deck, stage = poolEl?.closest<HTMLElement>("[data-stage]");
    if (busy || !up || !down || !stage) return;
    busy = true;
    const s = stage.getBoundingClientRect(), r = (e.currentTarget as HTMLElement).getBoundingClientRect(), k = s.width / Number(stage.dataset.stage);
    const from: Box = { x: (r.left - s.left) / k, y: (r.top - s.top) / k, w: r.width / k, h: r.height / k }, side = from.x < 176 ? -1 : 1;
    order[j] = down.id;
    mid = up.id;
    select(up.id);
    animate(whatEl, [{ opacity: 0, transform: "translateY(12px)" }, {}], { duration: 420, delay: 260 });
    await tween(820, (q) => (flying = { up, down, a: along(from, BIG, q, side), b: along(BIG, from, clamp(q * 1.06, 0, 1), -side) }), inOut).done;
    flying = null;
    busy = false;
    animate(bigEl, wobble, { duration: 520 });
    animate(poolEl?.querySelectorAll("button")[j], [{ transform: "scale(1.18,.86)" }, { offset: 0.5, transform: "scale(.93,1.07)" }, { transform: "none" }], { duration: 460 });
  }
</script>

<div class="own">
  <Stage height={716} cut={370} beside={390}>
    <Goo blobs={[{ x: -90, y: -130, d: 330, fill: 'var(--glass-strong)' }, { x: 276, y: 222, d: 170, fill: 'var(--a1)' }, { x: 352, y: 356, d: 90, fill: 'var(--a1)' }]} />
    <button class="blob" bind:this={bigEl} style:visibility={flying ? "hidden" : undefined} use:press={() => deck && hold(deck)} onclick={() => open(mid)} aria-label={deck?.name}><Art of={deck?.commanders ?? []} /></button>
    {#snippet below()}
    {#if deck && said}
      <div class="what" bind:this={whatEl}>
        <h2 style:font-size="{deck.name.length > 20 ? 25 : deck.name.length > 11 ? 33 : 42}px">{deck.name}</h2>
        <div class="row"><Pips identity={deck.color_identity} /><span class="muted">{recordText(deck.record)}</span><strong class={said.kind}>{said.text}</strong><span class="end"><Hex n={deck.bracket} size={30} /></span></div>
      </div>
    {/if}
    <div class="acts">
      <button class="main" onclick={play}><Play size={18} /> {live ? t.home.continueGame : t.home.playGame}</button>
      <button class="rd" onclick={scan} aria-label={t.scan.title}><ScanLine size={20} /></button>
      <button class="rd" onclick={log} aria-label={t.home.logGame}><Swords size={20} /></button>
    </div>
    <div class="shore"><div class="pool" data-noswipe bind:this={strip}>
      <div class="line" style:width="{Math.max(412, order.length * 74 + 38)}px">
        <Goo blobs={order.map((_, j) => ({ x: 19 + j * 74, y: j % 2 ? 58 : 28, d: 74, fill: 'var(--glass-strong)' }))} />
        <div bind:this={poolEl}>
          {#each order as id, j (j)}
            {@const d = of(id)}
            {#if d}<button class="small" style="left:{27 + j * 74}px;top:{j % 2 ? 66 : 36}px" style:visibility={flying?.down.id === id ? "hidden" : undefined} use:press={() => hold(d)} onclick={(e) => swap(j, e)} aria-label={t.home.show(d.name)} title={d.name}><Art of={d.commanders} /></button>{/if}
          {/each}
        </div>
      </div>
    </div><Arrows el={strip} /></div>
    {/snippet}
    {#if flying}
      {#each [["b", flying.down, flying.b], ["a", flying.up, flying.a]] as const as [k, d, b] (k)}<span class="fly" style:transform="translate({b.x}px, {b.y}px) scale({b.w / BIG.w}, {b.h / BIG.h})"><Art of={d.commanders} /></span>{/each}
    {/if}
  </Stage>
</div>

<style>
  .blob {
    position: absolute;
    left: 26px;
    top: 4px;
    width: 360px;
    height: 350px;
    overflow: hidden;
    border-radius: 63% 37% 54% 46% / 55% 48% 52% 45% !important;
    /* It moves for a while, then rests: redrawing the picture for ever is a lot of work. */
    animation: wobble 9s ease-in-out 2 alternate;
  }
  @keyframes wobble {
    33% {
      border-radius: 40% 60% 70% 30% / 40% 50% 60% 50%;
    }
    66% {
      border-radius: 70% 30% 38% 62% / 60% 40% 62% 38%;
    }
    100% {
      border-radius: 45% 55% 30% 70% / 50% 62% 38% 52%;
    }
  }
  :global(:is(html.still, html.webkitgtk)) .blob {
    animation: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .blob {
      animation: none;
    }
  }
  :is(.blob, .small, .fly) > :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  :is(.blob, .small, .fly) > :global(art-pair) {
    width: 100%;
    height: 100%;
  }
  .what {
    position: absolute;
    left: 24px;
    right: 24px;
    top: 374px;
  }
  h2 {
    font-family: "Unbounded Variable", Unbounded, var(--font);
    font-weight: 600;
    letter-spacing: -0.05em;
    line-height: 1.05;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .row,
  .acts {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .row {
    margin-top: 12px;
  }
  .end {
    margin-left: auto;
  }
  .muted {
    color: var(--muted);
  }
  .acts {
    position: absolute;
    left: 24px;
    right: 24px;
    top: 484px;
  }
  .main {
    flex: 1;
    height: 56px;
    border-radius: 28px 28px 28px 10px !important;
    background: var(--fill) !important;
    color: var(--on-accent) !important;
    font-weight: 700 !important;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 9px;
  }
  .rd {
    width: 52px;
    height: 52px;
    border-radius: 50% !important;
    display: grid;
    place-items: center;
    background: var(--glass) !important;
  }
  .shore {
    position: absolute;
    left: 0;
    top: 548px;
    width: 412px;
    height: 160px;
  }
  .pool {
    width: 412px;
    height: 160px;
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }
  .line {
    position: relative;
    height: 160px;
  }
  .small {
    position: absolute;
    width: 58px;
    height: 58px;
    border-radius: 50% !important;
    overflow: hidden;
  }
  /* Always at its large size, moved and shrunk as a whole: nothing is drawn again on the way. */
  .fly {
    position: absolute;
    left: 0;
    top: 0;
    width: 360px;
    height: 350px;
    transform-origin: 0 0;
    will-change: transform;
    z-index: 5;
    border-radius: 50%;
    overflow: hidden;
  }
</style>
