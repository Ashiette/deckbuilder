<script lang="ts">
  // The actions on several chosen cards of a deck (its list, and the build screen's Added list):
  // Where…, Wishlist, Proxy list, Remove….
  import { t } from "$lib/i18n";
  const tsl = t.slots;
  import Heart from "@lucide/svelte/icons/heart";
  import Package from "@lucide/svelte/icons/package";
  import Printer from "@lucide/svelte/icons/printer";
  import Trash from "@lucide/svelte/icons/trash-2";
  import { addToProxies, addToWishlist, proxyLang, type SlotView } from "$lib/api";
  import type { Picker } from "$lib/picker.svelte";
  import PlaceCards from "$lib/PlaceCards.svelte";
  import RemoveCards from "$lib/RemoveCards.svelte";
  import SelectBar from "$lib/SelectBar.svelte";

  let {
    deckId,
    deckName,
    slots,
    keys,
    picker,
    layer = false,
    onchange,
    notify,
  }: {
    deckId: number;
    deckName: string;
    slots: SlotView[];
    /** The slots that can be chosen now, for Select all. */
    keys: number[];
    picker: Picker<number>;
    /** Over a full screen (no bottom bar under it). */
    layer?: boolean;
    onchange: () => unknown;
    notify: (message: string) => void;
  } = $props();

  const chosen = $derived(slots.filter((x) => picker.has(x.slot_id)));
  let busy = $state(false);
  let sheet = $state<"place" | "remove" | null>(null);

  async function done(message: string) {
    sheet = null;
    picker.stop();
    notify(message);
    await onchange();
  }
  async function run(what: () => Promise<string>) {
    busy = true;
    try {
      await done(await what());
    } catch (e) {
      notify(String(e));
    } finally {
      busy = false;
    }
  }
  const toWishlist = () =>
    run(async () => {
      const want = chosen.filter((x) => x.here < x.qty);
      for (const x of want) await addToWishlist(x.oracle_id, Math.max(1, x.qty - x.here), deckId);
      return want.length ? tsl.addedWishlist(tsl.nCards(want.length)) : tsl.allChosenHere;
    });
  const toProxies = () =>
    run(async () => {
      const all = chosen;
      for (const x of all) await addToProxies("card", x.scryfall_id, 1, deckId, proxyLang());
      return tsl.addedProxies(tsl.nCards(all.length));
    });
</script>

<SelectBar {picker} {keys} {layer}>
  <button class="primary" disabled={busy || !chosen.length} onclick={() => (sheet = "place")}><Package size={16} /> {tsl.whereDots}</button>
  <button disabled={busy || !chosen.length} onclick={toWishlist}><Heart size={16} /> {tsl.wishlist}</button>
  <button disabled={busy || !chosen.length} onclick={toProxies}><Printer size={16} /> {tsl.proxyList}</button>
  <button class="danger" disabled={busy || !chosen.length} onclick={() => (sheet = "remove")}><Trash size={16} /> {tsl.removeDots}</button>
</SelectBar>

{#if sheet === "place"}
  <PlaceCards {deckId} slots={chosen} boards={!layer} onclose={() => (sheet = null)} ondone={done} />
{:else if sheet === "remove"}
  <RemoveCards {deckId} {deckName} slots={chosen} onclose={() => (sheet = null)} ondone={done} />
{/if}
