<script lang="ts">
  // The deck's cards round a ring, turned card by card; the next one that is not here is a tap away.
  import { untrack } from "svelte";
  import { cardImage } from "$lib/api";
  import { cn } from "$lib/cardnames.svelte";
  import { t } from "$lib/i18n";
  import ManaCost from "$lib/ManaCost.svelte";
  import { theme } from "$lib/theme.svelte";
  import { screen } from "$lib/size.svelte";
  import { own, type DeckProps } from "../own.svelte";
  import Turn from "../Turn.svelte";
  import Stage from "../Stage.svelte";
  import { animate, byKind, entrance, finger, isHere, recordText, statusKind, TAU, tween, whereIs, wrap } from "../tools";
  import { click, turner } from "./turner";

  let { deck, record, pullable, open, gather, history, tools }: DeckProps = $props();
  const CX = 206, CY = 206, R = 186;
  // The commander first, then kind by kind, with a small gap between; a card held twice has two marks.
  const parts = $derived.by(() => {
    const main = deck.slots.filter((s) => s.board !== "commander"), cmd = deck.slots.filter((s) => s.board === "commander");
    return [...(cmd.length ? [{ key: "Commander", name: t.own.commander, slots: cmd, n: cmd.length }] : []), ...byKind(main)];
  });
  const cards = $derived(parts.flatMap((p) => p.slots.flatMap((s) => Array.from({ length: s.qty }, () => ({ s, part: p.key })))));
  const n = $derived(Math.max(1, cards.length));
  const angles = $derived.by(() => {
    let u = 0;
    const list = cards.map((c, i) => ((u += i && cards[i - 1].part !== c.part ? 2.6 : i ? 1 : 0), u));
    return list.map((x) => (x / (u + 2.6)) * TAU);
  });
  let pos = $state(0);
  let born = $state(1);
  const mod = (x: number) => ((x % n) + n) % n;
  const at = $derived(mod(Math.round(pos)));
  const now = $derived(cards[at] ?? null);
  const turn = $derived.by(() => {
    const i = Math.floor(pos), f = pos - i, a = (k: number) => (angles[mod(k)] ?? 0) + Math.floor(k / n) * TAU;
    return a(i) + (a(i + 1) - a(i)) * f;
  });
  let canvas: HTMLCanvasElement | undefined = $state();
  $effect(() => {
    const x = canvas?.getContext("2d");
    if (!x || !canvas) return;
    void theme.dark;
    const css = getComputedStyle(canvas), v = (k: string) => css.getPropertyValue(k);
    const ink = v("--text"), faint = v("--muted"), fill = v("--fill"), off: Record<string, string> = { miss: v("--danger"), box: v("--st-box"), other: v("--st-other") };
    x.setTransform(2.5, 0, 0, 2.5, 0, 0);
    x.clearRect(0, 0, 412, 412);
    const line = (a: number, r0: number, r1: number, col: string, w: number) => {
      x.strokeStyle = col;
      x.lineWidth = w;
      x.beginPath();
      x.moveTo(CX + Math.sin(a) * r0, CY - Math.cos(a) * r0);
      x.lineTo(CX + Math.sin(a) * r1, CY - Math.cos(a) * r1);
      x.stroke();
    };
    for (let i = 0; i < cards.length * born; i++) {
      const c = cards[i], a = angles[i] - turn, z = Math.max(0, 1 - Math.abs(wrap(a)) / 0.22) * 12, here = isHere(c.s);
      line(a, R - 18 - z * 0.4, (here ? R - 4 : R + 4) + z * 0.6, here ? ink : off[statusKind(c.s)], here ? 1.9 : 3.6);
    }
    let first = 0;
    for (const p of parts) {
      const len = p.slots.reduce((q, s) => q + s.qty, 0), a = angles[first] - turn, b = angles[first + len - 1] - turn;
      first += len;
      x.strokeStyle = p.key === now?.part ? fill : faint;
      x.lineWidth = p.key === now?.part ? 4 : 1.6;
      x.beginPath();
      x.arc(CX, CY, 146, a - Math.PI / 2 - 0.012, b - Math.PI / 2 + 0.012);
      x.stroke();
    }
  });
  // The arrows (or a tap on the pane's own) chose another card: the ring turns to it.
  $effect(() => {
    const id = own.slot;
    if (id === null) return;
    untrack(() => {
      const i = cards.findIndex((c) => c.s.slot_id === id);
      if (i >= 0 && !holding && now?.s.slot_id !== id) turnTo(i, 360);
    });
  });
  let holding = false;
  let picEl: HTMLElement | undefined = $state();
  let shown = "";
  $effect(() => {
    if (now && now.s.oracle_id !== shown) {
      if (shown) (click(), animate(picEl, [{ opacity: 0, transform: "rotate(9deg) scale(1.08)" }, {}], { duration: 240 }));
      shown = now.s.oracle_id;
    }
  });
  let going: { stop: () => void } | null = null, from = 0;
  function to(i: number, ms = 620) {
    turnTo(i, ms);
    // Beside it, the pane shows the card at the top.
    const c = cards[mod(i)];
    if (screen.panes && c) open(c.s);
  }
  function turnTo(i: number, ms: number) {
    const a = pos;
    let b = i;
    while (b - a > n / 2) b -= n;
    while (a - b > n / 2) b += n;
    going?.stop();
    going = tween(ms, (k) => (pos = a + (b - a) * k));
  }
  const touch = turner(CX, CY, {
    start: () => (going?.stop(), (holding = true), (from = pos)),
    turn: (s) => (pos = from - (s / TAU) * n),
    end: (s, more) => ((holding = false), to(Math.round(from - ((s + more) / TAU) * n), 480)),
    tap: () => ((holding = false), now && open(now.s)),
  });
  const anyAway = $derived(cards.some((c) => !isHere(c.s)));
  function next() {
    for (let k = 1; k <= n; k++) if (!isHere(cards[mod(at + k)].s)) return to(mod(at + k), 800);
  }
  const jump = (key: string) => to(cards.findIndex((c) => c.part === key), 800);
</script>

<div class="own" use:entrance={() => void tween(800, (k) => (born = k))}>
  <Stage height={562} max={1.1} fit>
    <div class="ring" use:finger={touch} data-noswipe>
      <canvas width="1030" height="1030" bind:this={canvas}></canvas>
      <svg width="412" height="20" aria-hidden="true"><path d="M206 15L198 1H214Z" fill="var(--fill)" /></svg>
      {#if now}<button class="pic" aria-label={cn(now.s.name, now.s.oracle_id)} onkeydown={(e) => (e.key === "Enter" ? open(now.s) : e.key === "ArrowRight" ? to(at + 1, 200) : e.key === "ArrowLeft" && to(at - 1, 200))}><img bind:this={picEl} src={cardImage(now.s.scryfall_id, "art_crop")} alt="" draggable="false" /></button>{/if}
    </div>
    {#if now}
      <div class="what">
        <h2>{cn(now.s.name, now.s.oracle_id)}</h2>
        <div class="row"><ManaCost cost={now.s.mana_cost} /><span>{parts.find((p) => p.key === now.part)?.name}</span><b class={statusKind(now.s)}>{whereIs(now.s)}</b></div>
        <div class="row">{#if !screen.panes}<button class="rd" onclick={() => open(now.s)}>{t.own.details}</button>{/if}<button class="rd" disabled={!anyAway} onclick={next}>{anyAway ? t.own.nextAway : t.recon.allHere}</button></div>
      </div>
    {/if}
  </Stage>
  <Turn cards step={(d) => to(at + d, 260)} at={mod(at)} {n} />
  <div class="kinds" data-noswipe>{#each parts as p (p.key)}<button class:on={now?.part === p.key} onclick={() => jump(p.key)}><b>{p.n}</b>{p.name}</button>{/each}</div>
  <div class="tools">{@render tools()}{#if pullable}<button class="main" onclick={gather}>{t.deck.gather(pullable)}</button>{/if}<button class="rec" onclick={history}>{recordText(record)} ›</button></div>
</div>

<style>
  .ring {
    position: absolute;
    left: 0;
    top: 0;
    width: 412px;
    height: 412px;
    touch-action: pan-y;
  }
  canvas,
  svg {
    position: absolute;
    left: 0;
    top: 0;
  }
  canvas {
    width: 412px;
    height: 412px;
  }
  .pic {
    position: absolute;
    left: 76px;
    top: 76px;
    width: 260px;
    height: 260px;
    border-radius: 50% !important;
    overflow: hidden;
  }
  .pic img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .what {
    position: absolute;
    left: 20px;
    right: 20px;
    top: 416px;
    text-align: center;
  }
  h2 {
    font-size: 25px;
    font-weight: 600;
    line-height: 1.2;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    min-height: 26px;
    margin-top: 6px;
    color: var(--muted);
  }
  .rd {
    height: 50px;
    margin-top: 6px;
    padding: 0 20px !important;
    border: 1px solid var(--line-strong) !important;
    border-radius: 25px !important;
    color: var(--text) !important;
    font-weight: 600 !important;
  }
  .kinds {
    display: flex;
    overflow-x: auto;
    scrollbar-width: none;
    padding: 0 10px;
  }
  .kinds button {
    flex: 1 0 auto;
    min-width: 62px;
    height: 52px;
    padding: 0 7px !important;
    font-size: 13px !important;
    color: var(--muted) !important;
  }
  .kinds b {
    display: block;
    font-size: 16px;
  }
  .kinds .on {
    color: var(--text) !important;
    font-weight: 700 !important;
  }
  .kinds .on b {
    color: var(--a1);
  }
  .tools {
    padding: 10px 16px 0;
    text-align: center;
  }
  .main {
    height: 50px;
    margin-top: 10px;
    padding: 0 26px !important;
    border-radius: 25px !important;
    background: var(--fill) !important;
    color: var(--on-accent) !important;
    font-weight: 700 !important;
  }
  .rec {
    display: block;
    width: 100%;
    min-height: 48px;
    color: var(--muted) !important;
  }
</style>
