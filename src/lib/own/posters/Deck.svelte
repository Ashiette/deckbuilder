<script lang="ts">
  // The name and its picture, two questions about the deck, then its cards.
  import Chevron from "@lucide/svelte/icons/chevron-down";
  import Equal from "@lucide/svelte/icons/equal";
  import Trophy from "@lucide/svelte/icons/trophy";
  import X from "@lucide/svelte/icons/x";
  import { cardImage } from "$lib/api";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import { t } from "$lib/i18n";
  import { screen } from "$lib/size.svelte";
  import type { DeckProps } from "../own.svelte";
  import Art from "../Art.svelte";
  import Fit from "../Fit.svelte";
  import { curveOf, recordText } from "../tools";

  let { deck, record, results, history, tools, cards }: DeckProps = $props();
  const TALLY = [["win", Trophy], ["loss", X], ["draw", Equal]] as const;
  const ICON = { win: Trophy, loss: X, draw: Equal };
  type Q = "curve" | "games";
  const curve = $derived(curveOf(deck.slots));
  const most = $derived(Math.max(1, ...curve.bars));
  let now = $state<Q | null>(null);
  const rate = $derived(record.games ? Math.round((100 * record.wins) / record.games) : 0);
  const QS = $derived<[Q, string][]>([
    ["curve", curve.average ? t.own.mostly(String(curve.bars.indexOf(most) + 1).replace("7", "7+")) : ""],
    ["games", record.games ? t.own.percentWon(rate) : t.decks.noGame],
  ]);
</script>

<div class="own">
  {#if !screen.panes}<div class="top">
    <Art of={deck.commanders} name="deck-art" />
    <div class="nm"><Fit text={deck.name} font={"'Bebas Neue'"} max={124} min={42} lift={0.13} once={String(deck.id)} /></div>
  </div>
  <div class="row"><Pips identity={deck.color_identity} /><button onclick={history}>{recordText(record)} ›</button><Hex n={deck.bracket} size={32} /></div>{/if}
  <div class="tools">{@render tools()}</div>
  {#each QS as [q, said] (q)}
    <section class:on={now === q}>
      <button class="ask" aria-expanded={now === q} onclick={() => (now = now === q ? null : q)}><h2>{t.own.ask[q]}</h2><small>{said}</small><i><Chevron size={20} /></i></button>
      <div class="in" inert={now !== q}><div>
        {#if now === q}<div class="pad">
          {#if q === "curve"}
            <div class="curve">{#each curve.bars as n, i (i)}<span>{n}<i style:height="{(n / most) * 104}px"></i>{i === 6 ? "7+" : i + 1}</span>{/each}</div>
          {:else if results.length}
            <div class="tally">{#each TALLY as [r, Icon] (r)}{@const n = r === "win" ? record.wins : r === "loss" ? record.losses : record.games - record.wins - record.losses}{#if n || r !== "draw"}<span><i class={r}><Icon size={17} strokeWidth={2.6} /></i><b>{n}</b>{t.own.tally(r, n)}</span>{/if}{/each}</div>
            {#if results.length > 1}<p>{t.own.latestFirst(Math.min(10, results.length))}</p><div class="last" role="img" aria-label={results.slice(0, 10).map((r) => t.own.tally(r, 1)).join(", ")}>{#each results.slice(0, 10) as r, i (i)}{@const Icon = ICON[r]}<i class={r}><Icon size={17} strokeWidth={2.6} /></i>{/each}</div>{/if}<button class="btn" onclick={history}>{t.deck.games}</button>
          {:else}<p>{t.decks.noGame}</p>{/if}
        </div>{/if}
      </div></div>
    </section>
  {/each}
</div>
{@render cards(null)}

<style>
  .own {
    --thumb-r: 8px;
    padding: 0 12px;
  }
  .top {
    position: relative;
    height: 250px;
    margin: 0 -12px;
  }
  .top :global(:is(img, art-pair)) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    -webkit-mask: linear-gradient(transparent, #000 14%, #000 48%, transparent 96%);
    mask: linear-gradient(transparent, #000 14%, #000 48%, transparent 96%);
  }
  .nm {
    position: absolute;
    left: 20px;
    right: 20px;
    bottom: 0;
    color: var(--a1);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 8px;
  }
  .row button {
    flex: 1;
    text-align: left;
    min-height: 40px;
  }
  .tools {
    padding-bottom: 6px;
  }
  section {
    margin-bottom: 8px;
    border-radius: 14px;
    overflow: hidden;
    background: var(--glass);
    transition: background 0.35s;
  }
  .ask {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 62px;
    padding: 0 16px !important;
    text-align: left;
  }
  h2 {
    flex: 1;
    font: 400 25px/1 "Bebas Neue", sans-serif;
    letter-spacing: 0.01em;
  }
  small {
    font-size: 13.5px;
    color: var(--muted);
    text-align: right;
  }
  .ask i {
    transition: rotate 0.35s;
  }
  .on {
    background: var(--fill);
    --glass-strong: color-mix(in srgb, var(--on-accent) 16%, transparent);
    --glass: color-mix(in srgb, var(--on-accent) 9%, transparent);
    --text: var(--on-accent);
    --muted: var(--on-accent);
    --danger: var(--on-accent);
    --st-box: var(--on-accent);
    --st-other: var(--on-accent);
    color: var(--on-accent);
  }
  .on .ask i {
    rotate: 180deg;
  }
  .in {
    display: grid;
    grid-template-rows: 0fr;
    transition: grid-template-rows 0.45s cubic-bezier(0.1, 0.8, 0.1, 1);
  }
  .on .in {
    grid-template-rows: 1fr;
  }
  .in > div {
    overflow: hidden;
    min-height: 0;
  }
  .pad {
    padding: 0 16px 16px;
  }
  .btn {
    width: 100%;
    height: 54px;
    margin-top: 10px;
    border-radius: 10px !important;
    background: var(--on-accent) !important;
    color: var(--fill) !important;
    font-weight: 700 !important;
  }
  .curve,
  .last {
    display: flex;
    align-items: flex-end;
    gap: 7px;
  }
  .curve span {
    flex: 1;
    text-align: center;
    font-weight: 700;
  }
  .curve i {
    display: block;
    margin: 3px 0;
    border-radius: 5px;
    background: var(--on-accent);
  }
  .last {
    margin: 6px 0 4px;
  }
  .tally {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 22px;
    margin-bottom: 12px;
  }
  .tally span {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 600;
  }
  .tally b {
    font: 400 34px/1 "Bebas Neue", sans-serif;
  }
  :is(.last, .tally) i {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 7px;
    border: 2px solid var(--on-accent);
  }
  .last i {
    flex: 0 1 30px;
    min-width: 0;
  }
  :is(.last, .tally) .win {
    background: var(--on-accent);
    color: var(--fill);
  }
  :is(.last, .tally) .draw {
    border-style: dashed;
  }
</style>
