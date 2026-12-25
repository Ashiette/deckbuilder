<script lang="ts">
  // The colours as words; each opens on its cards.
  import { cardImage } from "$lib/api";
  import { cn } from "$lib/cardnames.svelte";
  import { locale } from "$lib/i18n";
  import { press } from "$lib/press";
  import type { CollectionProps } from "../own.svelte";
  import { screen } from "$lib/size.svelte";
  import CardGrid from "../CardGrid.svelte";
  import Fit from "../Fit.svelte";
  import { animate, entrance } from "../tools";

  let { piles, open, hold }: CollectionProps = $props();
  let key = $state<string | null | undefined>(undefined);
  const now = $derived(key === undefined ? piles[0]?.key : key);
  let shown = $state(16);
  let box: HTMLElement | undefined = $state();
  const more = (e: Event) => {
    const s = e.currentTarget as HTMLElement;
    if (s.scrollLeft + 2 * s.clientWidth > s.scrollWidth) shown += 16;
  };
  const deal = (node: HTMLElement) => [...node.children].slice(0, 6).forEach((e, i) => animate(e, [{ transform: `translateX(${220 + i * 60}px)` }, {}], { duration: 560, delay: i * 20, easing: "cubic-bezier(.1,.8,.1,1)" }));
  const arrive = () => box?.querySelectorAll(".word").forEach((e, i) => animate(e, [{ opacity: 0, transform: "translateY(60%)" }, {}], { duration: 520, delay: i * 45, easing: "cubic-bezier(.1,.8,.1,1)" }));
</script>

<div class="own" bind:this={box} use:entrance={arrive}>
  {#each piles as p (p.key)}
    <button class="word" class:on={now === p.key} aria-expanded={now === p.key} onclick={() => ((key = now === p.key ? null : p.key), (shown = 16))}>
      <i style:background={p.colour}></i><span><Fit text={p.name} font={"'Bebas Neue'"} max={84} min={40} lift={0.13} /></span><b>{p.n.toLocaleString(locale)}</b>
    </button>
    <div class="in" class:open={now === p.key} inert={now !== p.key}>
      <div>{#if now === p.key}{#if screen.panes}<div class="many"><CardGrid cards={p.cards} {open} {hold} enter={{ opacity: 0, transform: "translateX(120px)" }} step={20} /></div>{:else}<div class="strip" data-noswipe use:deal onscroll={more}>
        {#each p.cards.slice(0, shown) as c (c.oracle_id)}<button use:press={() => hold(c)} onclick={() => open(c.oracle_id, p.cards.map((x) => x.oracle_id))}><img src={cardImage(c.scryfall_id, "normal")} alt={cn(c.name, c.oracle_id)} />{#if c.qty > 1}<b>×{c.qty}</b>{/if}</button>{/each}
      </div>{/if}{/if}</div>
    </div>
  {/each}
</div>

<style>
  .many {
    padding: 6px 4px 18px;
  }
  .word {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    height: 82px;
    padding: 0 20px !important;
    text-align: left;
  }
  .word i {
    width: 9px;
    height: 60px;
    border-radius: 3px;
    flex: none;
  }
  .word span {
    flex: 1;
    min-width: 0;
    transition: color 0.25s;
  }
  .word.on span {
    color: var(--a1);
  }
  .word b {
    font: 400 34px/1 "Bebas Neue", sans-serif;
    font-variant-numeric: tabular-nums;
  }
  .in {
    display: grid;
    grid-template-rows: 0fr;
    transition: grid-template-rows 0.5s cubic-bezier(0.1, 0.8, 0.1, 1);
  }
  .in.open {
    grid-template-rows: 1fr;
  }
  .in > div {
    overflow: hidden;
    min-height: 0;
  }
  .strip {
    display: flex;
    gap: 10px;
    padding: 10px 20px 14px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .strip button {
    position: relative;
    flex: none;
    width: 163px;
    height: 227px;
  }
  .strip img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
    border-radius: 8px;
  }
  .strip b {
    position: absolute;
    right: 6px;
    bottom: 6px;
    padding: 2px 9px;
    border-radius: 7px;
    background: var(--fill);
    color: var(--on-accent);
  }
</style>
