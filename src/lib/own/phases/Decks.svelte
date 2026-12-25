<script lang="ts">
  // The whole cycle, from new to full: the readier a deck, the fuller its moon. The finger turns it; the deck
  // at the top is read in the middle.
  import { onMount } from "svelte";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import { keep, remember } from "$lib/api";
  import { t } from "$lib/i18n";
  import { readiness } from "$lib/moon";
  import { showCommander } from "$lib/theme.svelte";
  import { tabActive } from "$lib/tabs";
  import type { DecksProps } from "../own.svelte";
  import DeckRows from "../DeckRows.svelte";
  import Stage from "../Stage.svelte";
  import { screen } from "$lib/size.svelte";
  import { animate, artOf, finger, need, out, recordText, TAU, tween, wrap, type Spot } from "../tools";
  import Moon from "./Moon.svelte";

  let { decks, open, hold, named }: DecksProps = $props();
  const active = tabActive();
  /** The deck pointed at in the names beside. */
  let lit = $state<number | null>(null);
  const CX = 206, CY = 212, R = 156;
  const list = $derived([...decks].sort((a, b) => readiness(a) - readiness(b)));
  const size = $derived(Math.max(34, Math.min(90, (TAU * R * 0.88) / Math.max(1, list.length))));
  let sel = $state<number>(remember("own.deck", 0));
  const at = $derived(Math.max(0, list.findIndex((d) => d.id === sel)));
  const deck = $derived(list[at] ?? null);
  const said = $derived(deck ? need(deck) : null);
  $effect(() => {
    if (!active() || !deck) return;
    showCommander(artOf(deck), deck.accent);
    return () => showCommander(null);
  });
  const angle = (i: number) => -Math.PI / 2 + (i / Math.max(1, list.length)) * TAU + turn;
  let turn = $state(0);
  let midEl: HTMLElement | undefined = $state();
  let going: { stop: () => void } | null = null;
  function pick(i: number) {
    if (!list[i]) return;
    if (list[i].id !== sel) animate(midEl, [{ opacity: 0, transform: "scale(.86)" }, {}], { duration: 360 });
    sel = list[i].id;
    keep("own.deck", sel);
    const from = turn, by = wrap(-Math.PI / 2 - angle(i));
    going?.stop();
    going = tween(760, (k) => (turn = from + by * k), out);
  }
  onMount(() => {
    turn = -(at / Math.max(1, list.length)) * TAU;
    const to = turn;
    going = tween(1000, (k) => (turn = to - 1.2 * (1 - k)), out);
  });
  let last = 0;
  const of = (p: Spot) => Math.atan2(p.y - CY, p.x - CX);
  const near = (p: Spot) => list.findIndex((_, i) => Math.hypot(p.x - CX - Math.cos(angle(i)) * R, p.y - CY - Math.sin(angle(i)) * R) < Math.max(24, size * 0.6));
  const touch = {
    start: (p: Spot) => (going?.stop(), (last = of(p))),
    move: (p: Spot) => ((turn += wrap(of(p) - last)), (last = of(p))),
    end: () => {
      let best = 0;
      list.forEach((_, i) => Math.abs(wrap(angle(i) + Math.PI / 2)) < Math.abs(wrap(angle(best) + Math.PI / 2)) && (best = i));
      pick(best);
    },
    tap: (p: Spot) => {
      const i = near(p);
      if (i < 0) return void (deck && Math.hypot(p.x - CX, p.y - CY) < 96 && open(deck.id));
      if (i === at) open(list[i].id);
      else pick(i);
    },
    hold: (p: Spot) => {
      const i = near(p), d = i >= 0 ? list[i] : Math.hypot(p.x - CX, p.y - CY) < 96 ? deck : null;
      if (d) hold(d);
    },
  };
</script>

<div class="own duo">
  <div class="draw"><Stage fit height={476}>
    <svg width="412" height="476" fill="none" aria-hidden="true"><circle cx={CX} cy={CY} r={R} stroke="var(--line-strong)" stroke-width="1.5" /><circle cx={CX} cy={CY} r="96" stroke="var(--line)" /></svg>
    <div class="wheel" use:finger={touch} data-noswipe>
      {#each list as d, i (d.id)}
        <button
          class="moon"
          class:on={i === at}
          class:lit={lit === d.id}
          style:view-transition-name={named === d.id ? "deck-art" : undefined}
          style:left="{CX + Math.cos(angle(i)) * R - size / 2}px"
          style:top="{CY + Math.sin(angle(i)) * R - size / 2}px"
          style:width="{size}px"
          aria-label={t.home.show(d.name)}
          onkeydown={(e) => (e.key === "Enter" ? (i === at ? open(d.id) : pick(i)) : e.key.startsWith("Arrow") && (e.preventDefault(), pick((at + (e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 1) + list.length) % list.length)))}><Moon {size} share={readiness(d)} art={artOf(d)} dots={4} /></button
        >
      {/each}
      {#if deck && said}
        <div class="mid" bind:this={midEl}>
          <strong style:font-size="{deck.name.length > 12 ? 20 : 27}px">{deck.name}</strong>
          <span><Pips identity={deck.color_identity} /><Hex n={deck.bracket} size={24} /></span>
          <small>{recordText(deck.record)}</small>
          <small class={said.kind}><b>{said.text}</b></small>
        </div>
      {/if}
    </div>
    <p>{t.own.fuller}</p>
  </Stage></div>
  {#if screen.wide}<DeckRows {decks} {open} {hold} bind:lit on={deck?.id} />{/if}
</div>

<style>
  svg,
  .wheel {
    position: absolute;
    inset: 0;
  }
  .wheel {
    height: 424px;
    touch-action: pan-y;
  }
  .moon {
    position: absolute;
    border-radius: 50% !important;
    transition: scale 0.5s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .lit {
    z-index: 3;
    box-shadow: 0 0 0 3px var(--bg), 0 0 0 5px var(--a1) !important;
  }
  .on {
    z-index: 2;
    scale: 1.16;
    box-shadow: 0 0 0 3px var(--bg), 0 0 0 5px var(--fill) !important;
  }
  .mid {
    position: absolute;
    left: 118px;
    top: 124px;
    width: 176px;
    height: 176px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 5px;
    text-align: center;
  }
  .mid strong {
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.1;
  }
  .mid span {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .mid small {
    font-size: 13.5px;
    color: var(--muted);
  }
  p {
    position: absolute;
    left: 40px;
    right: 40px;
    top: 432px;
    margin: 0;
    text-align: center;
    color: var(--muted);
  }
</style>
