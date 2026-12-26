<script lang="ts">
  // Each deck is a poster: up and down on the picture goes from one to the next.
  import { onMount } from "svelte";
  import Play from "@lucide/svelte/icons/play";
  import Layers from "@lucide/svelte/icons/layers";
  import ScanLine from "@lucide/svelte/icons/scan-line";
  import Swords from "@lucide/svelte/icons/swords";
  import { cardImage } from "$lib/api";
  import Hex from "$lib/Hex.svelte";
  import { t } from "$lib/i18n";
  import { readiness } from "$lib/moon";
  import { press } from "$lib/press";
  import { stillMotion } from "$lib/prefs.svelte";
  import type { HomeProps } from "../own.svelte";
  import Art from "../Art.svelte";
  import Fit from "../Fit.svelte";
  import Turn from "../Turn.svelte";
  import { need, recordText } from "../tools";

  let { decks, sel, select, open, hold, play, live, scan, log, history }: HomeProps = $props();
  const at = $derived(Math.max(0, decks.findIndex((d) => d.id === sel)));
  const deck = $derived(decks[at]);
  const said = $derived(need(deck));
  let strip: HTMLElement | undefined = $state();
  let raf = 0;
  let scrolling = false, rest: ReturnType<typeof setTimeout> | undefined;
  const byHand = () => ((scrolling = true), clearTimeout(rest), (rest = setTimeout(() => (scrolling = false), 700)));
  const onscroll = () => {
    if (!scrolling) return;
    byHand();
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(() => {
      const d = strip && decks[Math.round(strip.scrollTop / strip.clientHeight)];
      if (d && d.id !== sel) select(d.id);
    });
  };
  // The deck changed from elsewhere (the names beside, the keys): its poster comes.
  $effect(() => {
    const i = at;
    if (strip && strip.clientHeight && Math.round(strip.scrollTop / strip.clientHeight) !== i && !scrolling) strip.scrollTo({ top: i * strip.clientHeight, behavior: stillMotion() ? "auto" : "smooth" });
  });
  const step = (d: number) => (clearTimeout(rest), (scrolling = false), select(decks[(at + d + decks.length) % decks.length].id));
  onMount(() => void (strip && (strip.scrollTop = at * strip.clientHeight)));
  const from = $derived(Math.max(0, Math.min(decks.length - 9, at - 4)));
</script>

<div class="own">
  <div class="posters" role="group" bind:this={strip} {onscroll} onpointerdown={byHand} ontouchmove={byHand} onwheel={byHand}>
    {#each decks as d, i (d.id)}
      <button class="poster" use:press={() => hold(d)} onclick={() => open(d.id)}>
        <span class="name"><Fit text={d.name} font={"'Bebas Neue'"} max={210} min={46} lift={0.12} once={i === at ? String(d.id) : ""} /></span>
        {#if Math.abs(i - at) < 3}<Art of={d.commanders} />{/if}
      </button>
    {/each}
  </div>
  <div class="turns"><Turn upright {step} {at} n={decks.length} /></div>
  <div class="dots" aria-hidden="true">{#each decks.slice(from, from + 9) as d (d.id)}<i class:on={d.id === deck.id}></i>{/each}</div>
  <div class="foot">
    <div class="row">
      <button class="fig" onclick={history}><span><b>{deck.record.games ? `${Math.round((100 * deck.record.wins) / deck.record.games)}%` : "–"}</b><small>{recordText(deck.record)}</small></span><span><b>{Math.round(Math.max(0, readiness(deck)) * 100)}</b><small class={said.kind}>{said.text}</small></span></button>
      <Hex n={deck.bracket} size={40} />
    </div>
    <div class="row acts">
      <button class="main" onclick={play}><Play size={19} /> {live ? t.home.continueGame : t.home.playGame}</button>
      <button class="sq" onclick={() => open(deck.id)} aria-label={t.own.openDeck}><Layers size={20} /></button><button class="sq" onclick={scan} aria-label={t.scan.title}><ScanLine size={20} /></button><button class="sq" onclick={log} aria-label={t.home.logGame}><Swords size={20} /></button>
    </div>
  </div>
</div>

<style>
  .own {
    position: relative;
  }
  /* Tablet and PC: the poster lies down, its figures and buttons beside it. */
  :global(.wide) .own {
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr);
    align-items: end;
  }
  :global(.wide) :is(.posters, .turns) {
    grid-area: 1 / 1;
  }
  .turns {
    --turn-r: 10px;
    position: relative;
    z-index: 1;
    justify-self: end;
    align-self: center;
    margin-right: 10px;
  }
  :global(.wide) .posters {
    height: clamp(340px, 52vh, 560px);
  }
  :global(.wide) .dots {
    display: none;
  }
  :global(.wide) .foot {
    padding: 0 0 12px 24px;
  }
  :global(.wide) .foot .row {
    flex-wrap: wrap;
  }
  :global(.wide) .foot .main {
    flex: 1 0 100%;
  }
  .posters {
    height: min(118vw, 58vh);
    overflow-y: auto;
    scroll-snap-type: y mandatory;
    scrollbar-width: none;
  }
  .poster {
    position: relative;
    display: block;
    width: 100%;
    height: 100%;
    overflow: hidden;
    scroll-snap-align: start;
    scroll-snap-stop: always;
  }
  .name {
    position: absolute;
    left: 20px;
    right: 26px;
    top: 2px;
    color: var(--a1);
  }
  .poster > :global(:is(img, art-pair)) {
    position: absolute;
    left: 0;
    top: 21%;
    width: 100%;
    height: 79%;
    object-fit: cover;
    -webkit-mask: linear-gradient(transparent, #000 24%, #000 70%, transparent);
    mask: linear-gradient(transparent, #000 24%, #000 70%, transparent);
  }
  .dots {
    position: absolute;
    right: 9px;
    top: min(70vw, 34vh);
    display: grid;
    gap: 7px;
  }
  .dots i {
    width: 5px;
    height: 9px;
    border-radius: 3px;
    background: var(--faint);
    transition: height 0.3s;
  }
  .dots .on {
    height: 26px;
    background: var(--a1);
  }
  .foot {
    padding: 0 20px 12px;
  }
  .row {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 8px;
  }
  .fig {
    display: flex;
    gap: 22px;
    padding: 12px 16px !important;
    border-radius: 14px !important;
    background: var(--glass) !important;
    text-align: left;
  }
  .fig b {
    display: block;
    font: 400 40px/38px "Bebas Neue", sans-serif;
  }
  .fig small {
    font-size: 13.5px;
  }
  .acts {
    margin-top: 12px;
  }
  .main {
    flex: 1;
    height: 54px;
    border-radius: 10px !important;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 9px;
    background: var(--fill) !important;
    color: var(--on-accent) !important;
    font-weight: 700 !important;
  }
  .sq {
    width: 54px;
    height: 54px;
    border-radius: 10px !important;
    display: grid;
    place-items: center;
    background: var(--glass-strong) !important;
  }
</style>
