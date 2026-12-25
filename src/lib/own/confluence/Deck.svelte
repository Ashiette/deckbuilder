<script lang="ts">
  // The cards to bring lie in a drop of their own, over the deck's; gathered, they run into it.
  import { cardImage } from "$lib/api";
  import { t } from "$lib/i18n";
  import { cn } from "$lib/cardnames.svelte";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import { screen } from "$lib/size.svelte";
  import type { DeckProps } from "../own.svelte";
  import Rows from "../Rows.svelte";
  import Stage from "../Stage.svelte";
  import { animate, away, byKind, isHere, recordText } from "../tools";
  import Goo from "./Goo.svelte";

  let { deck, counts, record, pullable, open, gather, history, tools }: DeckProps = $props();
  const bring = $derived(away(deck.slots));
  const kinds = $derived(byKind(deck.slots.filter(isHere)));
  const nHere = $derived(counts.cards - counts.missing - counts.in_box - counts.other_deck);
  let inEl: HTMLElement | undefined = $state();
  let was = -1;
  $effect(() => {
    const n = nHere;
    if (was >= 0 && n > was) animate(inEl, [{ transform: "scale(1.03,.97)" }, { offset: 0.5, transform: "scale(.99,1.01)" }, { transform: "none" }], { duration: 600 });
    was = n;
  });
</script>

<div class="own">
  {#if !screen.panes}<Stage height={330}>
    <Goo><i style="width:250px;height:250px;left:250px;top:-70px;background:var(--glass-strong)"></i><i style="width:104px;height:104px;left:-22px;top:122px;background:var(--a1)"></i></Goo>
    {#if deck.commanders[0]}<div class="blob"><img src={cardImage(deck.commanders[0].scryfall_id, "art_crop")} alt="" style:view-transition-name="deck-art" /></div>{/if}
    <div class="what">
      <h2>{deck.commanders.length ? deck.commanders.map((c) => cn(c.name, c.oracle_id)).join(" + ") : deck.name}</h2>
      <div><Pips identity={deck.color_identity} /><button onclick={history}>{recordText(record)} ›</button><Hex n={deck.bracket} size={30} /></div>
    </div>
  </Stage>{/if}
  <div class="tools">{@render tools()}</div>
  {#if bring.length}
    <section class="bring">
      <header><h3>{t.own.toBring(counts.missing + counts.in_box + counts.other_deck)}</h3>{#if pullable}<button class="gather" onclick={gather}>{t.deck.gather(pullable)}</button>{/if}</header>
      <Rows slots={bring} {open} />
    </section>
  {/if}
  <section class="inside" bind:this={inEl}>
    <header><h3>{t.own.inTheDeck}</h3><b class="num">{nHere}</b></header>
    {#each kinds as k (k.key)}<h4>{k.name} <small>{k.n}</small></h4><Rows slots={k.slots} {open} />{/each}
  </section>
</div>

<style>
  .own {
    --thumb-r: 50% 50% 50% 14px;
  }
  .blob {
    position: absolute;
    left: 12px;
    top: 4px;
    width: 388px;
    height: 236px;
    overflow: hidden;
    border-radius: 54% 46% 42% 58% / 48% 40% 60% 52%;
  }
  .blob img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .what {
    position: absolute;
    left: 24px;
    right: 24px;
    top: 254px;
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
  section {
    margin: 10px 14px 0;
    padding: 14px 18px 10px;
    background: var(--glass);
  }
  .bring {
    border-radius: 32px 32px 32px 10px;
  }
  .inside {
    border-radius: 10px 32px 32px 32px;
  }
  header {
    display: flex;
    align-items: center;
    min-height: 44px;
  }
  h3 {
    flex: 1;
    font-size: 19px;
  }
  h4 {
    margin: 12px 0 2px;
    font-size: 14px;
    color: var(--muted);
  }
  .gather {
    height: 44px;
    padding: 0 18px !important;
    border-radius: 22px !important;
    background: var(--fill) !important;
    color: var(--on-accent) !important;
    font-weight: 700 !important;
  }
</style>
