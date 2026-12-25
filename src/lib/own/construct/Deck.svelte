<script lang="ts">
  // The deck's sheet: figures, the name filled as far as it is ready, the curve (a column keeps those cards).
  import { cardImage } from "$lib/api";
  import Pips from "$lib/Pips.svelte";
  import { locale, t } from "$lib/i18n";
  import { screen } from "$lib/size.svelte";
  import type { DeckProps } from "../own.svelte";
  import Fit from "../Fit.svelte";
  import Rows from "../Rows.svelte";
  import Stage from "../Stage.svelte";
  import { away, byKind, curveOf, isHere } from "../tools";
  import Bar from "./Bar.svelte";
  import Spec from "./Spec.svelte";

  let { deck, counts, record, pullable, open, gather, history, tools }: DeckProps = $props();
  const nHere = $derived(counts.cards - counts.missing - counts.in_box - counts.other_deck);
  const share = $derived(nHere / 100);
  const curve = $derived(curveOf(deck.slots));
  const most = $derived(Math.max(1, ...curve.bars));
  let pick = $state<number | null>(null);
  const bring = $derived(away(deck.slots));
  const kinds = $derived(byKind(deck.slots.filter(isHere)));
  const line = { clipPath: "inset(0 100% 0 0)" };
</script>

<div class="own">
  <!-- With the commander beside it (tablet, PC), only the lower part: the name, what is here, the curve. -->
  <Stage height={screen.panes ? 236 : 440}><div class="page" class:low={screen.panes}>
    {#if deck.commanders[0] && !screen.panes}<div class="pic"><img src={cardImage(deck.commanders[0].scryfall_id, "art_crop")} alt="" style:view-transition-name="deck-art" /></div>{/if}
    {#if !screen.panes}<svg width="412" height="216" fill="none" aria-hidden="true"><path d="M248 0L170 216" stroke="var(--muted)" stroke-dasharray="2 4" /></svg>{/if}
    <i class="hl" style="top:206px"></i><i class="hl" style="top:296px"></i><i class="nd" style="left:24px;top:206px"></i><i class="nd" style="left:388px;top:206px"></i>
    {#if !screen.panes}<button class="spec" onclick={history}><Pips identity={deck.color_identity} /><Spec lines={[[t.own.won, record.wins], [t.own.lost, record.losses], [t.own.bracket, deck.bracket], [t.own.missing, counts.missing, counts.missing ? "miss" : ""], [t.own.inDecks, counts.other_deck, counts.other_deck ? "other" : ""], [t.own.inBoxes, counts.in_box, counts.in_box ? "box" : ""]]} /></button>{/if}
    <div class="name"><Fit text={deck.name} font={"'Gasoek One'"} max={74} min={26} {share} once={String(deck.id)} /></div>
    <div class="measure"><Bar {share} tag={t.own.ofHere(nHere)} /></div>
    <div class="curve">
      {#each curve.bars as n, i (i)}
        <button aria-pressed={pick === i} class:dim={pick !== null && pick !== i} aria-label="{i === 6 ? '7+' : i + 1}: {n}" onclick={() => (pick = pick === i ? null : i)}><i style:height="{(n / most) * 58}px"></i><b style:bottom="{24 + (n / most) * 58}px">{n}</b><small>{i === 6 ? "7+" : i + 1}</small></button>
      {/each}
      {#if curve.average}<span class="avg" style:left="{Math.max(0, Math.min(6.6, curve.average - 0.5)) * 52}px"><em class:flip={curve.average > 4.6}>{t.own.average(curve.average.toLocaleString(locale, { maximumFractionDigits: 1 }))}</em></span>{/if}
    </div>
  </div></Stage>
  <div class="tools">{@render tools()}</div>
  <div class="list">
    {#if pick !== null}<Rows slots={curve.list.filter((s) => curve.at(s) === pick)} {open} enter={line} />
    {:else}
      {#if bring.length}<header><h2>{t.own.toBring(counts.missing + counts.in_box + counts.other_deck)}</h2>{#if pullable}<button onclick={gather}>{t.deck.gather(pullable)}</button>{/if}</header><Rows slots={bring} {open} enter={line} />{/if}
      {#each kinds as k (k.key)}<header><h2>{k.name}</h2><small>{k.n}</small></header><Rows slots={k.slots} {open} />{/each}
    {/if}
  </div>
</div>

<style>
  .page {
    position: absolute;
    inset: 0;
  }
  .low {
    top: -204px;
    height: 440px;
  }
  .own {
    --thumb-w: 62px;
    --thumb-h: 40px;
    --thumb-r: 0;
    --thumb-cut: polygon(0 0, 100% 0, 100% 70%, 85% 100%, 0 100%);
    --row-line: 1px solid var(--line);
  }
  .pic {
    position: absolute;
    left: 176px;
    right: 0;
    top: 0;
    height: 206px;
    clip-path: polygon(58px 0, 100% 0, 100% 100%, 0 100%);
  }
  .pic img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: 60% 40%;
  }
  svg {
    position: absolute;
  }
  .hl {
    position: absolute;
    left: 0;
    right: 0;
    height: 1px;
    background: var(--line-strong);
  }
  .nd {
    position: absolute;
    width: 7px;
    height: 7px;
    margin: -3px;
    background: var(--text);
  }
  .spec {
    position: absolute;
    left: 30px;
    top: 26px;
    width: 134px;
    text-align: left;
    display: grid;
    gap: 10px;
  }
  .name {
    position: absolute;
    left: 30px;
    top: 208px;
    width: 352px;
    height: 88px;
    display: flex;
    align-items: center;
  }
  .measure {
    position: absolute;
    left: 24px;
    right: 24px;
    top: 304px;
  }
  .curve {
    position: absolute;
    left: 24px;
    top: 336px;
    width: 364px;
    height: 102px;
    display: flex;
  }
  .curve button {
    position: relative;
    flex: 1;
    border-right: 1px solid var(--line) !important;
  }
  .curve button i {
    position: absolute;
    left: 7px;
    right: 7px;
    bottom: 22px;
    background: var(--text);
    border: 1px solid var(--text);
    transition: background 0.3s;
  }
  .curve .dim i {
    background: transparent;
  }
  .curve b,
  .curve small {
    position: absolute;
    left: 0;
    right: 0;
    text-align: center;
    font-size: 13px;
  }
  .curve small {
    bottom: 1px;
    color: var(--muted);
  }
  .avg {
    position: absolute;
    top: 0;
    height: 102px;
    border-left: 1.5px dashed var(--muted);
    pointer-events: none;
  }
  .avg em {
    position: absolute;
    left: 6px;
    top: 0;
    padding: 0 4px;
    background: var(--bg);
    font-size: 13px;
    font-style: normal;
    white-space: nowrap;
  }
  .avg .flip {
    left: auto;
    right: 6px;
  }
  .tools {
    padding: 8px 16px 0;
  }
  .list {
    padding: 0 24px;
  }
  header {
    display: flex;
    align-items: center;
    min-height: 46px;
    border-top: 1px solid var(--line-strong);
  }
  h2 {
    flex: 1;
    font-size: 16px;
    font-weight: 600;
  }
  header small {
    color: var(--muted);
  }
  header button {
    min-height: 44px;
    font-weight: 600 !important;
    text-decoration: underline;
    text-underline-offset: 5px;
  }
</style>
