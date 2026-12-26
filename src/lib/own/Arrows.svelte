<script lang="ts">
  // With a mouse, a row that goes on past its edge says so: an arrow on that side, which moves it on by a click
  // (dragging works too). Put next to the row, in a parent that is `position: relative`.
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import { t } from "$lib/i18n";
  import { stillMotion } from "$lib/prefs.svelte";
  import { screen } from "$lib/size.svelte";
  let { el }: { el: HTMLElement | undefined } = $props();
  let before = $state(false);
  let after = $state(false);
  $effect(() => {
    if (!el || !screen.mouse) return;
    const box = el;
    const look = () => ((before = box.scrollLeft > 4), (after = box.scrollLeft + box.clientWidth < box.scrollWidth - 4));
    look();
    const size = new ResizeObserver(look), items = new MutationObserver(look);
    size.observe(box);
    items.observe(box, { childList: true, subtree: true, characterData: true });
    box.addEventListener("scroll", look, { passive: true });
    return () => (size.disconnect(), items.disconnect(), box.removeEventListener("scroll", look));
  });
  const go = (d: number) => el?.scrollBy({ left: d * el.clientWidth * 0.75, behavior: stillMotion() ? "auto" : "smooth" });
</script>

{#if screen.mouse}
  {#if before}<button class="arr" onclick={() => go(-1)} aria-label={t.own.before}><ChevronLeft size={18} /></button>{/if}
  {#if after}<button class="arr after" onclick={() => go(1)} aria-label={t.own.after}><ChevronRight size={18} /></button>{/if}
{/if}

<style>
  .arr {
    position: absolute;
    left: 2px;
    top: 50%;
    translate: 0 -50%;
    z-index: 3;
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    min-height: 0;
    padding: 0 !important;
    border: 1px solid var(--line-strong) !important;
    border-radius: 50% !important;
    background: var(--bg2) !important;
    color: var(--text) !important;
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.35) !important;
    cursor: pointer;
  }
  .after {
    left: auto;
    right: 2px;
  }
  .arr:hover {
    border-color: var(--a1) !important;
  }
</style>
