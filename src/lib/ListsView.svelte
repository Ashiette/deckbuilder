<script lang="ts">
  // Lists tab: the wishlist (cards to buy), the shopping list (what chosen decks lack), the proxy list (cards to print), opponents' profiles.
  import { keep, remember } from "$lib/api";
  import WishlistView from "$lib/WishlistView.svelte";
  import ProxiesView from "$lib/ProxiesView.svelte";
  import OpponentsView from "$lib/OpponentsView.svelte";
  import ShoppingView from "$lib/ShoppingView.svelte";

  let which = $state<"wishlist" | "shopping" | "proxies" | "opponents">(remember("listsTab", "wishlist"));
  $effect(() => keep("listsTab", which));
</script>

<nav class="sub">
  <button class:on={which === "wishlist"} onclick={() => (which = "wishlist")}>Wishlist</button>
  <button class:on={which === "shopping"} onclick={() => (which = "shopping")}>Shopping</button>
  <button class:on={which === "proxies"} onclick={() => (which = "proxies")}>Proxies</button>
  <button class:on={which === "opponents"} onclick={() => (which = "opponents")}>Opponents</button>
</nav>
<div class="body">
  {#if which === "wishlist"}
    <WishlistView />
  {:else if which === "shopping"}
    <ShoppingView />
  {:else if which === "proxies"}
    <ProxiesView />
  {:else}
    <OpponentsView />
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
