<script lang="ts">
  // A deck's small moon, as full as the deck is ready: beside its name in the list under Home's orbits.
  import type { HomeDeck } from "$lib/api";
  import { readiness } from "$lib/moon";
  import Moon from "./Moon.svelte";
  let { deck }: { deck: HomeDeck } = $props();
</script>

<Moon size={40} share={readiness(deck)} art={deck.commanders.map((c) => c.scryfall_id)} dots={2.4} />
