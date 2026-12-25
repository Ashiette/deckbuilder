<script lang="ts">
  // Cards that two or more decks list: Warren says, deck by deck, whether the real card,
  // a proxy or nothing is there. Once saved, a card leaves the list.
  import { cn } from "$lib/cardnames.svelte";
  import { onDataChanged } from "$lib/undo.svelte";
  import { t } from "$lib/i18n";
  const top = t.opponents;
  import { onMount } from "svelte";
  import { cardImage, resolveSharedCard, sharedCards, type Holding, type SharedCard } from "$lib/api";

  let { onchange }: { onchange?: () => void } = $props();

  let cards = $state<SharedCard[]>([]);
  let choices = $state<Record<string, Record<number, Holding>>>({});
  let loaded = $state(false);

  async function load() {
    cards = await sharedCards();
    const c: Record<string, Record<number, Holding>> = {};
    for (const card of cards) {
      c[card.oracle_id] = {};
      for (const d of card.decks) c[card.oracle_id][d.deck_id] = d.real > 0 ? "real" : d.proxies > 0 ? "proxy" : "absent";
    }
    choices = c;
    loaded = true;
  }

  async function save(card: SharedCard) {
    const decisions = card.decks.map((d) => ({ deck_id: d.deck_id, holding: choices[card.oracle_id][d.deck_id] }));
    await resolveSharedCard(card.oracle_id, decisions);
    cards = cards.filter((c) => c.oracle_id !== card.oracle_id);
    onchange?.();
  }

  const realCount = (card: SharedCard) =>
    Object.values(choices[card.oracle_id] ?? {}).filter((h) => h === "real").length;

  const labels: [Holding, string][] = [
    ["real", top.sharedLabels.real],
    ["proxy", top.sharedLabels.proxy],
    ["absent", top.sharedLabels.absent],
  ];

  onMount(load);
  // Undo changed the data: show it again.
  onMount(() => onDataChanged(load));
</script>

<section>
  <h2>{top.shared} <small>{loaded ? top.toSort(cards.length) : ""}</small></h2>
  {#if loaded && cards.length === 0}
    <p class="hint">{top.noneShared}</p>
  {:else}
    <p class="hint">
      {top.sharedHint}
    </p>
  {/if}

  {#each cards as card (card.oracle_id)}
    <div class="card">
      <img src={cardImage(card.scryfall_id)} alt={cn(card.name, card.oracle_id)} loading="lazy" />
      <div class="body">
        <strong>{cn(card.name, card.oracle_id)}</strong>
        <small>
          {top.sharedLine(card.decks.length, realCount(card), card.in_boxes)}
        </small>
        {#each card.decks as d (d.deck_id)}
          <div class="row">
            <span>{d.deck_name}</span>
            <div class="choice">
              {#each labels as [value, label]}
                <button
                  class:on={choices[card.oracle_id][d.deck_id] === value}
                  onclick={() => (choices[card.oracle_id][d.deck_id] = value)}>{label}</button
                >
              {/each}
            </div>
          </div>
        {/each}
        <button class="save" onclick={() => save(card)}>{t.common.save}</button>
      </div>
    </div>
  {/each}
</section>

<style>
  h2 {
    margin: 0 0 0.5rem;
    font-size: 1.15rem;
  }
  h2 small,
  .hint,
  small {
    color: var(--muted);
    font-weight: normal;
  }
  .card {
    display: flex;
    gap: 0.75rem;
    padding: 0.75rem;
    margin: 0.75rem 0;
    background: var(--surface);
    border-radius: calc(8px * var(--rs));
  }
  .card img {
    width: 90px;
    height: 126px;
    border-radius: 4px;
    background: var(--surface-2);
    flex-shrink: 0;
  }
  .body {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.3rem;
  }
  .choice {
    display: flex;
  }
  .choice button {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    padding: 0.3rem 0.55rem;
    font: inherit;
    font-size: 0.85rem;
    cursor: pointer;
  }
  .choice button:first-child {
    border-radius: calc(5px * var(--rs)) 0 0 calc(5px * var(--rs));
  }
  .choice button:last-child {
    border-radius: 0 calc(5px * var(--rs)) calc(5px * var(--rs)) 0;
  }
  .choice button.on {
    background: var(--f1);
    color: var(--on-accent);
    border-color: var(--a1);
  }
  .save {
    align-self: flex-start;
    margin-top: 0.3rem;
    background: var(--line);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: calc(6px * var(--rs));
    padding: 0.4rem 0.9rem;
    font: inherit;
    cursor: pointer;
  }
</style>
