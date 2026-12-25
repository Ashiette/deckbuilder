<script lang="ts">
  // EDHREC's suggestions, with what the collection holds of each card and its roles.
  // Used by a deck's Build sub-tab (add to the deck) and by the Build tab (pick for a new deck).
  import { cn, nameHas } from "$lib/cardnames.svelte";
  import { euros } from "$lib/euros";
  import { t } from "$lib/i18n";
  const tsg = t.sugList;
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import SearchIcon from "@lucide/svelte/icons/search";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import Check from "@lucide/svelte/icons/check";
  import Plus from "@lucide/svelte/icons/plus";
  import Sheet from "$lib/Sheet.svelte";
  import { portal } from "$lib/portal";
  import { addToWishlist, cardImage, keep, remember, ROLE_NAMES, type Suggestion } from "$lib/api";

  let {
    cards,
    actionLabel,
    doneText = tsg.done,
    onaction,
    picked = (s: Suggestion) => s.in_deck,
    pickedLabel = tsg.inTheDeck,
    onopen,
    unpick = false,
    undoneText = null,
    sectionNames = $bindable([]),
    panels = false,
    sel = null,
    visible = $bindable([]),
  }: {
    /** Round 40's look (Build tab): each type a glass panel, rows with where the card is and a pick
     *  button; "which cards" and the order move into the Filters sheet. */
    panels?: boolean;
    /** The row chosen with the keys (an oracle ID). */
    sel?: string | null;
    /** The cards shown, in order (for the keys). */
    visible?: string[];
    cards: Suggestion[];
    actionLabel: string;
    doneText?: string;
    onaction: (s: Suggestion) => Promise<void> | void;
    picked?: (s: Suggestion) => boolean;
    pickedLabel?: string;
    /** `order`: the cards shown, in order (card details swipe through them). */
    onopen?: (s: Suggestion, order: string[]) => void;
    /** Picked cards keep a button that undoes the pick (calls onaction again): all, or those it says. */
    unpick?: boolean | ((s: Suggestion) => boolean);
    /** Said when a pick is undone ("" = nothing: the screen says it another way). */
    undoneText?: string | null;
    /** The card types shown, in order (for a bar that jumps to them). */
    sectionNames?: string[];
  } = $props();

  type Show = "all" | "owned" | "free" | "buy";
  type Sort = "edhrec" | "owned" | "inclusion" | "synergy" | "cheap" | "mv";
  let show = $state<Show>(remember("sugShow2", "all"));
  let hidePicked = $state(remember("sugHidePicked2", false));
  // EDHREC's own order by default (sugSort3: the earlier default was "owned").
  let sort = $state<Sort>(remember("sugSort3", "edhrec"));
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
  // Where each card came in the list given (EDHREC's order for its suggestions).
  const rank = $derived(new Map(cards.map((c, i) => [c.name, i])));
  const SORTS: Record<Sort, (a: Suggestion, b: Suggestion) => number> = {
    edhrec: (a, b) => (rank.get(a.name) ?? 0) - (rank.get(b.name) ?? 0),
    owned: (a, b) => Number(b.owned > 0) - Number(a.owned > 0) || b.inclusion - a.inclusion,
    inclusion: (a, b) => b.inclusion - a.inclusion,
    synergy: (a, b) => b.synergy - a.synergy,
    cheap: (a, b) => (a.owned > 0 ? 0 : (a.price_eur ?? 1e9)) - (b.owned > 0 ? 0 : (b.price_eur ?? 1e9)) || b.inclusion - a.inclusion,
    mv: (a, b) => a.cmc - b.cmc || b.inclusion - a.inclusion,
  };
  let message = $state("");
  let busy = $state(false);
  const canUnpick = (s: Suggestion) => (typeof unpick === "function" ? unpick(s) : unpick);
  const undone = (s: Suggestion) => undoneText ?? tsg.removedPicks(cn(s.name, s.oracle_id));
  $effect(() => keep("sugShow2", show));
  $effect(() => keep("sugHidePicked2", hidePicked));
  $effect(() => keep("sugSort3", sort));

  const shown = $derived(
    cards
      .filter((s) => s.oracle_id)
      .filter((s) => !(hidePicked && picked(s)))
      .filter((s) => findWords.every((w) => nameHas(s.name, s.oracle_id, w) || s.type_line.toLowerCase().includes(w)))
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
    // Sections keep the order of the list given (EDHREC's), whatever the order of the cards inside.
    const first = new Map<string, number>();
    cards.forEach((c, i) => first.has(c.section) || first.set(c.section, i));
    return [...m.entries()].sort(([a], [b]) => (first.get(a) ?? 0) - (first.get(b) ?? 0));
  });

  $effect(() => {
    sectionNames = sections.map(([name]) => name);
  });
  const order = $derived(sections.flatMap(([, l]) => l.map((s) => s.oracle_id).filter((o): o is string => !!o)));
  $effect(() => {
    visible = order;
  });
  let folded = $state<Record<string, boolean>>({});
  const kind = (t: string) => frontType(t).split(" — ")[0].replace(/^(Legendary|Basic|Snow) /g, "");
  const status = (s: Suggestion): [string, string] =>
    s.owned === 0
      ? ["buy", `${tsg.notOwned}${s.price_eur != null ? ` · ${euros(s.price_eur)}` : ""}`]
      : s.in_boxes > 0
        ? ["box", s.in_boxes > 1 ? tsg.inBoxesN(s.in_boxes) : tsg.inABox]
        : ["deck", tsg.inDecks(s.in_decks.join(", "))];

  const where = (s: Suggestion) =>
    s.owned === 0
      ? tsg.notOwnedLower
      : [s.in_boxes ? tsg.inBoxesN(s.in_boxes) : "", s.in_decks.length ? tsg.inDecksLower(s.in_decks.join(", ")) : ""].filter(Boolean).join(" · ");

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

{#if panels}
  <div class="ptools">
    <label class="find pfind">
      <SearchIcon size={16} />
      <input type="search" bind:value={find} placeholder={tsg.find} aria-label={tsg.find} data-find />
    </label>
    <button class="pill" class:soft={active > 0 || show !== "all" || sort !== "edhrec"} onclick={() => (filtersOpen = true)}>
      <SlidersHorizontal size={15} /> {tsg.filters}{active ? ` · ${active}` : ""}
    </button>
  </div>
{:else}
<label class="find">
  <SearchIcon size={16} />
  <input type="search" bind:value={find} placeholder={tsg.find} aria-label={tsg.find} />
</label>
{/if}
{#if !panels}
<div class="filters">
  <select bind:value={show} aria-label={tsg.whichCards}>
            {#each Object.entries(tsg.shows) as [k, v] (k)}<option value={k}>{v}</option>{/each}
  </select>
  <select bind:value={sort} aria-label={tsg.order}>
            {#each Object.entries(tsg.orders) as [k, v] (k)}<option value={k}>{v}</option>{/each}
  </select>
  <button class="filter-btn" class:on={active > 0} onclick={() => (filtersOpen = true)}>
    <SlidersHorizontal size={16} /> {tsg.filters}{active ? ` · ${active}` : ""}
  </button>
</div>
{/if}
{#if message}<div use:portal><button class="toast glass" onclick={() => (message = "")}>{message}</button></div>{/if}
{#if !panels || active || findWords.length}
<p class="hint">
  {tsg.shown(shown.length)}
  {#if active}<button class="link" onclick={reset}>{tsg.clearFilters}</button>{/if}
</p>
{/if}

{#if filtersOpen}
  <Sheet label={tsg.filters} onclose={() => (filtersOpen = false)}>
    <h3 class="f-title">{tsg.filters}</h3>
    {#if panels}
      <h4 class="f-h">{tsg.whichCards}</h4>
      <div class="chips">
        {#each Object.entries(tsg.showsShort) as [k, v] (k)}
          <button class="pill" class:sel={show === k} onclick={() => (show = k as Show)}>{v}</button>
        {/each}
      </div>
      <h4 class="f-h">{tsg.order}</h4>
      <div class="chips">
        {#each Object.entries(tsg.orders) as [k, v] (k)}
          <button class="pill" class:sel={sort === k} onclick={() => (sort = k as Sort)}>{v}</button>
        {/each}
      </div>
    {/if}
    <h4 class="f-h">{tsg.role}</h4>
    <div class="chips">
      {#each Object.entries(ROLE_NAMES) as [k, v] (k)}
        <button class="pill" class:sel={roles.includes(k)} onclick={() => (roles = toggle(roles, k))}>{v}</button>
      {/each}
    </div>
    <h4 class="f-h">{tsg.manaValue}</h4>
    <div class="chips">
      {#each MVS as m (m)}
        <button class="pill mv" class:sel={mvs.includes(m)} onclick={() => (mvs = toggle(mvs, m))}>{m === 6 ? "6+" : m}</button>
      {/each}
    </div>
    <h4 class="f-h">{tsg.cardType}</h4>
    <div class="chips">
      {#each TYPES as ty (ty)}
        <button class="pill" class:sel={types.includes(ty)} onclick={() => (types = toggle(types, ty))}>{t.collection.typeNames[ty] ?? ty}</button>
      {/each}
    </div>
    <h4 class="f-h">{tsg.priceLimit}</h4>
    <div class="chips">
      {#each [null, 1, 2, 5, 10, 20] as p (p)}
        <button class="pill" class:sel={maxPrice === p} onclick={() => (maxPrice = p)}>{p == null ? tsg.noLimit : `≤ ${p} €`}</button>
      {/each}
    </div>
    <p class="f-note">{tsg.priceNote}</p>
    <label class="f-check"><input type="checkbox" bind:checked={hidePicked} /> {tsg.hide(pickedLabel)}</label>
    <div class="f-acts">
      <button class="pill" onclick={reset}>{tsg.clear}</button>
      <button class="primary" onclick={() => (filtersOpen = false)}>{t.common.show(t.common.cards(shown.length))}</button>
    </div>
  </Sheet>
{/if}

{#if panels}
  {#each sections as [section, list] (section)}
    <section class="lpanel bpanel" data-section={section}>
      <button class="lhead" onclick={() => (folded[section] = !folded[section])} aria-expanded={!folded[section]}>
        <span class="ltt"><b>{t.build.sections[section] ?? section} <small>{list.length}</small></b></span>
        <span class="chev" class:shut={folded[section]}><ChevronDown size={18} /></span>
      </button>
      {#if !folded[section]}
        {#each list as s (s.name)}
          {@const [st, where_] = status(s)}
          <div class="lrow brow" class:sel={sel === s.oracle_id} data-oracle={s.oracle_id}>
            <button class="bopen" onclick={() => onopen?.(s, order)}>
              {#if s.scryfall_id}<img class="lth" src={cardImage(s.scryfall_id, "art_crop")} alt="" loading="lazy" />{:else}<span class="lth"></span>{/if}
              <span class="lt">
                <span>{cn(s.name, s.oracle_id)}</span>
                <small>
                  {s.cmc} · {kind(s.type_line)}{#if s.inclusion}{" · "}{tsg.pctDecks(Math.round(s.inclusion))} · <span class="syn" class:low={s.synergy < 0.03}>{s.synergy >= 0 ? "+" : ""}{Math.round(s.synergy * 100)}%</span>{/if}
                </small>
                <span class="btags"><span class="btag {st}">{where_}</span>{#each s.roles as r (r)}<span class="btag role">{ROLE_NAMES[r] ?? r}</span>{/each}</span>
              </span>
            </button>
            <button
              class="bpick"
              class:on={picked(s)}
              disabled={busy || (picked(s) && !canUnpick(s))}
              onclick={() => run(() => onaction(s), picked(s) ? undone(s) : tsg.did(cn(s.name, s.oracle_id), doneText))}
              aria-label={picked(s) ? (canUnpick(s) ? tsg.tapUndo(pickedLabel) : pickedLabel) : actionLabel}
              title={picked(s) ? pickedLabel : actionLabel}
            >
              {#if picked(s)}<Check size={19} />{:else}<Plus size={19} />{/if}
            </button>
          </div>
        {/each}
      {/if}
    </section>
  {:else}
    <p class="hint">{tsg.nothing}</p>
  {/each}
{:else}
{#each sections as [section, list] (section)}
  <h4 data-section={section}>{t.build.sections[section] ?? section} <span class="count">{list.length}</span></h4>
  <ul>
    {#each list as s (s.name)}
      <li class:owned={s.owned > 0}>
        <button class="thumb" onclick={() => onopen?.(s, order)}>
          {#if s.scryfall_id}<img src={cardImage(s.scryfall_id)} alt="" loading="lazy" />{/if}
        </button>
        <button class="info" onclick={() => onopen?.(s, order)}>
          <strong>{cn(s.name, s.oracle_id)}</strong>
          <small>
            {#if s.inclusion || s.synergy}{tsg.pctSynergy(Math.round(s.inclusion), `${s.synergy >= 0 ? "+" : ""}${Math.round(s.synergy * 100)}`)}{:else}{s.type_line}{/if}{#if s.price_eur != null}<span class="price">&nbsp;· {euros(s.price_eur)}</span>{/if}
          </small>
          <small class="where">{where(s)}</small>
          {#if s.roles.length}
            <span class="roles">{#each s.roles as r}<span class="role">{ROLE_NAMES[r] ?? r}</span>{/each}</span>
          {/if}
        </button>
        <div class="acts">
          {#if picked(s) && canUnpick(s)}
            <button class="on" disabled={busy} onclick={() => run(() => onaction(s), undone(s))}>{pickedLabel} ✓</button>
          {:else if picked(s)}
            <span class="done">{pickedLabel}</span>
          {:else}
            <button disabled={busy} onclick={() => run(() => onaction(s), tsg.did(cn(s.name, s.oracle_id), doneText))}>{actionLabel}</button>
          {/if}
          {#if s.owned === 0}
            <button class="link" disabled={busy} onclick={() => run(() => addToWishlist(s.oracle_id!), tsg.addedWishlist(cn(s.name, s.oracle_id)))}
              >{tsg.wishlist}</button
            >
          {/if}
        </div>
      </li>
    {/each}
  </ul>
{:else}
  <p class="hint">{tsg.nothing}</p>
{/each}
{/if}

<style>
  .ptools {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-top: 10px;
  }
  .ptools .pfind {
    flex: 1;
    margin: 0;
    border-radius: var(--r-pill);
    background: var(--glass-strong);
  }
  .ptools .pill {
    cursor: pointer;
    height: 38px;
  }
  .bpanel .lhead {
    width: 100%;
    background: none;
    border: none;
    padding: 0;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .bpanel .ltt small {
    display: inline;
    font-size: 13px;
    margin-left: 4px;
  }
  .chev {
    display: flex;
    color: var(--muted);
    transition: transform 0.2s;
  }
  .chev.shut {
    transform: rotate(-90deg);
  }
  .brow {
    gap: 8px;
  }
  .bopen {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    background: none;
    border: none;
    padding: 0;
    color: inherit;
    font: inherit;
    cursor: pointer;
    text-align: left;
  }
  .bopen span.lth {
    background: var(--glass);
  }
  .syn {
    color: var(--win);
  }
  .syn.low {
    color: var(--muted);
  }
  .btags {
    display: flex !important;
    gap: 4px;
    margin-top: 4px;
    overflow: hidden;
  }
  .btag {
    font-size: 11px;
    padding: 0 7px;
    border-radius: var(--r-pill);
    border: 1px solid var(--edge);
    color: var(--muted);
    white-space: nowrap;
    flex: none;
  }
  .btag.box {
    color: var(--win);
    border-color: color-mix(in srgb, var(--win) 50%, transparent);
  }
  .btag.deck {
    color: var(--info);
    border-color: color-mix(in srgb, var(--info) 50%, transparent);
  }
  .btag.buy {
    color: var(--danger);
    border-color: color-mix(in srgb, var(--danger) 50%, transparent);
  }
  .bpick {
    width: 40px;
    height: 40px;
    border-radius: calc(12px * var(--rs));
    flex: none;
    display: grid;
    place-items: center;
    padding: 0;
    border: 1px solid var(--edge);
    background: var(--glass);
    color: var(--text);
    cursor: pointer;
  }
  .bpick.on {
    background: color-mix(in srgb, var(--a1) 24%, transparent);
    border-color: color-mix(in srgb, var(--a1) 60%, transparent);
    color: var(--soft-text);
  }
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
    border-radius: calc(12px * var(--rs));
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
    border-radius: var(--r-pill);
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
    z-index: 45; /* above a full-screen layer (38) */
    left: 50%;
    transform: translateX(-50%);
    bottom: calc(160px + env(safe-area-inset-bottom));
    max-width: min(92vw, 520px);
    border-radius: var(--r-pill);
    padding: 10px 18px;
    background: var(--bg2);
  }
  .acts button.on {
    border-color: var(--a1);
    color: var(--soft-text);
    background: color-mix(in srgb, var(--a1) 15%, transparent);
  }
</style>
