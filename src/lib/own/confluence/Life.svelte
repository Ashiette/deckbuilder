<script lang="ts">
  // A drop as large as the life in it.
  import type { LifeProps } from "../own.svelte";
  import { onLife, tween } from "../tools";
  let { life, active, seat }: LifeProps = $props();
  const COLOURS = ["#f2b8c6", "#f3bb90", "#d3ec5f", "#a9d6f2", "#cdbcf4", "#a5e6cb"];
  let h = $state(400);
  let w = $state(200);
  const goal = $derived(Math.max(48, 38 + Math.sqrt(Math.max(0, Math.min(life, 160))) * 5.6) * Math.max(0.75, Math.min(1.5, h / 430)));
  let r = $state(0);
  let dir = 1, was = 0;
  $effect(() => {
    const to = Math.min(goal, w * 0.46);
    let from = -1;
    dir = to >= was ? 1 : -1;
    was = to;
    const run = tween(560, (k) => ((from = from < 0 ? r || to : from), (r = from + (to - from) * k + Math.sin(k * Math.PI * 3) * (1 - k) * 4 * dir)));
    return () => run.stop();
  });
</script>

<div class="lifeart" use:onLife={{ r, life, em: 0.8, max: 66 }} bind:clientWidth={w} bind:clientHeight={h}><i class:active style:width="{2 * r}px" style:height="{2 * r}px" style:background={COLOURS[seat % 6]}></i></div>

<style>
  i {
    position: absolute;
    left: 50%;
    top: var(--y, 50%);
    transform: translate(-50%, -50%);
    border-radius: 50%;
  }
  .active {
    box-shadow: 0 0 0 7px #131a4b, 0 0 0 11px #d3ec5f;
  }
  :global(.layer[data-own="confluence"] .panel > :is(.art, .shade)) {
    display: none;
  }
  :global(.layer[data-own="confluence"] .panel.panel) {
    background: #1c2468;
    border: none;
    box-shadow: none;
  }
  :global(.layer[data-own="confluence"] .panel .life) {
    color: #131a4b;
    font-family: "Unbounded Variable", Unbounded, sans-serif;
    font-weight: 600;
    letter-spacing: -0.05em;
    font-size: var(--fs, 44px);
    cursor: grab;
    text-shadow: none;
  }
  :global(.layer[data-own="confluence"] .panel .life::before),
  :global(.layer[data-own="confluence"] .panel::before) {
    display: none !important;
  }
  :global(.layer[data-own="confluence"] .panel .half) {
    color: #fff;
  }
  /* Drawn on the drop when it is large, beside it when it is small: readable on both. */
  :global(.layer[data-own="confluence"] .panel .half svg) {
    padding: 4px;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: #1c2468;
  }
  :global(.layer[data-own="confluence"] .panel .life .delta) {
    left: 50%;
    top: 80%;
    margin: 0;
    transform: translateX(-50%);
    font-size: 0.4em;
    text-shadow: none;
    color: #0b5c38;
  }
  :global(.layer[data-own="confluence"] .panel .life .delta.neg) {
    color: #a3122c;
  }
</style>
