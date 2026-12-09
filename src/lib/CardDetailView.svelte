<script lang="ts">
  // Full view of one card: picture, rules text, the copies owned and where they are,
  // and the decks whose list asks for it. Opens over the current screen.
  import { onMount } from "svelte";
  import { cardDetail, cardImage, type CardDetail } from "$lib/api";
  import ManaCost from "$lib/ManaCost.svelte";

  let { oracleId, onclose }: { oracleId: string; onclose: () => void } = $props();

  let d = $state<CardDetail | null>(null);
  let error = $state("");
  let shown = $state(""); // scryfall id of the printing shown
  let back = $state(false);

  onMount(async () => {
    try {
      d = await cardDetail(oracleId);
      shown = d.copies.find((c) => !c.is_proxy)?.scryfall_id ?? d.copies[0]?.scryfall_id ?? "";
    } catch (e) {
      error = String(e);
    }
  });

  const hasBack = $derived(d?.copies.find((c) => c.scryfall_id === shown)?.has_back ?? false);

  // Rules text with mana symbols drawn as icons.
  function pieces(text: string | null): { t?: string; s?: string }[] {
    if (!text) return [];
    return text.split(/(\{[^}]+\})/).map((p) =>
      /^\{[^}]+\}$/.test(p) ? { s: p.slice(1, -1).toLowerCase().replace("/", "") } : { t: p },
    );
  }

  const faces = $derived(
    d
      ? d.faces.length
        ? d.faces
        : [{ name: d.name, mana_cost: d.mana_cost, type_line: d.type_line, oracle_text: d.oracle_text, power: d.power, toughness: d.toughness, loyalty: d.loyalty }]
      : [],
  );
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="overlay" onclick={onclose}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="panel" onclick={(e) => e.stopPropagation()}>
    <button class="close" onclick={onclose} aria-label="Close">×</button>
    {#if error}
      <p class="error">{error}</p>
    {:else if d}
      <div class="top">
        <div class="picture">
          {#if shown}<img src={cardImage(shown, "normal", back)} alt={d.name} />{/if}
          {#if hasBack}<button onclick={() => (back = !back)}>Turn over</button>{/if}
        </div>
        <div class="text">
          {#each faces as f, i}
            {#if i > 0}<hr />{/if}
            <h2>{f.name} <ManaCost cost={f.mana_cost} /></h2>
            <p class="type">{f.type_line}</p>
            <p class="rules">
              {#each pieces(f.oracle_text) as p}{#if p.s}<i class="ms ms-{p.s} ms-cost"></i>{:else}{p.t}{/if}{/each}
            </p>
            {#if f.power != null}<p class="pt">{f.power}/{f.toughness}</p>{/if}
            {#if f.loyalty != null}<p class="pt">Loyalty {f.loyalty}</p>{/if}
          {/each}
          <p class="tags">
            {#if d.game_changer}<span class="tag gc">Game Changer</span>{/if}
            {#if d.commander_legality === "banned"}<span class="tag ban">Banned in Commander</span>{/if}
          </p>
        </div>
      </div>

      <h3>Copies</h3>
      <table>
        <tbody>
          {#each d.copies as c}
            <tr class:active={c.scryfall_id === shown} onclick={() => ((shown = c.scryfall_id), (back = false))}>
              <td>{c.qty}×</td>
              <td>{c.set_code} {c.collector_number}<br /><small>{c.set_name}</small></td>
              <td>
                {c.rarity}{c.finish !== "normal" ? ` · ${c.finish}` : ""}{c.lang && c.lang !== "en" ? ` · ${c.lang}` : ""}
                {#if c.is_proxy}<span class="tag">proxy</span>{/if}
              </td>
              <td>{c.location_kind === "deck" ? "Deck" : "Box"}: {c.location_name}</td>
              <td class="price">{c.price_eur != null ? `${c.price_eur.toFixed(2)} €` : ""}</td>
            </tr>
          {/each}
        </tbody>
      </table>

      {#if d.wanted_by.length}
        <h3>In decklists</h3>
        <p>{d.wanted_by.map(([n, q]) => (q > 1 ? `${n} (${q})` : n)).join(" · ")}</p>
      {/if}

      {#if shown}
        <p class="credit">Card data and images: Scryfall.</p>
      {/if}
    {:else}
      <p>Loading…</p>
    {/if}
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.75);
    display: flex;
    justify-content: center;
    align-items: flex-start;
    overflow-y: auto;
    z-index: 10;
  }
  .panel {
    position: relative;
    background: #1c1c20;
    margin: 1rem;
    padding: 1rem;
    border-radius: 12px;
    width: 100%;
    max-width: 52rem;
  }
  .close {
    position: absolute;
    top: 0.4rem;
    right: 0.6rem;
    background: none;
    border: none;
    color: #8b8a88;
    font-size: 1.8rem;
    cursor: pointer;
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    gap: 1rem;
  }
  .picture {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    align-items: center;
  }
  .picture img {
    width: 250px;
    max-width: 80vw;
    border-radius: 12px;
  }
  .text {
    flex: 1;
    min-width: 15rem;
  }
  h2 {
    font-size: 1.2rem;
    margin: 0 2rem 0.2rem 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  .type {
    color: #b9b7b3;
    margin: 0 0 0.5rem;
  }
  .rules {
    white-space: pre-line;
    line-height: 1.45;
  }
  .pt {
    font-weight: 600;
  }
  h3 {
    margin: 1.2rem 0 0.4rem;
    font-size: 1rem;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.9rem;
  }
  td {
    padding: 0.4rem 0.3rem;
    border-bottom: 1px solid #2c2c31;
    vertical-align: top;
  }
  tr {
    cursor: pointer;
  }
  tr.active {
    background: #26262b;
  }
  .price {
    text-align: right;
    white-space: nowrap;
  }
  small,
  .credit {
    color: #8b8a88;
  }
  .credit {
    font-size: 0.75rem;
    margin-top: 1rem;
  }
  .tag {
    display: inline-block;
    font-size: 0.75rem;
    padding: 0.05rem 0.4rem;
    border-radius: 4px;
    background: #33333a;
    margin-left: 0.3rem;
  }
  .gc {
    background: #5a4512;
  }
  .ban {
    background: #6a2020;
  }
  button {
    background: #2c2c31;
    color: inherit;
    border: 1px solid #3a3a40;
    border-radius: 6px;
    padding: 0.4rem 0.8rem;
    font: inherit;
    cursor: pointer;
  }
  .error {
    color: #e07a6a;
  }
</style>
