<script lang="ts">
  // Shapes that run together where they are close, like drops.
  import type { Snippet } from "svelte";
  let { children, blur = 11 }: { children: Snippet; blur?: number } = $props();
  const id = $props.id();
</script>

<svg width="0" height="0" aria-hidden="true"><filter {id} x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur in="SourceGraphic" stdDeviation={blur} /><feColorMatrix values="1 0 0 0 0 0 1 0 0 0 0 0 1 0 0 0 0 0 24 -10" /></filter></svg>
<div class="goo" style:filter="url(#{id})">{@render children()}</div>

<style>
  svg {
    position: absolute;
  }
  .goo {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .goo > :global(i) {
    position: absolute;
    display: block;
    border-radius: 50%;
  }
</style>
