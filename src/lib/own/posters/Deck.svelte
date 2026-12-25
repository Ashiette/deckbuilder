<script lang="ts">
  // One question open at a time.
  import Chevron from "@lucide/svelte/icons/chevron-down";
  import { cardImage } from "$lib/api";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import { t } from "$lib/i18n";
  import { screen } from "$lib/size.svelte";
  import type { DeckProps } from "../own.svelte";
  import Fit from "../Fit.svelte";
  import Rows from "../Rows.svelte";
  import { away, byKind, curveOf, isHere, recordText } from "../tools";

  let { deck, counts, record, results, pullable, open, gather, history, tools }: DeckProps = $props();
  type Q = "away" | "inside" | "curve" | "games";
  const bring = $derived(away(deck.slots));
  const offN = $derived(counts.missing + counts.in_box + counts.other_deck);
  const kinds = $derived(byKind(deck.slots));
  const curve = $derived(curveOf(deck.slots));
  const most = $derived(Math.max(1, ...curve.bars));
  // svelte-ignore state_referenced_locally
  let now = $state<Q | null>(bring.length ? "away" : "inside");
  let kind = $state<string | null>(null);
  const rate = $derived(record.games ? Math.round((100 * record.wins) / record.games) : 0);
  const QS = $derived<[Q, string][]>([
    ["away", offN ? t.common.cards(offN) : t.own.nothing],
    ["inside", t.common.cards(counts.cards)],
    ["curve", curve.average ? t.own.mostly(String(curve.bars.indexOf(most) + 1).replace("7", "7+")) : ""],
    ["games", record.games ? t.own.percentWon(rate) : t.decks.noGame],
  ]);
  const slide = { opacity: 0, transform: "translateX(-34px)" };
</script>

<div class="own">
  {#if !screen.panes}<div class="top">
    {#if deck.commanders[0]}<img src={cardImage(deck.commanders[0].scryfall_id, "art_crop")} alt="" style:view-transition-name="deck-art" />{/if}
    <div class="nm"><Fit text={deck.name} font={"'Bebas Neue'"} max={124} min={42} lift={0.13} once={String(deck.id)} /></div>
  </div>
  <div class="row"><Pips identity={deck.color_identity} /><button onclick={history}>{recordText(record)} ›</button><Hex n={deck.bracket} size={32} /></div>{/if}
  <div class="tools">{@render tools()}</div>
  {#each QS as [q, said] (q)}
    <section class:on={now === q}>
      <button class="ask" aria-expanded={now === q} onclick={() => (now = now === q ? null : q)}><h2>{t.own.ask[q]}</h2><small>{said}</small><i><Chevron size={20} /></i></button>
      <div class="in" inert={now !== q}><div>
        {#if now === q}<div class="pad">
          {#if q === "away"}
            {#if bring.length}<Rows slots={bring} {open} enter={slide} />{#if pullable}<button class="btn" onclick={gather}>{t.deck.gather(pullable)}</button>{/if}{:else}<p>{t.own.everyHere}</p>{/if}
          {:else if q === "inside"}
            {#each kinds as k (k.key)}
              <button class="kind" aria-expanded={kind === k.key} onclick={() => (kind = kind === k.key ? null : k.key)}><b>{k.n}</b><span>{k.name}</span>{#each k.slots.slice(0, 3) as s (s.slot_id)}<img src={cardImage(s.scryfall_id, "art_crop")} alt="" loading="lazy" />{/each}</button>
              {#if kind === k.key}<Rows slots={[...k.slots].sort((a, b) => Number(isHere(a)) - Number(isHere(b)))} {open} enter={slide} />{/if}
            {/each}
          {:else if q === "curve"}
            <div class="curve">{#each curve.bars as n, i (i)}<span>{n}<i style:height="{(n / most) * 104}px"></i>{i === 6 ? "7+" : i + 1}</span>{/each}</div>
          {:else if results.length}
            <div class="last">{#each results.slice(0, 14) as r, i (i)}<i class={r}></i>{/each}</div><p>{t.own.filledWon}</p><button class="btn" onclick={history}>{t.deck.games}</button>
          {:else}<p>{t.decks.noGame}</p>{/if}
        </div>{/if}
      </div></div>
    </section>
  {/each}
</div>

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
  .top img {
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
  .kind {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: 50px;
    text-align: left;
    font-weight: 600 !important;
  }
  .kind b {
    width: 50px;
    font: 400 36px/1 "Bebas Neue", sans-serif;
  }
  .kind span {
    flex: 1;
  }
  .kind img {
    width: 44px;
    height: 34px;
    border-radius: 6px;
    object-fit: cover;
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
    margin-bottom: 12px;
  }
  .last i {
    flex: 1;
    height: 44px;
    border-radius: 5px;
    border: 2px solid var(--on-accent);
  }
  .last .win {
    background: var(--on-accent);
  }
  .last .draw {
    border-style: dashed;
  }
</style>
