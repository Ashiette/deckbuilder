<script lang="ts">
  // The colours as words; each opens on its cards.
  import { tick } from "svelte";
  import { locale } from "$lib/i18n";
  import { scrollBox } from "$lib/tabs";
  import type { CollectionProps } from "../own.svelte";
  import Sections from "../Sections.svelte";
  import Fit from "../Fit.svelte";
  import { animate, entrance } from "../tools";

  let { piles, open, hold }: CollectionProps = $props();
  let key = $state<string | null | undefined>(undefined);
  const now = $derived(key === undefined ? piles[0]?.key : key);
  let box: HTMLElement | undefined = $state();
  async function go(k: string) {
    const sc = scrollBox(box);
    key = k;
    await tick();
    const w = box?.querySelector<HTMLElement>(`[data-word="${k}"]`), top = box?.closest(".page")?.querySelector<HTMLElement>(".top")?.offsetHeight ?? 0;
    if (w) sc.scrollTo({ top: sc.scrollTop + w.getBoundingClientRect().top - (sc === document.documentElement ? 0 : sc.getBoundingClientRect().top) - top });
  }
  const arrive = () => box?.querySelectorAll(".word").forEach((e, i) => animate(e, [{ opacity: 0, transform: "translateY(60%)" }, {}], { duration: 520, delay: i * 45, easing: "cubic-bezier(.1,.8,.1,1)" }));
</script>

<div class="own" bind:this={box} use:entrance={arrive}>
  {#each piles as p (p.key)}
    <button class="word" data-word={p.key} class:on={now === p.key} aria-expanded={now === p.key} onclick={() => (key = now === p.key ? null : p.key)}>
      <i style:background={p.colour}></i><span><Fit text={p.name} font={"'Bebas Neue'"} max={84} min={40} lift={0.13} /></span><b>{p.n.toLocaleString(locale)}</b>
    </button>
    <div class="in" class:open={now === p.key} inert={now !== p.key}>
      <div>{#if now === p.key}<Sections parts={p.parts} {piles} on={[p.key]} pick={go} {open} {hold} enter={{ opacity: 0, transform: "translateX(120px)" }} step={20} />{/if}</div>
    </div>
  {/each}
</div>

<style>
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
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: 0fr;
    transition: grid-template-rows 0.5s cubic-bezier(0.1, 0.8, 0.1, 1);
  }
  .in.open {
    grid-template-rows: 1fr;
  }
  .in > div {
    overflow: hidden;
    overflow: clip;
    min-height: 0;
  }
</style>
