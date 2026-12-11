<script lang="ts">
  // Lists tab: the wishlist (cards to buy) and the proxy list (cards to print).
  import { keep, remember } from "$lib/api";
  import WishlistView from "$lib/WishlistView.svelte";
  import ProxiesView from "$lib/ProxiesView.svelte";

  let which = $state<"wishlist" | "proxies">(remember("listsTab", "wishlist"));
  $effect(() => keep("listsTab", which));
</script>

<nav class="sub">
  <button class:on={which === "wishlist"} onclick={() => (which = "wishlist")}>Wishlist</button>
  <button class:on={which === "proxies"} onclick={() => (which = "proxies")}>Proxies</button>
</nav>
<div class="body">
  {#if which === "wishlist"}
    <WishlistView />
  {:else}
    <ProxiesView />
  {/if}
</div>

<style>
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
