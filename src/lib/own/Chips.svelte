<script lang="ts">
  // Places to jump to in a list: a colour's types, or the guilds and shards with their mana. The one shown now is lit
  // and kept in sight.
  import Arrows from "./Arrows.svelte";
  import { stillMotion } from "$lib/prefs.svelte";
  let { items, on, go }: { items: { key: string; label: string; n: number; symbols?: string[] }[]; on: string; go: (key: string) => void } = $props();
  let row: HTMLElement | undefined = $state();
  $effect(() => {
    const b = [...(row?.children ?? [])].find((e) => (e as HTMLElement).dataset.k === on) as HTMLElement | undefined;
    if (row && b) row.scrollTo({ left: b.offsetLeft - (row.clientWidth - b.offsetWidth) / 2, behavior: stillMotion() ? "auto" : "smooth" });
  });
</script>

<div class="strip">
<div class="chips" bind:this={row}>
  {#each items as c (c.key)}
    <button class="chip" class:on={c.key === on} data-k={c.key} aria-current={c.key === on ? "true" : undefined} onclick={() => go(c.key)}
      >{#each c.symbols ?? [] as s (s)}<i class="ms ms-{s} ms-cost"></i>{/each}{c.label} <small>{c.n}</small></button
    >
  {/each}
</div>
<Arrows el={row} />
</div>

<style>
  .strip {
    position: relative;
  }
  .chips {
    position: relative;
    display: flex;
    gap: 8px;
    overflow-x: auto;
    scrollbar-width: none;
    padding: 4px var(--chips-x, 20px);
  }
  .chips .chip {
    flex: none;
    display: flex;
    align-items: center;
    gap: 5px;
    height: 40px;
    padding: 0 14px;
    border-radius: var(--own-r, 20px);
    background: var(--glass-strong);
    font-size: 14px;
    font-weight: 600;
    white-space: nowrap;
  }
  .chips .on {
    background: var(--fill);
    color: var(--on-accent);
  }
  small {
    font-weight: 500;
    opacity: 0.75;
    font-variant-numeric: tabular-nums;
  }
  .ms {
    font-size: 12px;
  }
</style>
