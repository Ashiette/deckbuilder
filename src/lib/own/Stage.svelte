<script lang="ts">
  // A drawing 412 wide, as in the mock-ups, fitted to the screen's width: what is inside is placed in its own
  // pixels. (Scaled, not zoomed: every web view measures it the same way.)
  import type { Snippet } from "svelte";
  let { height, children, cls = "" }: { height: number; children: Snippet; cls?: string } = $props();
  let w = $state(412);
</script>

<div class="fit {cls}" bind:clientWidth={w} style:height="{(height * w) / 412}px">
  <div class="stage" data-stage="412" style:height="{height}px" style:transform="scale({w / 412})">{@render children()}</div>
</div>

<style>
  .fit {
    position: relative;
  }
  .stage {
    position: absolute;
    left: 0;
    top: 0;
    width: 412px;
    transform-origin: 0 0;
  }
</style>
