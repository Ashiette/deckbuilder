<script lang="ts">
  // A deck's build screen ("Show all" in its Build sub-tab): the Build tab's second step for a deck that
  // exists. EDHREC's picks (theme, bracket, budget), everything owned in its colours, a Scryfall search,
  // and what was added since the screen opened. + adds a card to the deck's list at once (nothing moves);
  // ✓ takes back a card added here, never one the deck had before.
  import { onMount, untrack } from "svelte";
  import { cn } from "$lib/cardnames.svelte";
  import { t } from "$lib/i18n";
  const tb = t.build;
  const td = t.deckBuild;
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import Check from "@lucide/svelte/icons/check";
  import SearchIcon from "@lucide/svelte/icons/search";
  import X from "@lucide/svelte/icons/x";
  import {
    addToDeckList,
    buildSuggestions,
    cardImage,
    keep,
    ownedInIdentity,
    remember,
    removeFromDeck,
    searchCards,
    type EdhrecFilter,
    type SlotView,
    type Suggestion,
    type Suggestions,
    type Tally,
  } from "$lib/api";
  import { backable } from "$lib/back";
  import { forList, reveal, stepIn } from "$lib/listkeys";
  import { pager, swipeBack } from "$lib/pager";
  import { portal } from "$lib/portal";
  import { screen } from "$lib/size.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import DeckPickBar from "$lib/DeckPickBar.svelte";
  import RemoveCards from "$lib/RemoveCards.svelte";
  import Hex from "$lib/Hex.svelte";
  import { Picker } from "$lib/picker.svelte";
  import { press } from "$lib/press";
  import EdhrecFilters from "$lib/EdhrecFilters.svelte";
  import SuggestionList from "$lib/SuggestionList.svelte";
  import TallyPanel from "$lib/TallyPanel.svelte";
  import TypesBar from "$lib/TypesBar.svelte";

  let {
    deckId,
    name,
    identity,
    slots,
    bracket,
    first,
    onchange,
    onclose,
  }: {
    deckId: number;
    name: string;
    identity: string;
    /** The deck's cards, reloaded by `onchange`: what is in the deck is always read from here. */
    slots: SlotView[];
    /** The deck's bracket: only the cards added can raise it, never the choices made here. */
    bracket: number;
    /** The suggestions already loaded for the deck (its bracket and theme), with its tally. */
    first: Suggestions;
    onchange: () => unknown;
    onclose: () => void;
  } = $props();

  // As it was when the screen opened.
  // svelte-ignore state_referenced_locally
  const start = { bracket, ids: new Set(slots.map((s) => s.oracle_id)), tally: { ...first.tally! } as Tally };
  const phone = $derived(screen.size === "phone" || screen.size === "short");
  const commanders = $derived(slots.filter((s) => s.board === "commander"));
  const inDeck = $derived(new Set(slots.filter((s) => s.board !== "maybe").map((s) => s.oracle_id)));
  // Newest first.
  const added = $derived(slots.filter((s) => s.board === "main" && !start.ids.has(s.oracle_id)).sort((a, b) => b.slot_id - a.slot_id));

  // ---------- The lists ----------
  type List = "edhrec" | "owned" | "added" | "search";
  let list = $state<List>("edhrec");
  // svelte-ignore state_referenced_locally
  let sug = $state<Suggestions>(first);
  // svelte-ignore state_referenced_locally
  let filter = $state<EdhrecFilter>({ ...first.filter });
  let owned = $state<Suggestion[] | null>(null);
  let found = $state<Suggestion[] | null>(null);
  let boxesOnly = $state<boolean>(remember("buildBoxesOnly", true));
  $effect(() => keep("buildBoxesOnly", boxesOnly));
  let edhrecBusy = $state(false);
  let error = $state("");
  const lists = $derived<List[]>(["edhrec", "owned", ...(phone ? (["added"] as List[]) : []), ...(found ? (["search"] as List[]) : [])]);
  $effect(() => {
    if (!lists.includes(list)) list = "edhrec";
  });
  const ownedShown = $derived(boxesOnly ? (owned ?? []).filter((c) => c.in_boxes > 0) : (owned ?? []));
  const nameOf = (l: List) => (l === "edhrec" ? "EDHREC" : l === "added" ? td.added : tb.listNames[l]);
  const countOf = (l: List) => (l === "owned" && owned ? ownedShown.length : l === "added" ? added.length : null);

  onMount(() => {
    ownedInIdentity(identity)
      .then((o) => (owned = o))
      .catch((e) => (error = String(e)));
    return backable(() => onclose());
  });

  // The latest choice wins; one EDHREC has no page for goes back to the one shown.
  let asked = 0;
  async function setFilter(f: Partial<EdhrecFilter>) {
    const mine = ++asked;
    filter = { ...filter, ...f };
    edhrecBusy = true;
    error = "";
    try {
      const got = await buildSuggestions(commanders.map((c) => c.oracle_id), $state.snapshot(filter));
      if (mine === asked) sug = got;
    } catch (e) {
      if (mine !== asked) return;
      error = `EDHREC: ${e}`;
      filter = { ...sug.filter };
    } finally {
      if (mine === asked) edhrecBusy = false;
    }
  }

  let query = $state("");
  let searched = $state("");
  let searching = $state(false);
  async function runSearch() {
    const q = query.trim();
    if (!q || searching) return;
    searching = true;
    error = "";
    try {
      found = await searchCards(q, identity);
      searched = q;
      list = "search";
    } catch (e) {
      error = String(e);
    } finally {
      searching = false;
    }
  }

  // ---------- Adding and taking back ----------
  const pool = $derived([...sug.cards, ...(owned ?? []), ...(found ?? [])]);
  const isIn = (s: Suggestion) => !!s.oracle_id && inDeck.has(s.oracle_id);
  const addedHere = (s: Suggestion) => !!s.oracle_id && added.some((a) => a.oracle_id === s.oracle_id);
  // The roles of the cards added, kept when the list they came from changes.
  const roles = new Map<string, string[]>();
  async function toggle(s: Suggestion) {
    if (!s.oracle_id) return;
    if (addedHere(s)) return takeOut(s.oracle_id);
    if (isIn(s)) return;
    roles.set(s.oracle_id, [...s.roles]);
    await addToDeckList(deckId, s.oracle_id);
    await onchange();
  }
  async function takeOut(oracle: string) {
    // Moved into the deck since: its real copy needs a box.
    const slot = added.find((a) => a.oracle_id === oracle);
    if (slot && slot.here > 0 && !/^Basic /.test(slot.type_line)) return void (removing = slot);
    // Undoable: the app offers Undo by itself.
    await removeFromDeck(deckId, oracle, null);
    await onchange();
  }
  const drop = (oracle: string) => takeOut(oracle).catch((e) => (error = String(e)));

  // Choosing several of the cards added: where they are, wishlist, proxies, remove.
  const picker = new Picker<number>();
  const addedIds = $derived(added.map((a) => a.slot_id));
  let removing = $state<SlotView | null>(null);
  let message = $state("");
  $effect(() => {
    const ids = addedIds;
    if (phone && list !== "added") untrack(() => picker.stop());
    else untrack(() => picker.on && (ids.length ? picker.keepOnly(ids) : picker.stop()));
  });
  const leave = () => (picker.on ? picker.stop() : onclose());

  // The deck's tally when the screen opened, plus the cards added (counted as the Rust side does).
  const tally = $derived.by<Tally>(() => {
    const n = { ...start.tally };
    for (const a of added) {
      n.cards += a.qty;
      if (/\bLand\b/.test(a.type_line.split(" // ")[0])) {
        n.lands += a.qty;
        continue;
      }
      const r = roles.get(a.oracle_id) ?? pool.find((c) => c.oracle_id === a.oracle_id)?.roles ?? [];
      if (r.includes("ramp")) n.ramp += a.qty;
      if (r.includes("draw")) n.draw += a.qty;
      if (r.includes("board-wipe")) n.board_wipe += a.qty;
      else if (r.includes("removal")) n.removal += a.qty;
    }
    return n;
  });
  const statusOf = (a: SlotView): [string, string] =>
    a.status === "in_box"
      ? ["box", tb.inABox]
      : a.status === "other_deck"
        ? ["deck", tb.inDecks(a.elsewhere.map((e) => e.name).join(", "))]
        : a.status === "missing"
          ? ["buy", tb.toBuy]
          : a.status === "proxy"
            ? ["deck", t.slots.proxy]
            : ["box", td.here];

  // ---------- Card details, keys ----------
  let detail = $state<string | null>(null);
  let detailList = $state<string[]>([]);
  const printingFor = (o: string) => pool.find((c) => c.oracle_id === o)?.scryfall_id ?? slots.find((s) => s.oracle_id === o)?.scryfall_id ?? null;
  let busyCard = $state<string | null>(null);
  async function fromDetails(s: Suggestion) {
    busyCard = s.oracle_id;
    try {
      await toggle(s);
    } catch (e) {
      error = String(e);
    } finally {
      busyCard = null;
    }
  }

  let layer: HTMLElement | undefined = $state();
  let root: HTMLElement | undefined = $state();
  let stickyEl: HTMLElement | undefined = $state();
  let types = $state<string[]>([]);
  let visible = $state<string[]>([]);
  let sel = $state<string | null>(null);
  function onkey(e: KeyboardEvent) {
    if (!forList(e, layer)) return;
    const n = Number(e.key);
    if (n >= 1 && n <= lists.length) return void (list = lists[n - 1]);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      sel = stepIn(visible, sel, e.key === "ArrowDown" ? 1 : -1);
      reveal(`.dbuild .blist.on [data-oracle="${sel}"]`);
    } else if (e.key === " " && sel) {
      e.preventDefault();
      const s = pool.find((c) => c.oracle_id === sel);
      if (s && busyCard === null) void fromDetails(s);
    } else if (e.key === "Enter" && sel && !(e.target instanceof Element && e.target.closest("button"))) {
      detail = sel;
      detailList = visible;
    } else if (e.key === "/") {
      e.preventDefault();
      root?.querySelector<HTMLInputElement>(".blist.on [data-find]")?.focus();
    } else if (e.key === "Escape") leave();
  }
</script>

<svelte:window onkeydown={onkey} />

{#snippet cards(l: List, items: Suggestion[])}
  <SuggestionList
    panels
    cards={items}
    actionLabel={t.advice.addToDeck}
    doneText={t.advice.addedToDeck}
    undoneText=""
    onaction={toggle}
    picked={isIn}
    unpick={addedHere}
    sel={list === l ? sel : null}
    bind:visible={() => visible, (v) => list === l && (visible = v)}
    bind:sectionNames={() => types, (v) => list === l && (types = v)}
    onopen={(s, o) => ((detail = s.oracle_id), (detailList = o))}
  />
{/snippet}

{#snippet addedRows()}
  {#if added.length}
    <section class="lpanel">
      <div class="ahead">
        <p class="muted small note">{message || td.addedNote}</p>
        <button class="pill" class:on={picker.on} aria-pressed={picker.on} onclick={() => (picker.on ? picker.stop() : picker.start())}>{td.select}</button>
      </div>
      {#each added as a (a.slot_id)}
        {@const [st, where] = statusOf(a)}
        <div class="lrow" class:picked={picker.has(a.slot_id)}>
          <button class="open" aria-pressed={picker.on ? picker.has(a.slot_id) : undefined} use:press={() => (picker.on ? picker.toggle(a.slot_id) : picker.start(a.slot_id))} onclick={() => picker.on ? picker.toggle(a.slot_id) : ((detail = a.oracle_id), (detailList = added.map((x) => x.oracle_id)))}>
            <img class="lth" src={cardImage(a.scryfall_id, "art_crop")} alt="" loading="lazy" />
            <span class="lt"><span>{cn(a.name, a.oracle_id)}</span><small class={st}>{where}</small></span>
          </button>
          {#if picker.on}<span class="chk" class:on={picker.has(a.slot_id)}>{#if picker.has(a.slot_id)}<Check size={16} />{/if}</span>
          {:else}<button class="lrb" onclick={() => drop(a.oracle_id)} aria-label="{tb.takeOut}: {cn(a.name, a.oracle_id)}"><X size={15} /></button>{/if}
        </div>
      {/each}
    </section>
  {:else}
    <p class="hint">{td.noneAdded}</p>
  {/if}
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="layer dbuild"
  class:phone
  data-scrolls
  bind:this={layer}
  use:portal
  use:swipeBack={leave}
  role="dialog"
  tabindex="-1"
  aria-modal="true"
  aria-label={td.title(name)}
>
  <div class="inner" class:choosing={picker.on} bind:this={root}>
    <header>
      {#if commanders[0]}<div class="art" style:background-image="url({cardImage(commanders[0].scryfall_id, 'art_crop')})"></div>{/if}
      <button class="lrb back" onclick={onclose} aria-label={t.common.back}><ChevronLeft size={20} /></button>
      <div class="tt">
        <h2>{td.title(name)}</h2>
        <small>{td.count(tally.cards)}</small>
        {#if bracket > start.bracket}<small class="raised">{td.raised(start.bracket, bracket)}</small>{/if}
      </div>
      <span class="hex"><Hex n={bracket} size={38} /></span>
    </header>

    <div class="cols" class:two={!phone}>
      <div class="mid">
        {#if phone}<TallyPanel {tally} warn />{/if}
        {#if error}<p class="error">{error}</p>{/if}
        <div class="bar" bind:this={stickyEl}>
          <nav class="subtabs" class:many={lists.length > 3} aria-label={tb.lists}>
            {#each lists as l (l)}
              <button class:on={list === l} onclick={() => (list = l)}>{nameOf(l)}{#if countOf(l) !== null}<sup>{countOf(l)}</sup>{/if}</button>
            {/each}
          </nav>
          {#if list !== "added"}<TypesBar {types} {root} bar={stickyEl} />{/if}
        </div>
        <div class="pages" use:pager={{ index: lists.indexOf(list), count: lists.length, onchange: (i) => (list = lists[i]), enabled: screen.touch }}>
          {#each lists as l, i (l)}
            <div class="blist" class:on={list === l} data-page={i}>
              {#if l === "edhrec"}
                <EdhrecFilters {sug} {filter} busy={edhrecBusy} onfilter={setFilter} note={td.ownAim} />
                {#if !sug.roles_known}<p class="hint">{tb.rolesLater}</p>{/if}
                {@render cards(l, sug.cards)}
              {:else if l === "owned"}
                <div class="seg boxes" role="group" aria-label={tb.whereCard}>
                  <button class:soft={boxesOnly} onclick={() => (boxesOnly = true)}>{tb.boxes}</button>
                  <button class:soft={!boxesOnly} onclick={() => (boxesOnly = false)}>{tb.boxesDecks}</button>
                </div>
                {#if owned}{@render cards(l, ownedShown)}{:else}<p class="hint">{tb.loadingCards}</p>{/if}
              {:else if l === "search" && found}
                <p class="hint">{tb.searchFor(searched)}</p>
                {@render cards(l, found)}
              {:else if l === "added"}
                {@render addedRows()}
              {/if}
              {#if l !== "added"}
                <form class="scry" onsubmit={(e) => (e.preventDefault(), runSearch())}>
                  <span class="muted small">{tb.notHere}</span>
                  <label class="find">
                    <SearchIcon size={16} />
                    <input type="search" bind:value={query} placeholder={tb.searchPlaceholder} enterkeyhint="search" />
                  </label>
                  {#if searching}<span class="muted small">{tb.searching}</span>{/if}
                </form>
              {/if}
            </div>
          {/each}
        </div>
      </div>
      {#if !phone}
        <aside>
          <TallyPanel {tally} warn />
          <h3>{td.added} <small class="muted">{added.length}</small></h3>
          <div class="scroll">{@render addedRows()}</div>
          {#if screen.size === "pc" && !screen.finger}
            <p class="keys muted">
              <span><kbd>1</kbd>–<kbd>{lists.length}</kbd> {td.keys[0]}</span><span><kbd>↑</kbd><kbd>↓</kbd> {td.keys[1]}</span>
              <span><kbd>{t.common.key.space}</kbd> {td.keys[2]}</span><span><kbd>{t.common.key.enter}</kbd> {td.keys[3]}</span>
              <span><kbd>/</kbd> {td.keys[4]}</span><span><kbd>{t.common.key.esc}</kbd> {td.keys[5]}</span>
            </p>
          {/if}
        </aside>
      {/if}
    </div>
  </div>
</div>

{#if picker.on}
  <DeckPickBar layer {deckId} deckName={name} slots={added} keys={addedIds} {picker} {onchange} notify={(m) => (message = m)} />
{/if}
{#if removing}
  <RemoveCards {deckId} deckName={name} slots={[removing]} onclose={() => (removing = null)} ondone={async (m) => ((removing = null), (message = m), await onchange())} />
{/if}

{#if detail}
  <CardDetailView
    page="decks"
    oracleId={detail}
    scryfallId={printingFor(detail)}
    list={detailList}
    {printingFor}
    action={(o) => {
      const s = pool.find((c) => c.oracle_id === o);
      if (!s) return null;
      if (isIn(s)) return { label: t.advice.inTheDeck, done: true, run: () => addedHere(s) && void fromDetails(s) };
      return { label: busyCard === o ? t.advice.adding : t.advice.addToDeck, run: () => void fromDetails(s) };
    }}
    onclose={() => ((detail = null), (detailList = []))}
  />
{/if}

<style>
  .layer {
    position: fixed;
    inset: 0;
    z-index: 38;
    background: radial-gradient(120% 70% at 50% 0%, var(--bg2), var(--bg) 70%);
    color: var(--text);
    overflow-y: auto;
    overscroll-behavior: contain;
    outline: none;
  }
  .inner {
    max-width: 1500px;
    margin: 0 auto;
    padding: 0 16px calc(env(safe-area-inset-bottom) + 40px);
  }
  header {
    position: relative;
    display: flex;
    align-items: flex-end;
    gap: 12px;
    margin: 0 -16px 10px;
    padding: calc(env(safe-area-inset-top) + 14px) 16px 14px;
    min-height: 150px;
    box-sizing: border-box;
  }
  .art {
    position: absolute;
    inset: 0;
    background-size: cover;
    background-position: 50% 22%;
    -webkit-mask-image: linear-gradient(180deg, #000 45%, transparent);
    mask-image: linear-gradient(180deg, #000 45%, transparent);
  }
  .art::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, transparent 20%, rgba(0, 0, 0, 0.6));
  }
  .back {
    position: relative;
    width: 40px;
    height: 40px;
    background: color-mix(in srgb, var(--bg) 55%, transparent);
    backdrop-filter: blur(8px);
    cursor: pointer;
  }
  /* On the art in both themes: light text with a shadow. */
  .tt {
    position: relative;
    min-width: 0;
    color: #fff;
    text-shadow: 0 2px 10px rgba(0, 0, 0, 0.8), 0 0 2px rgba(0, 0, 0, 0.9);
  }
  .tt h2 {
    margin: 0;
    font-size: 24px;
    font-weight: 600;
    line-height: 1.15;
  }
  .tt small {
    font-size: 13px;
    color: rgba(255, 255, 255, 0.88);
  }
  .tt small.raised {
    display: block;
    color: #ffd9a0;
  }
  .hex {
    position: relative;
    margin-left: auto;
    flex: none;
  }
  .ahead {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
  }
  .lrow.picked {
    background: color-mix(in srgb, var(--a1) 12%, transparent);
    border-radius: calc(10px * var(--rs));
  }
  /* Room for the actions bar under the last card. */
  .inner.choosing {
    padding-bottom: calc(env(safe-area-inset-bottom) + 170px);
  }
  .cols.two {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .mid {
    min-width: 0;
  }
  aside {
    position: sticky;
    top: 14px;
    max-height: calc(100dvh - 28px);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  aside h3 {
    margin: 6px 4px 0;
    font-size: 18px;
    font-weight: 500;
  }
  .scroll {
    overflow-y: auto;
    min-height: 0;
    scrollbar-width: thin;
  }
  .lpanel {
    margin-top: 0;
  }
  .small {
    font-size: 12.5px;
  }
  .note {
    margin: 0 0 8px;
  }
  .hint {
    color: var(--muted);
    font-size: 13px;
    margin: 6px 4px;
  }
  .error {
    color: var(--danger);
  }
  .bar {
    position: sticky;
    top: env(safe-area-inset-top);
    z-index: 5;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px 4px;
    margin: 0 -4px;
    background: linear-gradient(180deg, var(--bg) 70%, transparent);
  }
  .subtabs {
    display: flex;
    padding: 4px;
    border-radius: var(--r-pill);
    background: var(--glass-strong);
    border: 1px solid var(--edge);
  }
  .subtabs button {
    flex: 1 1 auto;
    min-width: 0;
    padding: 8px 5px;
    border-radius: var(--r-pill);
    font-size: 14px;
    color: var(--muted);
    background: none;
    border: none;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    cursor: pointer;
  }
  /* Four names on a narrow phone (French ones are long). */
  .phone .subtabs.many button {
    font-size: 12.5px;
    padding-inline: 4px;
  }
  .subtabs sup {
    font-size: 10px;
    margin-left: 3px;
  }
  .subtabs button.on {
    background: color-mix(in srgb, var(--a1) 22%, transparent);
    color: var(--soft-text);
    font-weight: 600;
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--a1) 50%, transparent);
  }
  .pages {
    position: relative;
    overflow: clip;
    min-width: 0;
  }
  .blist {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .blist:not(.on) {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    visibility: hidden;
  }
  .blist:global(.peek) {
    visibility: visible;
  }
  .seg.boxes {
    align-self: flex-start;
  }
  .scry {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 14px;
  }
  .find {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 42px;
    padding: 0 16px;
    border-radius: var(--r-pill);
    background: var(--glass-strong);
    border: 1px solid var(--edge);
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
    padding: 0;
  }
  .open {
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
    text-align: left;
    cursor: pointer;
  }
  .lrow .lt > small.box {
    color: var(--win);
  }
  .lrow .lt > small.deck {
    color: var(--info);
  }
  .lrow .lt > small.buy {
    color: var(--danger);
  }
  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 12px;
    font-size: 12px;
    margin: 6px 4px 0;
  }
</style>
