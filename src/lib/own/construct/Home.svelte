<script lang="ts">
  // One deck at a time, stepped through like a drawing's views; its name is filled as far as it is ready.
  import Play from "@lucide/svelte/icons/play";
  import ScanLine from "@lucide/svelte/icons/scan-line";
  import Swords from "@lucide/svelte/icons/swords";
  import { cardImage } from "$lib/api";
  import Hex from "$lib/Hex.svelte";
  import { t } from "$lib/i18n";
  import { readiness } from "$lib/moon";
  import type { HomeProps } from "../own.svelte";
  import Fit from "../Fit.svelte";
  import Stage from "../Stage.svelte";
  import { animate, artOf, entrance, finger, need, streakText } from "../tools";
  import Bar from "./Bar.svelte";
  import { draw } from "./draw";

  let { decks, sel, select, open, hold, play, live, scan, log, history, results }: HomeProps = $props();
  const at = $derived(Math.max(0, decks.findIndex((d) => d.id === sel)));
  const deck = $derived(decks[at]);
  const said = $derived(need(deck));
  const games = $derived(results(deck.id).slice(0, 14).reverse());
  const share = $derived(Math.max(0, readiness(deck)));
  let img: HTMLElement | undefined = $state();
  let box: HTMLElement | undefined = $state();
  let dir = $state(1);
  function step(d: number) {
    if (decks.length < 2) return;
    dir = d;
    select(decks[(at + d + decks.length) % decks.length].id);
    animate(img, [{ clipPath: d > 0 ? "polygon(100% 0,140% 0,100% 100%,60% 100%)" : "polygon(-40% 0,0 0,-10% 100%,-50% 100%)" }, { clipPath: d > 0 ? "polygon(-40% 0,140% 0,140% 100%,-80% 100%)" : "polygon(-40% 0,180% 0,140% 100%,-50% 100%)" }], { duration: 640, easing: "cubic-bezier(.75,0,.1,1)" });
  }
  const touch = { end: (p: { dx: number; dy: number }) => Math.abs(p.dx) > 40 && Math.abs(p.dx) > Math.abs(p.dy) && step(p.dx < 0 ? 1 : -1), tap: () => open(deck.id), hold: () => hold(deck) };
  const NODES = [[24, 4], [388, 4], [24, 300], [388, 300], [24, 344], [388, 344]];
</script>

<div class="own" bind:this={box} use:entrance={() => draw(box)}>
  <Stage height={712} cut={344} beside={376}>
    {#each [4, 300, 344] as y (y)}<i class="hl" style:top="{y}px"></i>{/each}
    <i class="vl" style:left="24px"></i><i class="vl" style:left="388px"></i>
    <button class="pic" use:finger={touch} data-noswipe aria-label={t.own.openDeck} onkeydown={(e) => e.key === "Enter" && open(deck.id)}>{#if artOf(deck)}<img bind:this={img} src={cardImage(artOf(deck)!, "art_crop")} alt="" draggable="false" />{/if}</button>
    {#each NODES as [x, y] (x + "," + y)}<i class="nd" style:left="{x}px" style:top="{y}px"></i>{/each}
    <div class="step"><button onclick={() => step(-1)} aria-label={t.own.previous}><i class="arrow l"></i></button><span>{t.own.deckOf(at + 1, decks.length)}</span><button onclick={() => step(1)} aria-label={t.own.next}><i class="arrow r"></i></button></div>
    {#snippet below()}
    {#each [472, 514, 580] as y (y)}<i class="hl" style:top="{y}px"></i>{/each}
    <i class="vl low" style:left="24px"></i><i class="vl low" style:left="388px"></i>
    {#each [[24, 472], [356, 472], [24, 580], [388, 580]] as [x, y] (x + "," + y)}<i class="nd" style:left="{x}px" style:top="{y}px"></i>{/each}
    <button class="name" onclick={() => open(deck.id)} aria-label={deck.name}><Fit text={deck.name} font={"'Gasoek One'"} max={104} min={30} {share} once={String(deck.id)} {dir} /></button>
    <div class="scale" aria-hidden="true">{#each { length: 11 } as _, i (i)}<i style="top:{i * 11.6}px;width:{i % 5 ? 8 : 16}px"></i>{/each}<b style:transform="scaleY({share})"></b></div>
    <div class="measure"><Bar {share} tag={t.own.ofHere(Math.round(share * 100))} /></div>
    <div class="cells">
      <span><b>{deck.record.wins}</b><small>{t.own.won}</small></span><span><b>{deck.record.losses}</b><small>{t.own.lost}</small></span>
      <span class="wide"><b class={said.kind}>{said.text}</b></span><span><b><Hex n={deck.bracket} size={27} /></b><small>{t.own.bracket}</small></span>
    </div>
    <button class="main" onclick={play}><Play size={18} /> {live ? t.home.continueGame : t.home.playGame}</button>
    <button class="sq" style="right:84px" onclick={scan} aria-label={t.scan.title}><ScanLine size={20} /></button><button class="sq" style="right:24px" onclick={log} aria-label={t.home.logGame}><Swords size={20} /></button>
    <button class="games" onclick={history}>{#each games as g, i (i)}<i class={g} style:height="{g === 'win' ? 36 : g === 'draw' ? 24 : 13}px"></i>{/each}<span>{streakText(results(deck.id))}</span></button>
    {/snippet}
  </Stage>
</div>

<style>
  .hl,
  .vl {
    position: absolute;
    background: var(--line-strong);
  }
  .hl {
    left: 0;
    right: 0;
    height: 1px;
  }
  .vl {
    top: 0;
    height: 344px;
    width: 1px;
  }
  .vl.low {
    top: 344px;
    height: 236px;
  }
  .nd {
    position: absolute;
    width: 7px;
    height: 7px;
    margin: -3px;
    background: var(--text);
  }
  .pic {
    position: absolute;
    left: 24px;
    top: 5px;
    width: 364px;
    height: 295px;
    overflow: hidden;
    touch-action: pan-y;
    clip-path: polygon(0 0, 100% 0, 100% calc(100% - 44px), calc(100% - 44px) 100%, 0 100%);
  }
  .pic img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .step {
    position: absolute;
    left: 25px;
    top: 301px;
    width: 363px;
    height: 43px;
    display: flex;
    align-items: center;
  }
  .step span {
    flex: 1;
    text-align: center;
  }
  .step button {
    width: 88px;
    height: 43px;
    display: grid;
    place-items: center;
    border: 0 solid var(--line-strong) !important;
  }
  .step button:first-child {
    border-right-width: 1px !important;
  }
  .step button:last-child {
    border-left-width: 1px !important;
  }
  .arrow {
    border: 7px solid transparent;
  }
  .arrow.l {
    border-right: 11px solid var(--text);
    border-left: 0;
  }
  .arrow.r {
    border-left: 11px solid var(--text);
    border-right: 0;
  }
  .name {
    position: absolute;
    left: 32px;
    top: 350px;
    width: 318px;
    height: 116px;
    display: flex;
    align-items: center;
  }
  .scale {
    position: absolute;
    left: 364px;
    top: 350px;
    width: 24px;
    height: 118px;
  }
  .scale i {
    position: absolute;
    right: 0;
    height: 1px;
    background: var(--text);
  }
  .scale b {
    position: absolute;
    right: 0;
    bottom: 1px;
    width: 6px;
    height: 116px;
    background: var(--text);
    transform-origin: 50% 100%;
    transition: transform 0.56s cubic-bezier(0.75, 0, 0.1, 1);
  }
  .measure {
    position: absolute;
    left: 24px;
    right: 24px;
    top: 482px;
  }
  .cells {
    position: absolute;
    left: 24px;
    right: 24px;
    top: 515px;
    height: 65px;
    display: grid;
    grid-template-columns: 70px 70px 1fr 78px;
  }
  .cells span {
    border-left: 1px solid var(--line-strong);
    padding: 9px 0 0 10px;
    overflow: hidden;
  }
  .cells span:first-child {
    border: 0;
  }
  .cells b {
    display: block;
    font-size: 21px;
    font-weight: 600;
    line-height: 26px;
    font-variant-numeric: tabular-nums;
  }
  .cells .wide b {
    font-size: 15.5px;
    line-height: 20px;
    padding: 3px 4px 0 0;
  }
  small {
    font-size: 12.5px;
    color: var(--muted);
  }
  .main {
    position: absolute;
    left: 24px;
    right: 148px;
    top: 596px;
    height: 56px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    background: var(--fill) !important;
    color: var(--on-accent) !important;
    font-weight: 700 !important;
    font-size: 17px !important;
    clip-path: polygon(0 0, 100% 0, 100% calc(100% - 16px), calc(100% - 16px) 100%, 0 100%);
  }
  .sq {
    position: absolute;
    top: 596px;
    width: 56px;
    height: 56px;
    display: grid;
    place-items: center;
    border: 1px solid var(--line-strong) !important;
  }
  .games {
    position: absolute;
    left: 24px;
    right: 24px;
    top: 664px;
    height: 44px;
    display: flex;
    align-items: flex-end;
    gap: 4px;
  }
  .games i {
    flex: 1;
    border: 1px solid var(--muted);
    clip-path: polygon(0 0, 100% 5px, 100% 100%, 0 100%);
  }
  .games .win {
    background: var(--text);
    border-color: var(--text);
  }
  .games span {
    padding-left: 10px;
    white-space: nowrap;
  }
</style>
