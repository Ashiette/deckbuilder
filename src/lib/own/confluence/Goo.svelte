<script lang="ts">
  // Shapes that run together where they are close, like drops. On the phone a filter does it; on the PC, `blobs`
  // are drawn as curves (blobs.ts says why).
  import type { Snippet } from "svelte";
  import { screen } from "$lib/size.svelte";
  import { necks, type Blob } from "./blobs";
  let { children, blobs = [], blur = 11 }: { children?: Snippet; blobs?: Blob[]; blur?: number } = $props();
  const id = $props.id();
  const drawn = $derived(!children && screen.size === "pc");
  const between = $derived(drawn ? necks(blobs) : []);
</script>

{#if drawn}
  <svg class="goo drawn" aria-hidden="true">
    {#each between as n, i (i)}
      {#if n.a.fill === n.b.fill}<path d={n.path} style:fill={n.a.fill} />{:else}
        <linearGradient id="{id}-{i}" gradientUnits="userSpaceOnUse" x1={n.a.x + n.a.d / 2} y1={n.a.y + n.a.d / 2} x2={n.b.x + n.b.d / 2} y2={n.b.y + n.b.d / 2}><stop offset=".35" style:stop-color={n.a.fill} /><stop offset=".65" style:stop-color={n.b.fill} /></linearGradient>
        <path d={n.path} fill="url(#{id}-{i})" />
      {/if}
    {/each}
    {#each blobs as b, i (i)}<circle cx={b.x + b.d / 2} cy={b.y + b.d / 2} r={b.d / 2} style:fill={b.fill} />{/each}
  </svg>
{:else}
  <svg width="0" height="0" aria-hidden="true"><filter {id} x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur in="SourceGraphic" stdDeviation={blur} /><feColorMatrix values="1 0 0 0 0 0 1 0 0 0 0 0 1 0 0 0 0 0 24 -10" /></filter></svg>
  <div class="goo" style:filter="url(#{id})">{#if children}{@render children()}{:else}{#each blobs as b, i (i)}<i style:width="{b.d}px" style:height="{b.d}px" style:background={b.fill} style:transform="translate({b.x}px, {b.y}px)"></i>{/each}{/if}</div>
{/if}

<style>
  svg {
    position: absolute;
  }
  .goo {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .drawn {
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .goo > :global(i) {
    position: absolute;
    display: block;
    border-radius: 50%;
  }
  .goo > i {
    left: 0;
    top: 0;
  }
</style>
