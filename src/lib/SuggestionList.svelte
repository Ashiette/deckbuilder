<script lang="ts">
  // EDHREC's suggestions, with what the collection holds of each card and its roles.
  // Used by a deck's Build sub-tab (add to the deck) and by the Build tab (pick for a new deck).
  import { euros } from "$lib/euros";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import SearchIcon from "@lucide/svelte/icons/search";
  import Sheet from "$lib/Sheet.svelte";
  import { addToWishlist, cardImage, keep, remember, ROLE_NAMES, type Suggestion } from "$lib/api";

  let {
    cards,
    actionLabel,
    doneText = "done",
    onaction,
    picked = (s: Suggestion) => s.in_deck,
    pickedLabel = "In the deck",
    onopen,
    unpick = false,
    sectionNames = $bindable([]),
  }: {
    cards: Suggestion[];
    actionLabel: string;
    doneText?: string;
    onaction: (s: Suggestion) => Promise<void> | void;
    picked?: (s: Suggestion) => boolean;
    pickedLabel?: string;
    /** `order`: the cards shown, in order (card details swipe through them). */
    onopen?: (s: Suggestion, order: string[]) => void;
    /** Picked cards keep a button that undoes the pick (calls onaction again). */
    unpick?: boolean;
    /** The card types shown, in order (for a bar that jumps to them). */
    sectionNames?: string[];
  } = $props();

  type Show = "all" | "owned" | "free" | "buy";
  type Sort = "owned" | "inclusion" | "synergy" | "cheap" | "mv";
  let show = $state<Show>(remember("sugShow2", "all"));
  let hidePicked = $state(remember("sugHidePicked2", false));
  let sort = $state<Sort>(remember("sugSort2", "owned"));
  // Filters (the Filters sheet): roles, mana values, card types, a price limit for cards to buy.
  let roles = $state<string[]>([]);
  let mvs = $state<number[]>([]); // 6 = 6 or more
  let types = $state<string[]>([]);
  let maxPrice = $state<number | null>(remember("sugMaxPrice", null));
  let filtersOpen = $state(false);
  // "Find in this list": words of the card's name (or type), only among the cards listed here.
  let find = $state("");
  const findWords = $derived(find.toLowerCase().split(/\s+/).filter(Boolean));
  $effect(() => keep("sugMaxPrice", maxPrice));
  const MVS = [0, 1, 2, 3, 4, 5, 6];
  const TYPES = ["Creature", "Instant", "Sorcery", "Artifact", "Enchantment", "Planeswalker", "Land", "Battle"];
  const active = $derived(roles.length + mvs.length + types.length + (maxPrice != null ? 1 : 0) + (hidePicked ? 1 : 0));
  const toggle = <T,>(list: T[], v: T) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);
  function reset() {
    roles = [];
    mvs = [];
    types = [];
    maxPrice = null;
    hidePicked = false;
  }
  const frontType = (t: string) => t.split(" // ")[0];
  const SORTS: Record<Sort, (a: Suggestion, b: Suggestion) => number> = {
    owned: (a, b) => Number(b.owned > 0) - Number(a.owned > 0) || b.inclusion - a.inclusion,
    inclusion: (a, b) => b.inclusion - a.inclusion,
    synergy: (a, b) => b.synergy - a.synergy,
    cheap: (a, b) => (a.owned > 0 ? 0 : (a.price_eur ?? 1e9)) - (b.owned > 0 ? 0 : (b.price_eur ?? 1e9)) || b.inclusion - a.inclusion,
    mv: (a, b) => a.cmc - b.cmc || b.inclusion - a.inclusion,
  };
  let message = $state("");
  let busy = $state(false);
  $effect(() => keep("sugShow2", show));
  $effect(() => keep("sugHidePicked2", hidePicked));
  $effect(() => keep("sugSort2", sort));

  const shown = $derived(
    cards
      .filter((s) => s.oracle_id)
      .filter((s) => !(hidePicked && picked(s)))
      .filter((s) => findWords.every((w) => s.name.toLowerCase().includes(w) || s.type_line.toLowerCase().includes(w)))
      .filter((s) => show === "all" || (show === "owned" ? s.owned > 0 : show === "free" ? s.in_boxes > 0 : s.owned === 0))
      .filter((s) => !roles.length || roles.some((r) => s.roles.includes(r)))
      .filter((s) => !mvs.length || mvs.includes(Math.min(6, Math.floor(s.cmc))))
      .filter((s) => !types.length || types.some((t) => frontType(s.type_line).includes(t)))
      // The price limit is for cards to buy: those owned cost nothing.
      .filter((s) => maxPrice == null || s.owned > 0 || (s.price_eur != null && s.price_eur <= maxPrice))
      .sort(SORTS[sort]),
  );
  const sections = $derived.by(() => {
    const m = new Map<string, Suggestion[]>();
    for (const s of shown) m.set(s.section, [...(m.get(s.section) ?? []), s]);
    return [...m.entries()];
  });

  $effect(() => {
    sectionNames = sections.map(([name]) => name);
  });
  const order = $derived(sections.flatMap(([, l]) => l.map((s) => s.oracle_id).filter((o): o is string => !!o)));

  const where = (s: Suggestion) =>
    s.owned === 0
      ? "not owned"
      : [s.in_boxes ? `${s.in_boxes} in boxes` : "", s.in_decks.length ? `in ${s.in_decks.join(", ")}` : ""].filter(Boolean).join(" · ");

  // The confirmation is a toast at the bottom: a line appearing above the list would push it down.
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  async function run(f: () => Promise<unknown> | unknown, done: string) {
    busy = true;
    try {
      await f();
      message = done;
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
      clearTimeout(toastTimer);
      toastTimer = setTimeout(() => (message = ""), 2500);
    }
  }
</script>

<label class="find">
  <SearchIcon size={16} />
  <input type="search" bind:value={find} placeholder="Find in this list" aria-label="Find in this list" />
</label>
<div class="filters">
  <select bind:value={show} aria-label="Which cards">
    <option value="all">All cards</option>
    <option value="owned">Cards I own</option>
    <option value="free">In my boxes</option>
    <option value="buy">Cards to buy</option>
  </select>
  <select bind:value={sort} aria-label="Order">
    <option value="owned">Owned first</option>
    <option value="inclusion">Most played</option>
    <option value="synergy">Most synergy</option>
    <option value="cheap">Cheapest</option>
    <option value="mv">Mana value</option>
  </select>
  <button class="filter-btn" class:on={active > 0} onclick={() => (filtersOpen = true)}>
    <SlidersHorizontal size={16} /> Filters{active ? ` · ${active}` : ""}
  </button>
</div>
{#if message}<button class="toast glass" onclick={() => (message = "")}>{message}</button>{/if}
<p class="hint">
  {shown.length} card{shown.length === 1 ? "" : "s"} shown.
  {#if active}<button class="link" onclick={reset}>Clear the filters</button>{/if}
</p>

{#if filtersOpen}
  <Sheet label="Filters" onclose={() => (filtersOpen = false)}>
    <h3 class="f-title">Filters</h3>
    <h4 class="f-h">Role</h4>
    <div class="chips">
      {#each Object.entries(ROLE_NAMES) as [k, v] (k)}
        <button class="pill" class:sel={roles.includes(k)} onclick={() => (roles = toggle(roles, k))}>{v}</button>
      {/each}
    </div>
    <h4 class="f-h">Mana value</h4>
    <div class="chips">
      {#each MVS as m (m)}
        <button class="pill mv" class:sel={mvs.includes(m)} onclick={() => (mvs = toggle(mvs, m))}>{m === 6 ? "6+" : m}</button>
      {/each}
    </div>
    <h4 class="f-h">Card type</h4>
    <div class="chips">
      {#each TYPES as t (t)}
        <button class="pill" class:sel={types.includes(t)} onclick={() => (types = toggle(types, t))}>{t}</button>
      {/each}
    </div>
    <h4 class="f-h">Price limit for cards to buy</h4>
    <div class="chips">
      {#each [null, 1, 2, 5, 10, 20] as p (p)}
        <button class="pill" class:sel={maxPrice === p} onclick={() => (maxPrice = p)}>{p == null ? "No limit" : `≤ ${p} €`}</button>
      {/each}
    </div>
    <p class="f-note">Cards you own always show; cards without a price are hidden by a limit.</p>
    <label class="f-check"><input type="checkbox" bind:checked={hidePicked} /> Hide “{pickedLabel}”</label>
    <div class="f-acts">
      <button class="pill" onclick={reset}>Clear</button>
      <button class="primary" onclick={() => (filtersOpen = false)}>Show {shown.length} card{shown.length === 1 ? "" : "s"}</button>
    </div>
  </Sheet>
{/if}

{#each sections as [section, list] (section)}
  <h4 data-section={section}>{section} <span class="count">{list.length}</span></h4>
  <ul>
    {#each list as s (s.name)}
      <li class:owned={s.owned > 0}>
        <button class="thumb" onclick={() => onopen?.(s, order)}>
          {#if s.scryfall_id}<img src={cardImage(s.scryfall_id)} alt="" loading="lazy" />{/if}
        </button>
        <button class="info" onclick={() => onopen?.(s, order)}>
          <strong>{s.name}</strong>
          <small>
            {#if s.inclusion || s.synergy}{Math.round(s.inclusion)} % of decks · synergy {s.synergy >= 0 ? "+" : ""}{Math.round(s.synergy * 100)} %{:else}{s.type_line}{/if}{#if s.price_eur != null}<span class="price">&nbsp;· {euros(s.price_eur)}</span>{/if}
          </small>
          <small class="where">{where(s)}</small>
          {#if s.roles.length}
            <span class="roles">{#each s.roles as r}<span class="role">{ROLE_NAMES[r] ?? r}</span>{/each}</span>
          {/if}
        </button>
        <div class="acts">
          {#if picked(s) && unpick}
            <button class="on" disabled={busy} onclick={() => run(() => onaction(s), `${s.name}: removed from the picks.`)}>{pickedLabel} ✓</button>
          {:else if picked(s)}
            <span class="done">{pickedLabel}</span>
          {:else}
            <button disabled={busy} onclick={() => run(() => onaction(s), `${s.name}: ${doneText}.`)}>{actionLabel}</button>
          {/if}
          {#if s.owned === 0}
            <button class="link" disabled={busy} onclick={() => run(() => addToWishlist(s.oracle_id!), `${s.name} added to the wishlist.`)}
              >Wishlist</button
            >
          {/if}
        </div>
      </li>
    {/each}
  </ul>
{:else}
  <p class="hint">Nothing matches these filters.</p>
{/each}

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 0.6rem;
    align-items: center;
  }
  .find {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    margin: 0 0 8px;
    border: 1px solid var(--edge);
    border-radius: 12px;
    color: var(--muted);
  }
  .find input,
  .find input:focus {
    flex: 1;
    min-width: 0;
    border: none;
    outline: none;
    box-shadow: none;
    background: none;
    color: var(--text);
    font: inherit;
    padding: 8px 0;
  }
  .filter-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border-radius: 999px;
    padding: 0.3rem 0.8rem;
    cursor: pointer;
  }
  .filter-btn.on {
    border-color: var(--a1);
    color: var(--a1);
  }
  .hint .link {
    background: none;
    border: none;
    color: var(--a1);
    padding: 0 0 0 6px;
    cursor: pointer;
  }
  .f-title {
    margin: 4px 0 6px;
    font-size: 20px;
  }
  .f-h {
    margin: 14px 0 6px;
    font-size: 14px;
    color: var(--muted);
    font-weight: 600;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chips .pill {
    cursor: pointer;
  }
  .chips .pill.mv {
    min-width: 42px;
  }
  .chips .pill.sel {
    background: color-mix(in srgb, var(--a1) 22%, transparent);
    border-color: color-mix(in srgb, var(--a1) 70%, transparent);
    color: var(--text);
  }
  .f-note {
    font-size: 12px;
    color: var(--muted);
    margin: 6px 0 0;
  }
  .f-check {
    display: flex;
    gap: 8px;
    align-items: center;
    margin: 14px 0 0;
  }
  .f-acts {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    margin-top: 18px;
  }
  select {
    background: var(--surface);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 0.3rem;
    padding: 0.25rem;
  }
  h4 {
    margin: 0.8rem 0 0.3rem;
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  li {
    display: flex;
    gap: 0.6rem;
    align-items: center;
    padding: 0.35rem 0;
    border-bottom: 1px solid var(--line);
  }
  li:not(.owned) {
    opacity: 0.8;
  }
  .thumb {
    padding: 0;
    border: none;
    background: none;
    width: 3.6rem;
    flex: none;
    cursor: pointer;
  }
  .thumb img {
    width: 100%;
    border-radius: 3px;
  }
  .price {
    color: var(--text);
    white-space: nowrap;
  }
  .info {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    border-radius: 0;
    padding: 0;
    text-align: left;
    cursor: pointer;
  }
  small {
    opacity: 0.75;
  }
  .where {
    color: var(--win);
    opacity: 1;
  }
  li:not(.owned) .where {
    color: var(--a1);
  }
  .roles {
    display: flex;
    gap: 0.25rem;
    margin-top: 0.15rem;
  }
  .role {
    font-size: 0.7rem;
    border: 1px solid var(--line-strong);
    border-radius: 0.6rem;
    padding: 0 0.35rem;
  }
  .acts {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    align-items: flex-end;
  }
  .acts button {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 0.3rem;
    padding: 0.25rem 0.45rem;
    cursor: pointer;
  }
  .acts .link {
    background: none;
    border: none;
    color: var(--info);
    padding: 0;
  }
  .done {
    font-size: 0.8rem;
    opacity: 0.6;
  }
  .count {
    opacity: 0.6;
    font-weight: normal;
  }
  .hint {
    opacity: 0.7;
    font-size: 0.85rem;
  }
  .toast {
    position: fixed;
    z-index: 30;
    left: 50%;
    transform: translateX(-50%);
    bottom: calc(160px + env(safe-area-inset-bottom));
    max-width: min(92vw, 520px);
    border-radius: 999px;
    padding: 10px 18px;
    background: var(--bg2);
  }
  .acts button.on {
    border-color: var(--a1);
    color: var(--a1);
    background: color-mix(in srgb, var(--a1) 15%, transparent);
  }
</style>
