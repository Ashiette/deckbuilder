<script lang="ts">
  // A moon behind the life total, waning as the life goes; the light of the turn lies behind it.
  import type { LifeProps } from "../own.svelte";
  import { onLife, tween } from "../tools";
  import Moon from "./Moon.svelte";
  let { life, start, art, active }: LifeProps = $props();
  let w = $state(0);
  let h = $state(0);
  let share = $state(1);
  $effect(() => {
    const to = Math.max(0, Math.min(1, life / start));
    let from = -1;
    const run = tween(420, (k) => ((from = from < 0 ? share : from), (share = from + (to - from) * k)));
    return () => run.stop();
  });
  const size = $derived(Math.round(Math.min(w * 0.88, h * 0.42, 340)));
</script>

<div class="lifeart" class:active bind:clientWidth={w} bind:clientHeight={h} use:onLife={{ r: size * 0.47, life, em: 0.62, max: 96 }}>
  <i></i>
  {#if size > 0}<span><Moon {size} {share} {art} fill={art ? null : "moon"} dots={5} shade={art ? 0.75 : 0.45} /></span>{/if}
</div>

<style>
  .lifeart > * {
    position: absolute;
    left: 50%;
    top: var(--y, 50%);
    transform: translate(-50%, -50%);
  }
  i {
    width: 170%;
    aspect-ratio: 1;
    border-radius: 50%;
    background: radial-gradient(#93a2eeaa, #5a68b84d 50%, transparent 70%);
    opacity: 0;
    transition: opacity 0.9s;
  }
  .active i {
    opacity: 1;
  }
  :global(.layer[data-own="phases"] .panel > :is(.art, .shade)) {
    display: none;
  }
  :global(.layer[data-own="phases"] .panel.panel) {
    background: #0d1430;
    border-color: #ffffff1f;
  }
  :global(.layer[data-own="phases"] .panel .half) {
    color: #fff;
    padding: 0 9px;
  }
  :global(.layer[data-own="phases"] .panel .life) {
    font-size: var(--fs, 60px);
    text-shadow: 0 0 14px #0b1026, 0 0 4px #0b1026;
  }
  :global(.layer[data-own="phases"] .panel::before) {
    display: none !important;
  }
</style>
