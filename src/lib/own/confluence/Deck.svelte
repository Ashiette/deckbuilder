<script lang="ts">
  // The commander in a drop, what is to bring in a smaller one: a tap keeps only those cards. Gathered, they run into the deck.
  import { cardImage } from "$lib/api";
  import { t } from "$lib/i18n";
  import { cn } from "$lib/cardnames.svelte";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import { screen } from "$lib/size.svelte";
  import type { DeckProps } from "../own.svelte";
  import Art from "../Art.svelte";
  import Stage from "../Stage.svelte";
  import { animate, recordText } from "../tools";
  import Goo from "./Goo.svelte";

  let { deck, counts, record, pullable, gather, history, tools, cards, onlyAway, setAway }: DeckProps = $props();
  const nAway = $derived(counts.missing + counts.in_box + counts.other_deck);
  const nHere = $derived(counts.cards - nAway);
  let inEl: HTMLElement | undefined = $state();
  let was = -1;
  $effect(() => {
    const n = nHere;
    if (was >= 0 && n > was) animate(inEl, [{ transform: "scale(1.03,.97)" }, { offset: 0.5, transform: "scale(.99,1.01)" }, { transform: "none" }], { duration: 600 });
    was = n;
  });
</script>

<div class="own">
  {#if !screen.panes}<Stage height={444}>
    <Goo><i style="width:330px;height:330px;left:-90px;top:-130px;background:var(--glass-strong)"></i><i style="width:170px;height:170px;left:276px;top:222px;background:var(--a1)"></i></Goo>
    {#if deck.commanders[0]}<div class="blob"><Art of={deck.commanders} name="deck-art" /></div>{/if}
    <div class="what">
      <h2>{deck.commanders.length ? deck.commanders.map((c) => cn(c.name, c.oracle_id)).join(" + ") : deck.name}</h2>
      <div><Pips identity={deck.color_identity} /><button onclick={history}>{recordText(record)} ›</button><Hex n={deck.bracket} size={30} /></div>
    </div>
  </Stage>{/if}
  <div class="tools">{@render tools()}</div>
  <div class="two" bind:this={inEl}>
    <button class="drop" class:on={!onlyAway} aria-pressed={!onlyAway} onclick={() => setAway(false)}><b class="num">{nHere}</b>{t.own.inTheDeck}</button>
    <button class="drop" class:on={onlyAway} disabled={!nAway} aria-pressed={onlyAway} onclick={() => setAway(!onlyAway)}><b class="num">{nAway}</b>{t.own.notHere}</button>
    {#if pullable}<button class="gather" onclick={gather}>{t.deck.gather(pullable)}</button>{/if}
  </div>
</div>
{@render cards(null)}

<style>
  .blob {
    position: absolute;
    left: 26px;
    top: 4px;
    width: 360px;
    height: 350px;
    overflow: hidden;
    border-radius: 63% 37% 54% 46% / 55% 48% 52% 45%; /* as on Home */
  }
  .blob :global(:is(img, art-pair)) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .what {
    position: absolute;
    left: 24px;
    right: 24px;
    top: 368px;
  }
  h2 {
    font-family: "Unbounded Variable", Unbounded, var(--font);
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.04em;
    line-height: 1.15;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .what div {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 8px;
  }
  .what button {
    flex: 1;
    text-align: left;
    color: var(--muted);
  }
  .tools {
    padding: 0 14px;
  }
  .two {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: 10px 14px 12px;
  }
  .drop {
    flex: 1;
    min-height: 56px !important;
    padding: 0 16px !important;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    border-radius: 28px 28px 28px 10px !important;
    background: var(--glass) !important;
  }
  .drop + .drop {
    border-radius: 10px 28px 28px 28px !important;
  }
  .drop.on {
    background: var(--a1) !important;
    color: var(--on-accent) !important;
    font-weight: 700 !important;
  }
  .drop:disabled {
    opacity: 0.5;
  }
  .drop b {
    font-size: 21px;
  }
  .gather {
    flex: 1 0 100%;
    height: 48px;
    padding: 0 18px !important;
    border-radius: 22px !important;
    background: var(--fill) !important;
    color: var(--on-accent) !important;
    font-weight: 700 !important;
  }
</style>
