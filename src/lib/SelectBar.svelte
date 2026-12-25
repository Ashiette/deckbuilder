<script lang="ts" generics="K extends string | number">
  // The bar shown while choosing several items of a list: how many, Select all / Unselect all,
  // the list's actions, and Done. Above the tab bar on the phone; Android's back gesture closes it.
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n";
  const td = t.decks;
  import { untrack } from "svelte";
  import X from "@lucide/svelte/icons/x";
  import { portal } from "$lib/portal";
  import { BACK, backable } from "$lib/back";
  import type { Picker } from "$lib/picker.svelte";
  import { screen } from "$lib/size.svelte";
  import { tabActive } from "$lib/tabs";

  let {
    picker,
    keys,
    noun = "card",
    layer = false,
    children,
  }: {
    picker: Picker<K>;
    /** Every item that can be chosen now (for Select all). */
    keys: K[];
    noun?: string;
    /** Over a full-screen layer: no bottom bar under it, and Back closes it before the layer. */
    layer?: boolean;
    /** The actions, as buttons. */
    children: Snippet;
  } = $props();

  // Tabs stay open: the bar shows only while its tab is the one on screen.
  const active = tabActive();
  $effect(() => {
    if (active()) return untrack(() => backable(() => picker.stop(), layer ? BACK.overlay : BACK.choosing));
  });
  $effect(() => {
    if (!active()) return;
    document.body.classList.add("picking");
    return () => document.body.classList.remove("picking");
  });
  const all = $derived(picker.allOf(keys));
  // Moved to <body>, so the bottom bar's height is worked out here (as in +page.svelte).
  const bottom = $derived(layer ? 0 : screen.size === "short" ? 64 : screen.wide ? 0 : 90);
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && active() && !document.querySelector("[role=dialog]") && picker.stop()} />

{#if active()}
<div use:portal>
  <div class="selbar" style:--below="{bottom}px" role="toolbar" aria-label={td.selectedLabel(noun)}>
    <div class="top">
      <button class="close" onclick={() => picker.stop()} aria-label={t.common.done}><X size={18} /></button>
      <strong>{td.selected(noun, picker.count)}</strong>
      <button class="pill" onclick={() => (all ? picker.setMany(keys, false) : picker.setMany(keys, true))}>
        {all ? td.unselectAll : td.selectAll}
      </button>
    </div>
    <div class="acts">{@render children()}</div>
  </div>
</div>
{/if}

<style>
  .selbar {
    position: fixed;
    z-index: 40;
    left: 50%;
    transform: translateX(-50%);
    bottom: calc(var(--below) + 10px + env(safe-area-inset-bottom));
    width: min(96vw, 640px);
    padding: 10px 12px;
    border-radius: calc(20px * var(--rp));
    /* Solid enough that the rows under it never show through its text. */
    background: color-mix(in srgb, var(--bg) 94%, transparent);
    border: 1px solid var(--edge);
    -webkit-backdrop-filter: blur(14px);
    backdrop-filter: blur(14px);
    display: flex;
    flex-direction: column;
    gap: 8px;
    box-shadow: 0 8px 30px rgba(0, 0, 0, 0.35);
    animation: up 160ms ease;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .top strong {
    flex: 1;
    font-size: 15px;
  }
  .close {
    width: 34px;
    height: 34px;
    padding: 0;
    border-radius: var(--r-pill);
    display: grid;
    place-items: center;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .acts :global(button) {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 12px;
    border-radius: var(--r-pill);
    font-size: 14px;
  }
  .acts :global(button.danger) {
    color: var(--danger);
  }
  @keyframes up {
    from {
      transform: translate(-50%, 16px);
      opacity: 0;
    }
  }
</style>
