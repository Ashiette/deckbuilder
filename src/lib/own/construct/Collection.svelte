<script lang="ts">
  // On the light sheet, always: a column per colour, its colour on top; the column chosen is filled.
  import { locale } from "$lib/i18n";
  import { designStyle } from "$lib/designs";
  import { theme } from "$lib/theme.svelte";
  import type { CollectionProps } from "../own.svelte";
  import CardGrid from "../CardGrid.svelte";
  import Fit from "../Fit.svelte";
  import { animate, entrance } from "../tools";

  let { piles, open, hold }: CollectionProps = $props();
  let key = $state("");
  const pile = $derived(piles.find((p) => p.key === key) ?? piles[0]);
  const most = $derived(Math.max(1, ...piles.map((p) => p.n)));
  const paper = $derived(designStyle("construct", theme.palette, false));
  let cols: HTMLElement | undefined = $state();
  const arrive = () => cols?.querySelectorAll(".rise").forEach((e, i) => animate(e, [{ transform: "translateY(130px)" }, {}], { duration: 620, delay: 80 + i * 45, easing: "cubic-bezier(.75,0,.1,1)" }));
</script>

<div class="own sheet" style={paper} use:entrance={arrive}>
  <div class="cols" bind:this={cols}>
    {#each piles as p (p.key)}
      {@const h = 6 + (p.n / most) * 112}
      <button aria-pressed={p === pile} aria-label="{p.name}: {p.n}" onclick={() => (key = p.key)}>
        <span class="rise">
          <b style:bottom="{h + 13}px">{p.n.toLocaleString(locale)}</b>
          <i class="cap" style:bottom="{h}px" style:background={p.colour}></i>
          <i class="col" style:height="{h}px"><i class:on={p === pile} style:background={p.colour}></i></i>
        </span>
      </button>
    {/each}
    <i class="nd" style="left:0;top:0"></i><i class="nd" style="left:100%;top:0"></i><i class="nd" style="left:0;top:100%"></i><i class="nd" style="left:100%;top:100%"></i>
  </div>
  <header><span><Fit text={pile.name} font={"'Gasoek One'"} max={36} min={20} share={1} once={pile.key} /></span><sup>{pile.n.toLocaleString(locale)}</sup></header>
  <CardGrid cards={pile.cards} cols={4} gap={8} {open} {hold} enter={{ clipPath: "inset(0 0 100% 0)" }} />
</div>

<style>
  .sheet {
    margin-top: 4px;
    padding: 12px 24px 24px;
    background: var(--bg);
    color: var(--text);
    min-height: 70vh;
  }
  .cols {
    position: relative;
    display: flex;
    height: 156px;
    border: 1px solid var(--line-strong);
  }
  button {
    flex: 1;
  }
  .cols > button {
    position: relative;
    overflow: hidden;
    border-right: 1px solid var(--line-strong) !important;
  }
  .rise {
    position: absolute;
    inset: 0;
  }
  b {
    position: absolute;
    left: 0;
    right: 0;
    text-align: center;
    font-size: 13.5px;
    font-variant-numeric: tabular-nums;
  }
  .cap,
  .col {
    position: absolute;
    left: 7px;
    right: 7px;
    border: 1.5px solid var(--text);
  }
  .cap {
    height: 9px;
  }
  .col {
    bottom: 0;
    border-top: 0;
  }
  .col i {
    position: absolute;
    inset: 0;
    transform: scaleY(0);
    transform-origin: 50% 100%;
    transition: transform 0.5s cubic-bezier(0.75, 0, 0.1, 1);
  }
  .col .on {
    transform: none;
  }
  .nd {
    position: absolute;
    width: 7px;
    height: 7px;
    margin: -3px;
    background: var(--text);
  }
  header {
    display: flex;
    margin: 14px 0 10px;
  }
  header span {
    max-width: 280px;
    flex: 0 1 280px;
  }
  sup {
    font-size: 15px;
    font-weight: 700;
    margin-left: auto;
  }
</style>
