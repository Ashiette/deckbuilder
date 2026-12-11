<script lang="ts">
  // "Remove from deck": the deck's list stops asking for the card.
  // Real copies still in the deck must go somewhere, so a box is chosen first;
  // proxies and basic lands there are simply dropped. One confirming tap either way.
  import { onMount } from "svelte";
  import { keep, places, remember, removeFromDeck, type Place } from "$lib/api";

  let {
    deckId,
    deckName,
    oracleId,
    cardName,
    real,
    proxies,
    basic,
    onremoved,
  }: {
    deckId: number;
    deckName: string;
    oracleId: string;
    cardName: string;
    /** Real copies of the card in this deck. */
    real: number;
    proxies: number;
    basic: boolean;
    onremoved: (message: string) => void;
  } = $props();

  let asking = $state(false);
  let boxes = $state<Place[]>([]);
  let box = $state<number | null>(remember("removeToBox", null));
  let busy = $state(false);
  let error = $state("");

  const needsBox = $derived(real > 0 && !basic);
  const droppedWord = (n: number) => (basic ? (n > 1 ? "basic lands" : "basic land") : n > 1 ? "proxies" : "proxy");
  const dropped = $derived(proxies + (basic ? real : 0));

  onMount(async () => {
    boxes = (await places()).filter((p) => p.kind === "box");
    if (box === null || !boxes.some((b) => b.id === box)) box = boxes[0]?.id ?? null;
  });

  async function remove() {
    busy = true;
    error = "";
    try {
      if (needsBox && box !== null) keep("removeToBox", box);
      const r = await removeFromDeck(deckId, oracleId, needsBox ? box : null);
      const boxName = boxes.find((b) => b.id === box)?.name ?? "";
      let m = `${cardName} removed from ${deckName}.`;
      if (r.moved) m += ` ${r.moved} ${r.moved > 1 ? "copies" : "copy"} moved to box ${boxName}.`;
      if (r.discarded) m += ` ${r.discarded} ${droppedWord(r.discarded)} dropped.`;
      asking = false;
      onremoved(m);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if !asking}
  <button class="remove" onclick={() => (asking = true)}>Remove from deck</button>
{:else}
  <span class="ask">
    {#if needsBox}
      {#if boxes.length}
        <span>
          {real > 1 ? `The ${real} copies here go` : "The copy here goes"} to box
          <select bind:value={box} aria-label="Box">
            {#each boxes as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
          </select>
        </span>
      {:else}
        <span class="error">A copy is still in this deck and there is no box to put it in: import a box first.</span>
      {/if}
    {/if}
    {#if dropped}
      <span>{dropped} {droppedWord(dropped)} in the deck will be dropped.</span>
    {/if}
    <button class="danger" disabled={busy || (needsBox && box === null)} onclick={remove}>Remove {cardName}</button>
    <button onclick={() => ((asking = false), (error = ""))}>Keep</button>
    {#if error}<span class="error">{error}</span>{/if}
  </span>
{/if}

<style>
  .ask {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    align-items: center;
  }
  button {
    background: var(--line);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 6px;
    padding: 0.35rem 0.7rem;
    font: inherit;
    font-size: 0.85rem;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
  }
  .remove {
    color: #e8a09a;
  }
  .danger {
    background: #7a2a2a;
    border-color: #8a3a3a;
  }
  select {
    background: var(--line);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 6px;
    padding: 0.2rem 0.3rem;
    font: inherit;
    font-size: 0.85rem;
  }
  .error {
    color: var(--danger);
  }
</style>
