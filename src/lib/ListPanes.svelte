<script lang="ts">
  // A list with a pane beside it (Lists, round 39): tablet, phone sideways and PC; the phone shows the
  // list alone (each list opens its item its own way there). The pane stays in view while the list scrolls.
  import type { Snippet } from "svelte";
  import { screen } from "$lib/size.svelte";

  let { list, pane }: { list: Snippet; pane?: Snippet } = $props();
  const panes = $derived(screen.panes && !!pane);
</script>

<div class="lp" class:panes class:pc={screen.size === "pc"} class:short={screen.size === "short"}>
  <div class="main">{@render list()}</div>
  {#if panes && pane}
    <aside class="side" data-noswipe>{@render pane()}</aside>
  {/if}
</div>

<style>
  .lp.panes {
    display: grid;
    grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .lp.short {
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
  }
  .lp.pc {
    grid-template-columns: minmax(0, 1.6fr) minmax(400px, 1fr);
  }
  .main {
    min-width: 0;
  }
  .side {
    position: sticky;
    top: var(--content-top, 0px);
    height: calc(var(--page-h, calc(100dvh - var(--top-h, 0px))) - var(--bottom-h, 0px) - 40px - env(safe-area-inset-bottom));
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: none;
    border-radius: calc(22px * var(--rp));
    background: var(--glass-strong);
    border: 1px solid var(--edge);
  }
</style>
