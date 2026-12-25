<script lang="ts">
  // Recon's table: forty ticks round the life total, one per life; the rest of the look is designs/recon.css.
  import type { LifeProps } from "../own.svelte";
  import { onLife, TAU } from "../tools";
  let { life, start, active }: LifeProps = $props();
  let w = $state(0);
  let h = $state(0);
  const R = $derived(Math.min(w * 0.46, h * 0.23, 170));
</script>

<div class="lifeart" use:onLife={{ r: R }} bind:clientWidth={w} bind:clientHeight={h}>
  {#if R > 0}
    <svg width={2 * R} height={2 * R} viewBox="-100 -100 200 200" fill="none" class:active>
      <circle r="98" /><circle r="66" />
      {#each { length: 40 } as _, i (i)}
        {@const a = (i / 40) * TAU}
        <line class:lit={i < Math.round((life / start) * 40)} x1={Math.sin(a) * 76} y1={-Math.cos(a) * 76} x2={Math.sin(a) * 90} y2={-Math.cos(a) * 90} />
      {/each}
      {#if active}<circle class="scan" r="98" pathLength="100" />{/if}
    </svg>
  {/if}
</div>

<style>
  svg {
    position: absolute;
    left: 50%;
    top: var(--y, 50%);
    transform: translate(-50%, -50%);
    stroke: color-mix(in srgb, var(--a1) 45%, transparent);
  }
  line {
    stroke-width: 1.6;
    transition: stroke 0.3s;
  }
  .lit {
    stroke: #fff;
    stroke-width: 3.4;
  }
  .scan {
    stroke: var(--a1);
    stroke-width: 3;
    stroke-dasharray: 22 78;
    animation: scan 5s linear infinite;
  }
  @keyframes scan {
    to {
      stroke-dashoffset: -100;
    }
  }
  :global(html.still) .scan {
    animation: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .scan {
      animation: none;
    }
  }
  /* The picture and its veil go under the ring. */
  :global(.layer[data-own="recon"] .panel) {
    isolation: isolate;
  }
  :global(.layer[data-own="recon"] .panel > :is(.art, .shade)) {
    z-index: -1;
  }
</style>
