<script lang="ts">
  // A drawing 412 wide, as in the mock-ups, fitted to the room it has: what is inside is placed in its own
  // pixels. (Scaled, not zoomed: every web view measures it the same way.) On a tablet or PC it does not grow
  // without end: `max` times its size, centred. With `below` (everything under the picture, from `cut` down), a
  // wide room puts that part beside the picture instead.
  import type { Snippet } from "svelte";
  import { screen } from "$lib/size.svelte";
  let {
    height,
    children,
    below,
    cut = 0,
    beside = 430,
    width = 412,
    max = 1.25,
    fit = false,
  }: { height: number; children: Snippet; below?: Snippet; cut?: number; /** Its height with the two parts side by side. */ beside?: number; width?: number; max?: number; /** Never taller than the window (tablet, PC): it is turned as a whole. */ fit?: boolean } = $props();
  let w = $state(412);
  let tall = $state(0);
  const two = $derived(!!below && w >= 640);
  const W = $derived(two ? 850 : width);
  const H = $derived(two ? beside : height);
  // A phone's drawing always fills the screen from edge to edge.
  const k = $derived(screen.size === "phone" ? w / W : Math.min(max, w / W, (fit || (below && !two)) && tall ? Math.max(below ? 0.85 : 0.7, (tall - (below ? 110 : 190)) / H) : 9));
</script>

<svelte:window bind:innerHeight={tall} />

<div class="fit" bind:clientWidth={w} style:height="{H * k}px">
  <div class="stage" data-stage={W} class:two style:width="{W}px" style:height="{H}px" style:left="{(w - W * k) / 2}px" style:transform="scale({k})">
    {@render children()}
    {#if below}<div class="below" style:transform={two ? `translate(438px, ${(beside - (height - cut)) / 2 - cut}px)` : undefined}>{@render below()}</div>{/if}
  </div>
</div>

<style>
  .fit {
    position: relative;
  }
  .stage {
    position: absolute;
    top: 0;
    transform-origin: 0 0;
  }
  .below {
    position: absolute;
    left: 0;
    top: 0;
    width: 412px;
  }
</style>
