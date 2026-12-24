<script lang="ts">
  // What a deck holds against a usual skeleton (cards, ramp, draw…), as a row of small bars.
  // Build tab and a deck's build screen.
  import { t } from "$lib/i18n";
  import type { Tally } from "$lib/api";
  const tb = t.build;

  let { tally, warn }: { tally: Tally; /** Too low shows in red: only once the deck takes shape. */ warn: boolean } = $props();

  const CELLS: { key: keyof Tally; of: number; low?: number }[] = [
    { key: "cards", of: 100 },
    { key: "ramp", of: 10, low: 5 },
    { key: "draw", of: 10, low: 5 },
    { key: "removal", of: 8, low: 4 },
    { key: "board_wipe", of: 3, low: 2 },
    { key: "lands", of: 36 },
  ];
</script>

<div class="lpanel tally">
  {#each CELLS as c (c.key)}
    {@const v = tally[c.key]}
    <div class:low={(warn && c.low != null && v < c.low) || (c.key === "cards" && v > 100)}>
      <b>{v}</b>
      <span class="bar"><i style:width="{Math.min(100, (100 * v) / c.of)}%"></i></span>
      <small>{tb.bars[c.key]}</small>
      <small class="of">{tb.ofGoal(c.of)}</small>
    </div>
  {/each}
</div>

<style>
  .tally {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 4px;
    text-align: center;
    padding: 10px 6px;
    margin-top: 0;
  }
  b {
    display: block;
    font-size: 21px;
    font-weight: 600;
    line-height: 1.1;
  }
  small {
    display: block;
    font-size: 11px;
    color: var(--muted);
  }
  .of {
    opacity: 0.7;
  }
  .bar {
    display: block;
    height: 4px;
    border-radius: 2px;
    background: var(--faint);
    margin: 5px 6px 3px;
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--a1);
  }
  .low b {
    color: var(--danger);
  }
  .low .bar i {
    background: var(--danger);
  }
</style>
