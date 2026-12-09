<script lang="ts">
  // Collection tab: every card in the storage boxes (and in decks, with the toggle),
  // in collapsible sections: colour group > card type > rarity.
  import { onMount } from "svelte";
  import { cardImage, collectionEntries, keep, remember, type CollectionEntry } from "$lib/api";
  import {
    COLOR_ORDER,
    RARITY_ORDER,
    TYPE_ORDER,
    capitalise,
    colorGroups,
    colorLabel,
    plural,
    rarityGroup,
    typeGroup,
  } from "$lib/grouping";
  import ManaCost from "$lib/ManaCost.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";

  let entries = $state<CollectionEntry[]>([]);
  let loaded = $state(false);
  let split = $state(remember("split", false));
  let includeDecks = $state(remember("includeDecks", false));
  let view = $state<"grid" | "list">(remember("view", "grid"));
  let collapsed = $state<Record<string, boolean>>(remember("collapsed", {}));
  let search = $state("");
  let open = $state<string | null>(null);

  async function load() {
    entries = await collectionEntries(includeDecks);
    loaded = true;
  }

  $effect(() => keep("split", split));
  $effect(() => keep("view", view));
  $effect(() => keep("collapsed", collapsed));

  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

  type Rarity = { key: string; cards: CollectionEntry[]; count: number };
  type Type = { key: string; rarities: Rarity[]; count: number };
  type Group = { key: string; types: Type[]; count: number };

  const tree = $derived.by<Group[]>(() => {
    const q = fold(search.trim());
    const map = new Map<string, Map<string, Map<string, CollectionEntry[]>>>();
    for (const e of entries) {
      if (q && !fold(e.name).includes(q)) continue;
      for (const g of colorGroups(e.colors, e.type_line, split)) {
        const t = typeGroup(e.type_line);
        const r = rarityGroup(e.rarity);
        const gm = map.get(g) ?? new Map();
        const tm = gm.get(t) ?? new Map();
        tm.set(r, [...(tm.get(r) ?? []), e]);
        gm.set(t, tm);
        map.set(g, gm);
      }
    }
    const sum = (cards: CollectionEntry[]) => cards.reduce((n, c) => n + c.qty, 0);
    return COLOR_ORDER.filter((g) => map.has(g)).map((g) => {
      const gm = map.get(g)!;
      const types = TYPE_ORDER.filter((t) => gm.has(t)).map((t) => {
        const tm = gm.get(t)!;
        const rarities = RARITY_ORDER.filter((r) => tm.has(r)).map((r) => {
          const cards = tm.get(r)!.sort((a, b) => a.name.localeCompare(b.name));
          return { key: r, cards, count: sum(cards) };
        });
        return { key: t, rarities, count: rarities.reduce((n, r) => n + r.count, 0) };
      });
      return { key: g, types, count: types.reduce((n, t) => n + t.count, 0) };
    });
  });

  const total = $derived(entries.reduce((n, e) => n + e.qty, 0));

  function toggle(key: string) {
    collapsed[key] = !collapsed[key];
  }
  function setAll(value: boolean) {
    const c: Record<string, boolean> = {};
    for (const g of tree) {
      c[g.key] = value;
      for (const t of g.types) {
        c[`${g.key}|${t.key}`] = value;
        for (const r of t.rarities) c[`${g.key}|${t.key}|${r.key}`] = value;
      }
    }
    collapsed = c;
  }

  // Symbols shown next to a colour group's name.
  const symbols = (g: string) =>
    g === "lands" ? ["land"] : g === "colorless" ? ["c"] : g.toLowerCase().split("");

  onMount(load);
</script>

<div class="bar">
  <input class="search" placeholder="Search a card…" bind:value={search} />
  <label><input type="checkbox" bind:checked={split} /> Split multicolour</label>
  <label>
    <input type="checkbox" bind:checked={includeDecks} onchange={() => (keep("includeDecks", includeDecks), load())} />
    Include cards in decks
  </label>
  <div class="seg">
    <button class:on={view === "grid"} onclick={() => (view = "grid")}>Grid</button>
    <button class:on={view === "list"} onclick={() => (view = "list")}>List</button>
  </div>
  <button class="link" onclick={() => setAll(true)}>Collapse all</button>
  <button class="link" onclick={() => setAll(false)}>Expand all</button>
</div>

{#if loaded && entries.length === 0}
  <p class="hint">No cards yet: import a binder CSV from the Import tab.</p>
{:else if loaded}
  <p class="hint">{total} cards{search ? ` · showing matches for “${search}”` : ""}</p>
{/if}

{#each tree as g (g.key)}
  <section class="group">
    <button class="head h1" onclick={() => toggle(g.key)}>
      <span class="arrow" class:shut={collapsed[g.key]}>▾</span>
      <span class="pips">{#each symbols(g.key) as s}<i class="ms ms-{s} ms-cost ms-shadow"></i>{/each}</span>
      {colorLabel(g.key)} <span class="count">{g.count}</span>
    </button>
    {#if !collapsed[g.key]}
      {#each g.types as t (t.key)}
        {@const tk = `${g.key}|${t.key}`}
        <button class="head h2" onclick={() => toggle(tk)}>
          <span class="arrow" class:shut={collapsed[tk]}>▾</span>
          {plural(t.key)} <span class="count">{t.count}</span>
        </button>
        {#if !collapsed[tk]}
          {#each t.rarities as r (r.key)}
            {@const rk = `${tk}|${r.key}`}
            <button class="head h3" onclick={() => toggle(rk)}>
              <span class="arrow" class:shut={collapsed[rk]}>▾</span>
              <span class="rarity {r.key}">●</span>
              {plural(t.key)} – {capitalise(r.key)} <span class="count">{r.count}</span>
            </button>
            {#if !collapsed[rk]}
              {#if view === "grid"}
                <div class="grid">
                  {#each r.cards as c (c.oracle_id)}
                    <button class="tile" onclick={() => (open = c.oracle_id)}>
                      <img src={cardImage(c.scryfall_id)} alt={c.name} loading="lazy" />
                      <span class="badges">
                        {#if c.qty > 1}<span class="badge">×{c.qty}</span>{/if}
                        {#if c.foil}<span class="badge foil">foil</span>{/if}
                        {#if c.in_decks.length}<span class="badge deck">deck</span>{/if}
                      </span>
                    </button>
                  {/each}
                </div>
              {:else}
                <ul class="list">
                  {#each r.cards as c (c.oracle_id)}
                    <li>
                      <button onclick={() => (open = c.oracle_id)}>
                        <img src={cardImage(c.scryfall_id)} alt="" loading="lazy" />
                        <span class="name">{c.name}</span>
                        <ManaCost cost={c.mana_cost} />
                        <span class="qty">{c.qty > 1 ? `×${c.qty}` : ""}</span>
                      </button>
                      {#if c.in_decks.length}
                        <small class="decks">In {c.in_decks.map(([d]) => d).join(", ")}</small>
                      {/if}
                    </li>
                  {/each}
                </ul>
              {/if}
            {/if}
          {/each}
        {/if}
      {/each}
    {/if}
  </section>
{/each}

{#if open}
  <CardDetailView oracleId={open} onclose={() => (open = null)} />
{/if}

<style>
  .bar {
    position: sticky;
    top: 0;
    z-index: 5;
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: center;
    padding: 0.5rem 0;
    background: #17171a;
  }
  .search {
    flex: 1 1 12rem;
    background: #222226;
    color: inherit;
    border: 1px solid #3a3a40;
    border-radius: 6px;
    padding: 0.45rem 0.6rem;
    font: inherit;
  }
  label {
    display: flex;
    gap: 0.3rem;
    align-items: center;
    white-space: nowrap;
  }
  .seg {
    display: flex;
  }
  .seg button {
    background: #2a2a2f;
    color: inherit;
    border: 1px solid #3a3a40;
    padding: 0.3rem 0.7rem;
    font: inherit;
    cursor: pointer;
  }
  .seg button:first-child {
    border-radius: 5px 0 0 5px;
  }
  .seg button:last-child {
    border-radius: 0 5px 5px 0;
  }
  .seg button.on {
    background: #e0a526;
    color: #17171a;
    border-color: #e0a526;
  }
  .link {
    background: none;
    border: none;
    color: #8b8a88;
    text-decoration: underline;
    cursor: pointer;
    font: inherit;
    padding: 0;
  }
  .hint {
    color: #8b8a88;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    width: 100%;
    background: none;
    border: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    padding: 0.45rem 0;
  }
  .h1 {
    font-size: 1.15rem;
    font-weight: 700;
    border-bottom: 1px solid #2c2c31;
    margin-top: 0.6rem;
  }
  .h2 {
    font-weight: 600;
    padding-left: 0.8rem;
  }
  .h3 {
    font-size: 0.92rem;
    color: #c9c7c3;
    padding-left: 1.6rem;
  }
  .arrow {
    display: inline-block;
    transition: transform 0.15s;
    color: #8b8a88;
  }
  .arrow.shut {
    transform: rotate(-90deg);
  }
  .count {
    color: #8b8a88;
    font-weight: normal;
    font-size: 0.85em;
  }
  .pips {
    display: inline-flex;
    gap: 2px;
  }
  .rarity.common {
    color: #c9c9c9;
  }
  .rarity.uncommon {
    color: #9fc3d6;
  }
  .rarity.rare {
    color: #e0c068;
  }
  .rarity.mythic {
    color: #e8743a;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(105px, 1fr));
    gap: 0.5rem;
    padding: 0.3rem 0 0.8rem 1.6rem;
  }
  .tile {
    position: relative;
    padding: 0;
    border: none;
    background: none;
    cursor: pointer;
  }
  .tile img {
    width: 100%;
    aspect-ratio: 146 / 204;
    border-radius: 5px;
    background: #222226;
    display: block;
  }
  .badges {
    position: absolute;
    left: 4px;
    bottom: 4px;
    display: flex;
    gap: 3px;
  }
  .badge {
    font-size: 0.7rem;
    font-weight: 700;
    padding: 0.05rem 0.3rem;
    border-radius: 3px;
    background: rgb(0 0 0 / 0.75);
    color: #fff;
  }
  .badge.foil {
    background: #6c4fb0;
  }
  .badge.deck {
    background: #2d6a4f;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0 0 0.6rem 1.6rem;
  }
  .list li {
    border-bottom: 1px solid #232327;
  }
  .list button {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    width: 100%;
    background: none;
    border: none;
    color: inherit;
    font: inherit;
    text-align: left;
    padding: 0.3rem 0;
    cursor: pointer;
  }
  .list img {
    width: 34px;
    height: 47px;
    border-radius: 3px;
    background: #222226;
  }
  .list .name {
    flex: 1;
  }
  .list .qty {
    min-width: 2.2rem;
    text-align: right;
    color: #b9b7b3;
  }
  .decks {
    display: block;
    color: #7fb894;
    padding: 0 0 0.3rem 2.7rem;
  }
</style>
