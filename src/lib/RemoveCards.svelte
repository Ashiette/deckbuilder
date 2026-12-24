<script lang="ts">
  // Removing several cards from a deck: its real copies go to one box, chosen here (the last one used first).
  import { t } from "$lib/i18n";
  const tsl = t.slots;
  import Sheet from "$lib/Sheet.svelte";
  import { keep, places, remember, removeManyFromDeck, type Place, type SlotView } from "$lib/api";

  let {
    deckId,
    deckName,
    slots,
    onclose,
    ondone,
  }: {
    deckId: number;
    deckName: string;
    slots: SlotView[];
    onclose: () => void;
    ondone: (message: string) => unknown;
  } = $props();

  let boxes = $state<Place[]>([]);
  let box = $state<number | null>(remember("removeToBox", null));
  let busy = $state(false);
  let error = $state("");
  const oracles = $derived([...new Set(slots.map((x) => x.oracle_id))]);
  const real = $derived(slots.filter((x) => !/^Basic /.test(x.type_line)).reduce((n, x) => n + x.here, 0));
  places()
    .then((p) => {
      boxes = p.filter((x) => x.kind === "box");
      if (!boxes.some((b) => b.id === box)) box = boxes[0]?.id ?? null;
    })
    .catch((e) => (error = String(e)));

  async function remove() {
    busy = true;
    error = "";
    try {
      const toBox = real ? box : null;
      if (toBox !== null) keep("removeToBox", toBox);
      const n = oracles.length;
      const r = await removeManyFromDeck(deckId, oracles, toBox);
      let m = tsl.removedFrom(tsl.nCards(n), deckName);
      if (r.moved) m += ` ${tsl.movedToBox(r.moved, boxes.find((b) => b.id === toBox)?.name ?? "")}`;
      if (r.discarded) m += ` ${tsl.droppedMixed(r.discarded)}`;
      await ondone(m);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<Sheet label={tsl.removeFromDeck} {onclose}>
  <h3 class="sheet-title">{tsl.removeQ(tsl.nCards(oracles.length), deckName)}</h3>
  <p class="muted small">{tsl.removeNote}</p>
  {#if real}
    <label class="boxpick">
      {tsl.realGo(real)}
      <select bind:value={box}>
        {#each boxes as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
      </select>
    </label>
    {#if !boxes.length}<p class="error">{tsl.boxFirst}</p>{/if}
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
  <div class="sheet-acts">
    <button class="danger" disabled={busy || (real > 0 && box === null)} onclick={remove}>{tsl.remove}</button>
    <button onclick={onclose}>{t.common.cancel}</button>
  </div>
</Sheet>

<style>
  .sheet-title {
    margin: 0 0 10px;
  }
  .small {
    font-size: 12.5px;
  }
  .boxpick {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin: 10px 0;
  }
  .sheet-acts {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }
  .danger,
  .error {
    color: var(--danger);
  }
</style>
