<script lang="ts">
  // Whole cards, a few across; more are drawn as the end comes near (a colour can have hundreds).
  import { cardImage, type CollectionEntry } from "$lib/api";
  import { cn } from "$lib/cardnames.svelte";
  import { t } from "$lib/i18n";
  import { press } from "$lib/press";
  import { screen } from "$lib/size.svelte";
  import { own } from "./own.svelte";
  import { animate } from "./tools";

  let { cards, cols = 3, gap = 12, enter, step = 40, open, hold }: { cards: CollectionEntry[]; cols?: number; gap?: number; enter: Keyframe; step?: number; open: (oracle: string, list: string[]) => void; hold: (e: CollectionEntry) => void } = $props();
  let shown = $state(24);
  let grid: HTMLElement | undefined = $state();
  let end: HTMLElement | undefined = $state();
  $effect(() => {
    void cards;
    shown = 24;
    [...(grid?.children ?? [])].slice(0, 12).forEach((e, i) => animate(e, [enter, {}], { duration: 520, delay: i * step }));
  });
  $effect(() => {
    if (!end) return;
    const near = new IntersectionObserver((x) => x[0].isIntersecting && shown < cards.length && (shown += 24), { rootMargin: "900px" });
    near.observe(end);
    return () => near.disconnect();
  });
</script>

<div class="cardgrid" bind:this={grid} style:grid-template-columns={screen.panes ? "repeat(auto-fill, minmax(132px, 1fr))" : `repeat(${cols}, 1fr)`} style:gap="{gap}px">
  {#each cards.slice(0, shown) as c, i (c.oracle_id)}
    <button data-i={i} class:sel={own.card === c.oracle_id} use:press={() => hold(c)} onclick={() => open(c.oracle_id, cards.map((x) => x.oracle_id))}>
      <img src={cardImage(c.scryfall_id)} alt={cn(c.name, c.oracle_id)} loading="lazy" />
      {#if c.qty > 1}<b>×{c.qty}</b>{/if}
    </button>
  {:else}
    <p>{t.own.empty}</p>
  {/each}
</div>
{#key shown}<i bind:this={end}></i>{/key}

<style>
  .cardgrid {
    display: grid;
  }
  button {
    position: relative;
    aspect-ratio: 63 / 88;
  }
  .sel {
    outline: 3px solid var(--fill);
    outline-offset: 3px;
    border-radius: 5% / 3.6% !important;
  }
  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
    border-radius: 5% / 3.6%;
  }
  b {
    position: absolute;
    right: 4px;
    bottom: 4px;
    padding: 2px 8px;
    border-radius: 10px;
    font-size: 13px;
    background: var(--bg);
    color: var(--text);
  }
  p {
    grid-column: 1 / -1;
    padding: 20px 0;
    color: var(--muted);
  }
  i {
    display: block;
    height: 1px;
  }
</style>
