<script lang="ts">
  // Lists tab: the wishlist (cards to buy), the shopping list (what chosen decks lack), the proxy list (cards to print), opponents' profiles.
  import { keep, remember } from "$lib/api";
  import WishlistView from "$lib/WishlistView.svelte";
  import ProxiesView from "$lib/ProxiesView.svelte";
  import OpponentsView from "$lib/OpponentsView.svelte";
  import ShoppingView from "$lib/ShoppingView.svelte";

  import { pager, slide } from "$lib/pager";
  import { SvelteSet } from "svelte/reactivity";
  import { tick } from "svelte";

  const LISTS = ["wishlist", "shopping", "proxies", "opponents"] as const;
  type List = (typeof LISTS)[number];
  const LABEL: Record<List, string> = { wishlist: "Wishlist", shopping: "Shopping", proxies: "Proxies", opponents: "Opponents" };
  let which = $state<List>(remember("listsTab", "wishlist"));
  $effect(() => keep("listsTab", which));

  // The lists side by side, following the finger (lib/pager.ts); each keeps its state once opened.
  const seen = new SvelteSet<List>();
  $effect(() => {
    const i = LISTS.indexOf(which);
    seen.add(which);
    const t = setTimeout(() => [LISTS[i - 1], LISTS[i + 1]].forEach((x) => x && seen.add(x)), 400);
    return () => clearTimeout(t);
  });
  let el: HTMLElement | undefined = $state();
  let sliding = false;
  function go(l: List) {
    if (l === which || sliding || !el) return;
    seen.add(l);
    sliding = true;
    tick().then(() => slide(el!, LISTS.indexOf(which), LISTS.indexOf(l), () => ((sliding = false), (which = l))));
  }
</script>

<nav class="sub">
  {#each LISTS as l (l)}
    <button class:on={which === l} onclick={() => go(l)}>{LABEL[l]}</button>
  {/each}
</nav>
<div class="body" bind:this={el} use:pager={{ index: LISTS.indexOf(which), count: LISTS.length, onchange: (i) => (which = LISTS[i]) }}>
  {#each LISTS as l, i (l)}
    <div class="list" class:on={which === l} data-page={i}>
      {#if seen.has(l)}
        {#if l === "wishlist"}
          <WishlistView />
        {:else if l === "shopping"}
          <ShoppingView />
        {:else if l === "proxies"}
          <ProxiesView />
        {:else}
          <OpponentsView />
        {/if}
      {/if}
    </div>
  {/each}
</div>

<style>
  /* The current list in the flow; the others laid out but invisible on top of it, clipped to its height. */
  .body {
    position: relative;
    overflow: clip;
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
    gap: 0.25rem;
    margin-bottom: 0.75rem;
  }
  .sub button {
    flex: 1;
    max-width: 10rem;
    background: none;
    border: 1px solid var(--line);
    color: inherit;
    padding: 0.4rem;
    border-radius: 0.3rem;
    cursor: pointer;
  }
  .sub button.on {
    background: var(--line);
    font-weight: 600;
  }
</style>
