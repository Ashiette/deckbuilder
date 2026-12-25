<script lang="ts">
  // Lists tab (round 39): the wishlist (cards to buy), the shopping list (what chosen decks lack), the proxy
  // list (cards to print), opponents' profiles. Phone and tablet: sub-tabs with counts, swiped sideways;
  // PC: the four lists in a column on the left (keys 1 to 4). Each list keeps its state once opened.
  import { keep, remember } from "$lib/api";
  import { t } from "$lib/i18n";
  const tl = t.lists;
  import Heart from "@lucide/svelte/icons/heart";
  import ShoppingCart from "@lucide/svelte/icons/shopping-cart";
  import Printer from "@lucide/svelte/icons/printer";
  import Swords from "@lucide/svelte/icons/swords";
  import WishlistView from "$lib/WishlistView.svelte";
  import ProxiesView from "$lib/ProxiesView.svelte";
  import OpponentsView from "$lib/OpponentsView.svelte";
  import ShoppingView from "$lib/ShoppingView.svelte";
  import { pager, slide } from "$lib/pager";
  import { screen } from "$lib/size.svelte";
  import { tabActive } from "$lib/tabs";
  import { forList } from "$lib/listkeys";
  import { SvelteSet } from "svelte/reactivity";
  import { tick } from "svelte";

  let { onplay }: { onplay?: (uid: string) => void } = $props();
  const active = tabActive();

  const LISTS = ["wishlist", "shopping", "proxies", "opponents"] as const;
  type List = (typeof LISTS)[number];
  const LABEL = tl.names as Record<List, string>;
  const ICON = { wishlist: Heart, shopping: ShoppingCart, proxies: Printer, opponents: Swords };
  let which = $state<List>(remember("listsTab", "wishlist"));
  $effect(() => keep("listsTab", which));
  // Counts on the tabs: cards wished, cards to buy, cards ticked to print, profiles.
  let counts = $state<Record<List, number | null>>({ wishlist: null, shopping: null, proxies: null, opponents: null });

  // The lists side by side, following the finger (lib/pager.ts). The one showing first; the others soon
  // after, so their counts show.
  const seen = new SvelteSet<List>();
  $effect(() => {
    seen.add(which);
    const t = setTimeout(() => LISTS.forEach((x) => seen.add(x)), 400);
    return () => clearTimeout(t);
  });
  const pc = $derived(screen.size === "pc");
  let el: HTMLElement | undefined = $state();
  let sliding = false;
  function go(l: List) {
    if (l === which || sliding) return;
    seen.add(l);
    if (pc || !el) return void (which = l);
    sliding = true;
    tick().then(() => slide(el!, LISTS.indexOf(which), LISTS.indexOf(l), () => ((sliding = false), (which = l))));
  }
  function keys(e: KeyboardEvent) {
    if (!active() || !forList(e)) return;
    const n = Number(e.key);
    if (n >= 1 && n <= 4) go(LISTS[n - 1]);
  }
</script>

<svelte:window onkeydown={keys} />

<div class="lists" class:pc>
  {#if pc}
    <aside class="side glass">
      <small class="muted">{t.nav.lists}</small>
      {#each LISTS as l, i (l)}
        {@const Icon = ICON[l]}
        <button class:on={which === l} onclick={() => go(l)}>
          <Icon size={18} />
          {LABEL[l]}
          <b>{counts[l] ?? ""}</b>
        </button>
      {/each}
      {#if !screen.finger}
        <p class="keys muted"><kbd>1</kbd>–<kbd>4</kbd> {tl.keys[0]} · <kbd>↑</kbd><kbd>↓</kbd> {tl.keys[1]} · <kbd>{t.common.key.esc}</kbd> {tl.keys[2]}</p>
      {/if}
    </aside>
  {:else}
    <nav class="sub">
      {#each LISTS as l (l)}
        <button class:on={which === l} onclick={() => go(l)}>{LABEL[l]}{#if counts[l]}<sup>{counts[l]}</sup>{/if}</button>
      {/each}
    </nav>
  {/if}
  <div class="body" bind:this={el} use:pager={{ index: LISTS.indexOf(which), count: LISTS.length, onchange: (i) => (which = LISTS[i]) }}>
    {#each LISTS as l, i (l)}
      <div class="list" class:on={which === l} data-page={i}>
        {#if seen.has(l)}
          {#if l === "wishlist"}
            <WishlistView shown={which === l} oncount={(n) => (counts.wishlist = n)} />
          {:else if l === "shopping"}
            <ShoppingView shown={which === l} oncount={(n) => (counts.shopping = n)} />
          {:else if l === "proxies"}
            <ProxiesView shown={which === l} oncount={(n) => (counts.proxies = n)} />
          {:else}
            <OpponentsView shown={which === l} oncount={(n) => (counts.opponents = n)} {onplay} />
          {/if}
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  /* Phone and tablet: the lists fill the screen, so a swipe in empty space below a short list still
     changes list (not tab). */
  :global(.content:has(> .lists:not(.pc))) {
    min-height: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
  }
  .lists:not(.pc) {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .lists:not(.pc) .body {
    flex: 1;
  }
  .lists.pc {
    display: grid;
    grid-template-columns: 230px minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .side {
    position: sticky;
    top: var(--content-top, 0px);
    height: calc(var(--page-h, calc(100dvh - var(--top-h, 0px))) - 40px);
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 14px 10px;
    background: var(--glass-strong);
  }
  .side small {
    padding: 0 8px 8px;
    font-size: 13px;
  }
  .side button {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 11px 14px;
    border-radius: calc(14px * var(--rp));
    background: none;
    border: 1px solid transparent;
    color: var(--muted);
    font-size: 15px;
    text-align: left;
  }
  .side button b {
    margin-left: auto;
    font-weight: 500;
    font-size: 13px;
  }
  .side button.on {
    background: color-mix(in srgb, var(--a1) 18%, transparent);
    border-color: color-mix(in srgb, var(--a1) 50%, transparent);
    color: var(--text);
  }
  .side button.on :global(svg) {
    color: var(--a1);
  }
  .keys {
    margin-top: auto;
    padding: 0 8px;
    font-size: 12px;
    line-height: 1.8;
  }
  kbd {
    font: inherit;
    padding: 0 5px;
    border: 1px solid var(--edge);
    border-radius: calc(5px * var(--rs));
  }
  /* The current list in the flow; the others laid out but invisible on top of it, clipped to its height. */
  .body {
    position: relative;
    overflow: clip;
    min-width: 0;
  }
  .list {
    min-width: 0;
  }
  .list:not(.on) {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    visibility: hidden;
  }
  .list:global(.peek) {
    visibility: visible;
  }
  .sub {
    display: flex;
    padding: 4px;
    margin-bottom: 12px;
    border-radius: var(--r-pill);
    background: var(--glass-strong);
    border: 1px solid var(--edge);
  }
  .sub button {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    color: var(--muted);
    padding: 8px 4px;
    border-radius: var(--r-pill);
    font-size: 14px;
    white-space: nowrap;
  }
  .sub button sup {
    font-size: 10px;
    margin-left: 2px;
  }
  .sub button.on {
    background: var(--fill);
    color: var(--on-accent, #fff);
    box-shadow: 0 0 16px var(--glow);
  }
</style>
