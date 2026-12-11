<script lang="ts">
  // Collection tab: every card in the storage boxes (and in decks, with the toggle),
  // in collapsible sections: colour group > card type > rarity.
  import { onDataChanged } from "$lib/undo.svelte";
  import { onMount } from "svelte";
  import { addToProxies, addToWishlist, cardImage, collectionEntries, keep, proxyLang, remember, type CollectionEntry } from "$lib/api";
  import { press } from "$lib/press";
  import { pinch } from "$lib/pinch";
  import Sheet from "$lib/Sheet.svelte";
  import Info from "@lucide/svelte/icons/info";
  import Heart from "@lucide/svelte/icons/heart";
  import Printer from "@lucide/svelte/icons/printer";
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
  let cols = $state<number>(remember("collectionCols", 3));
  $effect(() => keep("collectionCols", cols));
  let zoom = $state(1);
  let origin = $state<[number, number]>([0, 0]);
  let collapsed = $state<Record<string, boolean>>(remember("collapsed", {}));
  let search = $state("");
  let open = $state<string | null>(null);
  // Long press (right click on the PC): the whole card, big, with quick actions.
  let peek = $state<CollectionEntry | null>(null);
  let peekMsg = $state("");
  async function quick(f: () => Promise<unknown>, done: string) {
    try {
      await f();
      peekMsg = done;
    } catch (e) {
      peekMsg = String(e);
    }
  }

  // ---------- Filters ----------
  type Filters = {
    text: boolean; // search the rules text too
    colors: string[]; // W U B R G C
    colorMode: "any" | "all" | "within";
    type: string;
    cmcMin: number | null;
    cmcMax: number | null;
    rarities: string[];
    set: string;
    place: string; // "" | "box:<name>" | "deck:<name>"
    foil: boolean;
    proxies: boolean;
  };
  const NO_FILTERS: Filters = {
    text: false,
    colors: [],
    colorMode: "any",
    type: "",
    cmcMin: null,
    cmcMax: null,
    rarities: [],
    set: "",
    place: "",
    foil: false,
    proxies: false,
  };
  let f = $state<Filters>({ ...NO_FILTERS, ...remember("filters", {}) });
  let showFilters = $state(false);
  $effect(() => keep("filters", $state.snapshot(f)));
  const activeFilters = $derived(
    (f.colors.length ? 1 : 0) +
      (f.type ? 1 : 0) +
      (f.cmcMin != null || f.cmcMax != null ? 1 : 0) +
      (f.rarities.length ? 1 : 0) +
      (f.set ? 1 : 0) +
      (f.place ? 1 : 0) +
      (f.foil ? 1 : 0) +
      (f.proxies ? 1 : 0),
  );
  const toggleIn = (list: string[], v: string) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);
  const allSets = $derived(
    [...new Map(entries.flatMap((e) => e.sets)).entries()].sort((a, b) => a[1].localeCompare(b[1])),
  );
  const allBoxes = $derived([...new Set(entries.flatMap((e) => e.boxes))].sort());
  const allDecks = $derived([...new Set(entries.flatMap((e) => e.in_decks.map(([d]) => d)))].sort());

  function passes(e: CollectionEntry): boolean {
    if (f.colors.length) {
      const cs = e.colors ? e.colors.split("") : ["C"];
      const want = f.colors;
      if (f.colorMode === "any" && !cs.some((c) => want.includes(c))) return false;
      if (f.colorMode === "all" && !want.every((c) => cs.includes(c))) return false;
      if (f.colorMode === "within" && !cs.every((c) => c === "C" || want.includes(c))) return false;
    }
    if (f.type && !new RegExp(`\\b${f.type}\\b`, "i").test(e.type_line)) return false;
    if (f.cmcMin != null && e.cmc < f.cmcMin) return false;
    if (f.cmcMax != null && e.cmc > f.cmcMax) return false;
    if (f.rarities.length && !f.rarities.includes(rarityGroup(e.rarity))) return false;
    if (f.set && !e.sets.some(([c]) => c === f.set)) return false;
    if (f.place.startsWith("box:") && !e.boxes.includes(f.place.slice(4))) return false;
    if (f.place.startsWith("deck:") && !e.in_decks.some(([d]) => d === f.place.slice(5))) return false;
    if (f.foil && !e.foil) return false;
    if (f.proxies && !e.proxies) return false;
    return true;
  }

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
      if (q && !fold(e.name).includes(q) && !(f.text && fold(e.oracle_text).includes(q))) continue;
      if (!passes(e)) continue;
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
  // The cards on screen, in order (folded groups left out): card details swipe through them.
  const shownOrder = $derived(
    tree.flatMap((g) =>
      collapsed[g.key]
        ? []
        : g.types.flatMap((t) =>
            collapsed[`${g.key}|${t.key}`]
              ? []
              : t.rarities.flatMap((r) => (collapsed[`${g.key}|${t.key}|${r.key}`] ? [] : r.cards.map((c) => c.oracle_id))),
          ),
    ),
  );
  const shown = $derived(tree.reduce((n, g) => n + g.count, 0));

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
  // Undo changed the data: show it again.
  onMount(() => onDataChanged(load));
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
  <button class="filters-btn" class:on={activeFilters > 0} onclick={() => (showFilters = !showFilters)}>
    Filters{activeFilters ? ` (${activeFilters})` : ""}
  </button>
  <button class="link" onclick={() => setAll(true)}>Collapse all</button>
  <button class="link" onclick={() => setAll(false)}>Expand all</button>
</div>

{#if showFilters}
  <div class="filters">
    <label><input type="checkbox" bind:checked={f.text} /> Search the rules text too</label>
    <div class="frow">
      <span>Colour</span>
      {#each ["W", "U", "B", "R", "G", "C"] as c}
        <button class="pip" class:on={f.colors.includes(c)} onclick={() => (f.colors = toggleIn(f.colors, c))} aria-label={c}>
          <i class="ms ms-{c.toLowerCase()} ms-cost"></i>
        </button>
      {/each}
      <select bind:value={f.colorMode}>
        <option value="any">any of these</option>
        <option value="all">all of these</option>
        <option value="within">only these (fits the deck)</option>
      </select>
    </div>
    <div class="frow">
      <label>
        Type
        <select bind:value={f.type}>
          <option value="">any</option>
          {#each [...TYPE_ORDER.filter((t) => t !== "Other"), "Land", "Legendary", "Tribal", "Kindred"] as t}
            <option value={t}>{t}</option>
          {/each}
        </select>
      </label>
      <label>
        Mana value
        <input type="number" min="0" max="20" class="num" bind:value={f.cmcMin} placeholder="min" />
        –
        <input type="number" min="0" max="20" class="num" bind:value={f.cmcMax} placeholder="max" />
      </label>
    </div>
    <div class="frow">
      <span>Rarity</span>
      {#each RARITY_ORDER as r}
        <button class="chip" class:on={f.rarities.includes(r)} onclick={() => (f.rarities = toggleIn(f.rarities, r))}>
          <span class="rarity {r}">●</span> {capitalise(r)}
        </button>
      {/each}
    </div>
    <div class="frow">
      <label>
        Set
        <select bind:value={f.set}>
          <option value="">any</option>
          {#each allSets as [code, name]}<option value={code}>{name} ({code.toUpperCase()})</option>{/each}
        </select>
      </label>
      <label>
        Where
        <select bind:value={f.place}>
          <option value="">anywhere</option>
          {#each allBoxes as b}<option value={`box:${b}`}>Box: {b}</option>{/each}
          {#each allDecks as d}<option value={`deck:${d}`}>Deck: {d}</option>{/each}
        </select>
      </label>
    </div>
    <div class="frow">
      <label><input type="checkbox" bind:checked={f.foil} /> Foil only</label>
      <label><input type="checkbox" bind:checked={f.proxies} /> With proxies</label>
      <button class="link" onclick={() => (f = { ...NO_FILTERS })}>Clear filters</button>
    </div>
    {#if !includeDecks && allDecks.length === 0}<p class="hint">Tick “Include cards in decks” to filter by deck.</p>{/if}
  </div>
{/if}

{#if loaded && entries.length === 0}
  <p class="hint">No cards yet: import a binder CSV from the Import tab.</p>
{:else if loaded}
  <p class="hint">
    {total} cards{search || activeFilters ? ` · ${shown} shown` : ""}{search ? ` · matching “${search}”` : ""}
  </p>
{/if}

<!-- Pinch the cards: 2, 3 or 4 across on the phone (remembered). -->
<div
  class="cards"
  style:--cols={cols}
  style:transform={zoom !== 1 ? `scale(${zoom})` : undefined}
  style:transform-origin="{origin[0]}px {origin[1]}px"
  class:settle={zoom === 1}
  use:pinch={{
    onmove: (k, x, y) => view === "grid" && ((zoom = Math.min(1.6, Math.max(0.6, k))), (origin = [x, y])),
    onend: (k) => {
      if (view === "grid") {
        if (k > 1.2) cols = Math.max(2, cols - 1);
        else if (k < 0.83) cols = Math.min(4, cols + 1);
      }
      zoom = 1;
    },
  }}
>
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
                    <button class="tile" use:press={() => ((peek = c), (peekMsg = ""))} onclick={() => (open = c.oracle_id)}>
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
                      <button use:press={() => ((peek = c), (peekMsg = ""))} onclick={() => (open = c.oracle_id)}>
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
</div>

{#if open}
  <CardDetailView oracleId={open} list={shownOrder} onclose={() => (open = null)} />
{/if}

{#if peek}
  {@const c = peek}
  <Sheet label={c.name} onclose={() => (peek = null)}>
    <img class="peek-card" src={cardImage(c.scryfall_id, "normal")} alt={c.name} />
    <p class="peek-where muted">
      {c.qty} owned{c.boxes.length ? ` · in ${c.boxes.join(", ")}` : ""}{c.in_decks.length ? ` · in ${c.in_decks.map(([d]) => d).join(", ")}` : ""}
    </p>
    <div class="peek-acts">
      <button onclick={() => ((open = c.oracle_id), (peek = null))}><Info size={18} /> Details</button>
      <button onclick={() => quick(() => addToWishlist(c.oracle_id), `${c.name} added to the wishlist.`)}><Heart size={18} /> Wishlist</button>
      <button onclick={() => quick(() => addToProxies("card", c.scryfall_id, 1, null, proxyLang()), `${c.name} added to the proxy list.`)}><Printer size={18} /> Proxy list</button>
    </div>
    {#if peekMsg}<p class="peek-msg" role="status">{peekMsg}</p>{/if}
  </Sheet>
{/if}

<style>
  .peek-card {
    display: block;
    width: min(300px, 78vw);
    aspect-ratio: 488 / 680;
    margin: 6px auto 0;
    border-radius: 4.75% / 3.5%;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
    animation: peek-in 220ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes peek-in {
    from {
      transform: scale(0.85);
      opacity: 0.4;
    }
  }
  .peek-where {
    text-align: center;
    margin: 10px 0;
    font-size: 13px;
  }
  .peek-acts {
    display: flex;
    gap: 8px;
    justify-content: center;
    flex-wrap: wrap;
  }
  .peek-acts button {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 9px 14px;
    border-radius: 999px;
  }
  .peek-msg {
    text-align: center;
    font-size: 14px;
  }
  .filters {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    padding: 0.6rem;
    margin-bottom: 0.5rem;
    border: 1px solid var(--line);
    border-radius: 0.4rem;
    background: var(--surface);
  }
  .frow {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem 0.8rem;
  }
  .filters select,
  .filters .num {
    background: var(--surface);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 0.3rem;
    padding: 0.2rem;
  }
  .filters .num {
    width: 3.5rem;
  }
  .pip,
  .chip,
  .filters-btn {
    background: none;
    border: 1px solid var(--line-strong);
    color: inherit;
    border-radius: 0.3rem;
    padding: 0.15rem 0.35rem;
    cursor: pointer;
    opacity: 0.55;
  }
  .filters-btn {
    opacity: 1;
  }
  .pip.on,
  .chip.on,
  .filters-btn.on {
    opacity: 1;
    border-color: var(--a1);
    background: var(--line);
  }
  .bar {
    position: sticky;
    top: 0;
    z-index: 5;
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: center;
    padding: 0.5rem 0;
    background: var(--bg);
  }
  .search {
    flex: 1 1 12rem;
    background: var(--surface);
    color: inherit;
    border: 1px solid var(--line-strong);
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
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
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
    background: var(--a1);
    color: var(--on-accent);
    border-color: var(--a1);
  }
  .link {
    background: none;
    border: none;
    color: var(--muted);
    text-decoration: underline;
    cursor: pointer;
    font: inherit;
    padding: 0;
  }
  .hint {
    color: var(--muted);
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
    border-bottom: 1px solid var(--line);
    margin-top: 0.6rem;
  }
  .h2 {
    font-weight: 600;
    padding-left: 0.8rem;
  }
  .h3 {
    font-size: 0.92rem;
    color: var(--text-soft);
    padding-left: 1.6rem;
  }
  .arrow {
    display: inline-block;
    transition: transform 0.15s;
    color: var(--muted);
  }
  .arrow.shut {
    transform: rotate(-90deg);
  }
  .count {
    color: var(--muted);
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
  }
  /* Phone: the number across chosen by pinching. */
  @media (max-width: 599px) {
    .grid {
      grid-template-columns: repeat(var(--cols, 3), minmax(0, 1fr));
    }
  }
  .cards.settle {
    transition: transform 220ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .grid {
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
    background: var(--surface);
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
    border-bottom: 1px solid var(--surface);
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
    background: var(--surface);
  }
  .list .name {
    flex: 1;
  }
  .list .qty {
    min-width: 2.2rem;
    text-align: right;
    color: var(--text-soft);
  }
  .decks {
    display: block;
    color: var(--win);
    padding: 0 0 0.3rem 2.7rem;
  }
</style>
