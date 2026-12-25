<script lang="ts">
  // Decks tab (round 24, version C): compact rows like Home's "Recently played": art on the left, name and
  // colours, record · last played, warning pills, the bracket hexagon at the end. Top row: New deck, sort,
  // colour and bracket filters. Planned decks (a list only) come last, dashed, greyed art.
  // PC: the same rows, several across, planned decks in a side column.
  import { onDataChanged } from "$lib/undo.svelte";
  import { t } from "$lib/i18n";
  import { fabs } from "$lib/fab.svelte";
  const td = t.decks;
  import { onMount, tick } from "svelte";
  import DeckImportView from "$lib/DeckImportView.svelte";
  import Plus from "@lucide/svelte/icons/plus";
  import Hammer from "@lucide/svelte/icons/hammer";
  import Download from "@lucide/svelte/icons/download";
  import ArrowUpDown from "@lucide/svelte/icons/arrow-up-down";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import X from "@lucide/svelte/icons/x";
  import Check from "@lucide/svelte/icons/check";
  import Minus from "@lucide/svelte/icons/minus";
  import ListChecks from "@lucide/svelte/icons/list-checks";
  import Rows from "@lucide/svelte/icons/rows-3";
  import Trash from "@lucide/svelte/icons/trash-2";
  import { cardImage, deckList, deleteDecks, games, keep, type Game, places, refreshCardLists, remember, type HomeDeck, type Place } from "$lib/api";
  import { Picker } from "$lib/picker.svelte";
  import SelectBar from "$lib/SelectBar.svelte";
  import Sheet from "$lib/Sheet.svelte";
  import DeckView from "$lib/DeckView.svelte";
  import { scrollBox } from "$lib/tabs";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import { relativeDay } from "$lib/when";
  import { transition } from "$lib/transition";
  import { press } from "$lib/press";
  import DeckMenu from "$lib/DeckMenu.svelte";
  import { screen } from "$lib/size.svelte";
  import { deckStyle, theme } from "$lib/theme.svelte";
  import { designStyle } from "$lib/designs";
  import { readiness } from "$lib/moon";
  import { own } from "$lib/own/own.svelte";
  import { resultsByDeck } from "$lib/own/tools";

  let { wide = false, go }: { wide?: boolean; go: (tab: "build" | "import") => void } = $props();

  let decks = $state<HomeDeck[]>([]);
  let loaded = $state(false);
  let error = $state("");
  // The open deck is remembered, so coming back to the tab (or the app) lands on it again.
  let open = $state<number | null>(remember("openDeck", null));
  // The row whose art takes part in the open/close transition (its art grows into the deck screen's).
  let named = $state<number | null>(null);
  let listEl: HTMLElement | undefined = $state();
  // Tablet: the decks as tall tiles, three across, planned decks under them (round 37).
  // Phone sideways: the rows two across.
  const middle = $derived(screen.size === "middle");
  // Tablet tiles: the text lies on darkened art, in the light theme too, so it takes the dark theme's colours.
  const onArt = $derived(middle && !theme.dark && (theme.design === "khonsu" || theme.design === "material") ? designStyle(theme.design, theme.palette, true) + ";color:var(--text)" : undefined);
  const short = $derived(screen.size === "short");

  type Sort = "played" | "name" | "games" | "bracket";
  const SORTS = td.sorts as Record<Sort, string>;
  let sort = $state<Sort>(remember("deckSort", "played"));
  let colours = $state<string[]>([]);
  let bracket = $state<number | null>(null);
  let newMenu = $state(false);
  /** "+ Import a deck": the import screen is open. */
  let importing = $state(false);
  $effect(() => keep("deckSort", sort));
  $effect(() => keep("openDeck", open));

  // Long press on a deck (right click on the PC): open it straight on a sub-tab, or log a game with it.
  let held = $state<HomeDeck | null>(null);
  function openOn(id: number, sub: string) {
    keep("deckSub", sub);
    held = null;
    openDeck(id);
  }

  // A design of its own arranges the decks its way (lib/own); the plain list is one tap away.
  let asList = $state<boolean>(remember("own.deckList", false));
  $effect(() => keep("own.deckList", asList));
  let played = $state.raw<Game[]>([]);
  $effect(() => {
    void decks;
    if (own.set) games().then((g) => (played = g)).catch(() => {});
  });
  const results = $derived(resultsByDeck(played));

  async function openDeck(id: number) {
    named = id;
    await tick(); // the row carries its name before the old screen is captured
    transition(() => (open = id), "none", "deck-art");
  }

  async function load() {
    try {
      decks = await deckList();
      if (open !== null && !decks.some((t) => t.id === open)) open = null;
      loaded = true;
    } catch (e) {
      error = String(e);
    }
  }

  // The rule checks need Scryfall's lists of commanders etc.: fetched in the background when a week old.
  function refreshLists() {
    refreshCardLists(false)
      .then((r) => {
        if (r.refreshed.length && open === null) load();
      })
      .catch(() => {
        /* offline: the checks that need the lists say "not checked yet" */
      });
  }

  onMount(() => {
    load();
    refreshLists();
  });

  // Colour filter: decks containing every chosen colour; C = colourless decks.
  const matches = (d: HomeDeck) =>
    colours.every((c) => (c === "C" ? d.color_identity === "" : d.color_identity.includes(c))) && (bracket === null || d.bracket === bracket);
  const sorted = $derived(
    decks.filter(matches).sort((a, b) => {
      if (sort === "played") return (b.record.last_played ?? 0) - (a.record.last_played ?? 0) || a.name.localeCompare(b.name);
      if (sort === "games") return b.record.games - a.record.games || a.name.localeCompare(b.name);
      if (sort === "bracket") return b.bracket - a.bracket || a.name.localeCompare(b.name);
      return a.name.localeCompare(b.name);
    }),
  );
  const real = $derived(sorted.filter((d) => !d.planned));
  const planned = $derived(sorted.filter((d) => d.planned));

  function toggleColour(c: string) {
    colours = colours.includes(c) ? colours.filter((x) => x !== c) : [...colours, c];
  }

  function recordLine(d: HomeDeck): string {
    const r = d.record;
    if (!r.games) return td.noGame;
    const rate = Math.round((100 * r.wins) / r.games);
    return td.record(r.wins, r.losses, rate, relativeDay(r.last_played ?? 0));
  }

  type Pill = { text: string; kind: "bad" | "box" | "deck" | "proxy"; title?: string };
  function pills(d: HomeDeck): Pill[] {
    const out: Pill[] = [];
    if (d.failed_rules.length)
      out.push({ text: td.failsRules(d.failed_rules.length), kind: "bad", title: d.failed_rules.join("\n") });
    if (d.missing) out.push({ text: td.missing(d.missing), kind: "bad" });
    if (d.in_box) out.push({ text: td.inBox(d.in_box), kind: "box" });
    if (d.other_deck) out.push({ text: td.inOtherDecks(d.other_deck), kind: "deck" });
    if (d.proxies) out.push({ text: td.proxies(d.proxies), kind: "proxy" });
    return out;
  }
  const artists = (d: HomeDeck) => (d.commanders.length ? td.art(d.commanders.map((c) => c.artist ?? td.unknown).join(" · ")) : undefined);
  // Undo changed the data: show it again.
  onMount(() => onDataChanged(load));

  // ---------- Several decks at once (Select, or a deck's menu) ----------
  const picker = new Picker<number>();
  const picking = $derived(picker.on);
  const ownable = $derived(screen.size === "short" ? null : own.set);
  const mine = $derived(asList || picking ? null : ownable);
  const shownIds = $derived(sorted.map((d) => d.id));
  $effect(() => {
    if (open !== null) picker.stop();
  });
  const tap = (d: HomeDeck) => (picking ? picker.toggle(d.id) : openDeck(d.id));
  const hold = (d: HomeDeck) => (picking ? picker.toggle(d.id) : (held = d));

  // Deleting: real cards go to a box (chosen once), or are deleted with their decks.
  let deleting = $state<HomeDeck[] | null>(null);
  let boxes = $state<Place[]>([]);
  let box = $state<number | null>(remember("removeToBox", null));
  let keepCards = $state(true);
  let deleteBusy = $state(false);
  let deleteError = $state("");
  const withCards = $derived((deleting ?? []).filter((d) => !d.planned));
  async function askDelete(list: HomeDeck[]) {
    deleting = list;
    deleteError = "";
    keepCards = true;
    boxes = (await places()).filter((p) => p.kind === "box");
    if (box === null || !boxes.some((b) => b.id === box)) box = boxes[0]?.id ?? null;
  }
  async function confirmDelete() {
    if (!deleting) return;
    deleteBusy = true;
    try {
      const toBox = withCards.length && keepCards ? box : null;
      if (toBox !== null) keep("removeToBox", toBox);
      await deleteDecks(
        deleting.map((d) => d.id),
        toBox,
      );
      deleting = null;
      picker.stop();
      await load();
    } catch (e) {
      deleteError = String(e);
    } finally {
      deleteBusy = false;
    }
  }

  // Material's floating button.
  $effect(() => {
    fabs.decks =
      open === null && !importing && !picking
        ? { label: td.newDeck, icon: Plus, items: [{ label: td.buildFromOwned, icon: Hammer, run: () => go("build") }, { label: td.importList, icon: Download, run: () => (importing = true) }] }
        : null;
    return () => (fabs.decks = null);
  });
</script>

{#snippet art(d: HomeDeck)}
  <span class="art">
    {#if picking}<span class="chk" class:on={picker.has(d.id)}>{#if picker.has(d.id)}<Check size={16} />{/if}</span>{/if}
    {#each d.commanders as c, i (c.oracle_id)}
      <img
        src={cardImage(c.scryfall_id, "art_crop")}
        alt=""
        loading="lazy"
        style:view-transition-name={named === d.id && i === 0 ? "deck-art" : undefined}
      />
    {/each}
  </span>
{/snippet}

{#snippet plannedList()}
  {#if planned.length}
    <div class="sec">
      <h2>{td.planned}</h2>
      <small class="muted">{td.listOnly(planned.length)}</small>
      {#if picking}
        {@const ids = planned.map((d) => d.id)}
        {@const all = picker.allOf(ids)}
        {@const some = !all && picker.someOf(ids)}
        <button class="chk" class:on={all || some} class:some onclick={() => picker.setMany(ids, !all)} aria-label={all ? td.unselectPlanned : td.selectPlanned}>
          {#if all}<Check size={16} />{:else if some}<Minus size={16} />{/if}
        </button>
      {/if}
    </div>
    <div class="rows">
      {#each planned as d (d.id)}
        <button class="row planned" style={deckStyle(d.commanders[0]?.scryfall_id, d.accent, readiness(d))} class:picked={picker.has(d.id)} use:press={() => hold(d)} onclick={() => tap(d)} title={artists(d)}>
          {@render art(d)}
          <span class="text">
            <span class="name"><strong>{d.name}</strong><Pips identity={d.color_identity} /></span>
            <small class="muted">{d.cards} / 100{d.missing ? ` · ${td.toBuy(d.missing)}` : ""}{d.in_box ? ` · ${td.inBoxes(d.in_box)}` : ""}</small>
          </span>
          <span class="chev"><ChevronRight size={20} /></span>
        </button>
      {/each}
    </div>
  {/if}
{/snippet}

{#if importing}
  <DeckImportView
    onclose={async (done) => {
      importing = false;
      if (!done) return;
      await load();
      if (done.deckId !== null) openDeck(done.deckId);
    }}
  />
{/if}
{#if open !== null}
  <DeckView
    deckId={open}
    {wide}
    under={() => listEl ?? null}
    onback={(swiped) => {
      if (swiped) {
        // Dragged away already: the list is simply there, from its top.
        open = null;
        scrollBox(listEl).scrollTo({ top: 0 });
      } else {
        named = open;
        transition(() => (open = null), "none", "deck-art");
      }
      load();
    }}
  />
{/if}
<!-- The list stays drawn under an open deck (hidden), so swiping the deck away shows it at once. -->
<div class="list-layer" class:behind={open !== null} bind:this={listEl}>
  <div class="decks" class:wide class:tiles={middle} class:short>
    <div class="toolbar">
      <button class="new" onclick={() => (newMenu = !newMenu)} aria-expanded={newMenu}><Plus size={17} /> {td.newDeck}</button>
      {#if decks.length}
        <button class="pill selbtn" class:on={picking} aria-pressed={picking} onclick={() => (picking ? picker.stop() : picker.start())}
          ><ListChecks size={15} /> {td.select}</button
        >
      {/if}
      {#if ownable && decks.length}
        <button class="pill aslist" class:on={asList} aria-pressed={asList} onclick={() => (asList = !asList)}><Rows size={15} /> {t.own.asList}</button>
      {/if}
      <label class="pill sel">
        <ArrowUpDown size={15} />
        <select bind:value={sort} aria-label={td.sort}>
          {#each Object.entries(SORTS) as [k, label] (k)}<option value={k}>{label}</option>{/each}
        </select>
      </label>
      <span class="colours">
        {#each ["W", "U", "B", "R", "G", "C"] as c (c)}
          <button class="pip" class:on={colours.includes(c)} onclick={() => toggleColour(c)} aria-label={td.colour(c)} aria-pressed={colours.includes(c)}
            ><i class="ms ms-{c.toLowerCase()} ms-cost"></i></button
          >
        {/each}
      </span>
      <label class="pill sel" class:set={bracket !== null}>
        <select bind:value={bracket} aria-label={td.bracket}>
          <option value={null}>{td.bracket}</option>
          {#each [1, 2, 3, 4, 5] as n (n)}<option value={n}>Bracket {n}</option>{/each}
        </select>
      </label>
      {#if colours.length || bracket !== null}
        <button class="pill clear" onclick={() => ((colours = []), (bracket = null))}><X size={14} /> {td.clear}</button>
      {/if}
      {#if wide}<small class="muted count">{t.common.decks(real.length)}</small>{/if}
    </div>
    {#if newMenu}
      <div class="menu glass">
        <button onclick={() => go("build")}>{td.buildFromOwned}</button>
        <button onclick={() => ((importing = true), (newMenu = false))}>{td.importList}</button>
      </div>
    {/if}

    {#if error}
      <p class="error">{error}</p>
    {:else if loaded && decks.length === 0}
      <p class="glass empty">
        {td.noDecks} <button class="link" onclick={() => (importing = true)}>{td.importList}</button> {td.or}
        <button class="link" onclick={() => go("build")}>{td.buildOne}</button> {td.fromOwned}
      </p>
    {:else if mine && sorted.length}
      <mine.Decks decks={sorted} open={openDeck} {hold} {named} {results} />
    {:else}
      <div class="body">
        <div class="main-col">
          <div class="rows">
            {#each real as d (d.id)}
              <button class="row glass" style={deckStyle(d.commanders[0]?.scryfall_id, d.accent, readiness(d))} class:picked={picker.has(d.id)} use:press={() => hold(d)} onclick={() => tap(d)} title={artists(d)}>
                {@render art(d)}
                <span class="text" style={onArt}>
                  <span class="name">
                    <strong style:view-transition-name={named === d.id ? "deck-name" : undefined}>{d.name}</strong>
                    <span class="pips-wrap" style:view-transition-name={named === d.id ? "deck-pips" : undefined}><Pips identity={d.color_identity} /></span>
                  </span>
                  <small class="muted">{recordLine(d)}</small>
                  {#if pills(d).length}
                    <span class="pills">{#each pills(d) as p (p.text)}<span class="warn {p.kind}" title={p.title}>{p.text}</span>{/each}</span>
                  {/if}
                </span>
                <span class="hex"><Hex n={d.bracket} size={wide ? 52 : 48} name={named === d.id ? "deck-hex" : undefined} /></span>
              </button>
            {:else}
              {#if loaded && decks.some((d) => !d.planned)}<p class="muted empty">{td.noMatch}</p>{/if}
            {/each}
          </div>
          {#if !wide || middle}{@render plannedList()}{/if}
        </div>
        {#if wide && !middle}<aside class="side-col">{@render plannedList()}</aside>{/if}
      </div>
    {/if}
  </div>
</div>

{#if held}
  <DeckMenu
    deck={held}
    onopen={(sub) => openOn(held!.id, sub)}
    onclose={() => (held = null)}
    onlogged={load}
    onselect={() => (picker.start(held!.id), (held = null))}
    ondelete={() => (askDelete([held!]), (held = null))}
  />
{/if}

{#if picking && open === null}
  <SelectBar {picker} keys={shownIds} noun="deck">
    <button class="danger" disabled={!picker.count} onclick={() => askDelete(decks.filter((d) => picker.has(d.id)))}><Trash size={16} /> {td.deleteDots}</button>
  </SelectBar>
{/if}

{#if deleting}
  <Sheet label={td.deleteDecks} onclose={() => (deleting = null)}>
    <h3 class="del-title">{td.deleteQ(deleting.length === 1 ? deleting[0].name : td.nDecks(deleting.length))}</h3>
    <p class="muted small">
      {td.deleteText(deleting.length === 1)}
    </p>
    {#if withCards.length}
      <div class="del-opts">
        <label class="del-opt">
          <input type="radio" bind:group={keepCards} value={true} />
          <span>
            {td.moveToBox}
            <select bind:value={box} disabled={!keepCards}>
              {#each boxes as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
            </select>
            <small class="muted">{td.dropped}</small>
          </span>
        </label>
        <label class="del-opt">
          <input type="radio" bind:group={keepCards} value={false} />
          <span>{td.deleteCards} <small class="muted">{td.leaveCollection}</small></span>
        </label>
      </div>
      {#if keepCards && !boxes.length}<p class="error">{td.noBox}</p>{/if}
    {/if}
    {#if deleteError}<p class="error">{deleteError}</p>{/if}
    <div class="del-acts">
      <button class="danger" disabled={deleteBusy || (withCards.length > 0 && keepCards && box === null)} onclick={confirmDelete}><Trash size={16} /> {td.delete}</button>
      <button onclick={() => (deleting = null)}>{t.common.cancel}</button>
    </div>
  </Sheet>
{/if}

<style>
  .art .chk {
    position: absolute;
    z-index: 2;
    left: 8px;
    top: 50%;
    transform: translateY(-50%);
    background: rgba(0, 0, 0, 0.45);
    border-color: #fff;
  }
  .art .chk.on {
    background: var(--fill);
    border-color: transparent;
  }
  .row.picked {
    box-shadow: inset 0 0 0 2px var(--a1);
  }
  .del-title {
    margin: 4px 0 6px;
  }
  .del-opts {
    display: grid;
    gap: 10px;
    margin: 12px 0;
  }
  .del-opt {
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }
  .del-opt span {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .del-opt small {
    flex-basis: 100%;
  }
  .del-acts {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }
  .danger {
    color: var(--danger);
  }
  /* Under an open deck: not shown, except while a swipe takes the deck away (then it sits behind,
     from the top of the screen). */
  .list-layer.behind {
    display: none;
  }
  .list-layer.behind:global(.peek) {
    display: block;
    position: fixed;
    inset: 0;
    z-index: -1;
    overflow: hidden;
    padding: calc(70px + env(safe-area-inset-top)) 14px 0;
    pointer-events: none;
  }
  .pips-wrap {
    display: inline-flex;
    width: fit-content;
  }
  .decks {
    max-width: 760px;
    margin: 0 auto;
  }
  .decks.wide {
    max-width: 1500px;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 14px;
    overflow-x: auto;
    scrollbar-width: none;
    padding-bottom: 2px;
  }
  .wide .toolbar {
    flex-wrap: wrap;
    overflow: visible;
  }
  .new {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border-radius: var(--r-pill);
    padding: 7px 14px;
    border: none;
    background: var(--fill);
    color: var(--on-accent);
    white-space: nowrap;
  }
  .menu {
    display: grid;
    width: max-content;
    border-radius: calc(14px * var(--rp));
    padding: 6px;
    margin: -6px 0 14px;
  }
  .menu button {
    background: none;
    border: none;
    text-align: left;
    border-radius: calc(10px * var(--rs));
  }
  .menu button:hover {
    background: var(--glass-strong);
  }
  /* As tall as its neighbours (New deck, the sort, the colours). */
  .selbtn {
    flex: none;
    height: 32px;
    padding: 0 12px;
    font-size: 14px;
  }
  .sel {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 0 4px 0 10px;
  }
  .sel.set {
    background: color-mix(in srgb, var(--a1) 20%, transparent);
    border-color: color-mix(in srgb, var(--a1) 55%, transparent);
  }
  .sel select {
    background: none !important;
    border: none !important;
    padding: 6px 4px !important;
    font-size: 14px;
    color: var(--text);
  }
  .colours {
    flex: none;
    display: inline-flex;
    gap: 4px;
  }
  .pip {
    width: 32px;
    height: 32px;
    padding: 0;
    border-radius: 50%;
    display: grid;
    place-items: center;
    opacity: 0.55;
  }
  .pip.on {
    opacity: 1;
    border-color: var(--a1);
    background: color-mix(in srgb, var(--a1) 20%, transparent);
  }
  .clear {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
  }
  .count {
    margin-left: auto;
  }
  .wide .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    gap: 20px;
    align-items: start;
  }
  .rows {
    display: grid;
    gap: 10px;
  }
  .wide .main-col .rows {
    grid-template-columns: repeat(auto-fill, minmax(380px, 1fr));
  }
  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0;
    min-height: 84px;
    overflow: hidden;
    border-radius: calc(16px * var(--rp));
    text-align: left;
  }
  .wide .main-col .row {
    min-height: 96px;
  }
  .art {
    position: relative;
    align-self: stretch;
    width: 100px;
    flex: none;
    display: flex;
    -webkit-mask-image: linear-gradient(90deg, #000 70%, transparent);
    mask-image: linear-gradient(90deg, #000 70%, transparent);
  }
  .art img {
    flex: 1;
    min-width: 0;
    height: 100%;
    object-fit: cover;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 0;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .name strong {
    font-size: 17px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .text small {
    font-size: 13px;
  }
  .aslist {
    flex: none;
    white-space: nowrap;
  }
  .aslist :global(svg) {
    flex: none;
  }
  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    margin-top: 3px;
  }
  .warn {
    font-size: 12px;
    padding: 1px 8px;
    border-radius: var(--r-pill);
    border: 1px solid currentColor;
    white-space: nowrap;
  }
  .warn.bad {
    color: var(--danger);
  }
  .warn.box {
    color: var(--st-box);
  }
  .warn.deck {
    color: var(--st-other);
  }
  .warn.proxy {
    color: var(--a1);
  }
  .hex {
    align-self: stretch;
    display: grid;
    place-items: center;
    width: 70px;
    flex: none;
  }
  .sec {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin: 22px 2px 10px;
  }
  .side-col .sec {
    margin-top: 0;
  }
  .sec h2 {
    margin: 0;
    font-size: 19px;
    font-weight: 600;
  }
  .row.planned {
    min-height: 64px;
    background: color-mix(in srgb, var(--glass) 60%, transparent);
    border: 1px dashed var(--edge);
  }
  .planned .art {
    width: 90px;
    opacity: 0.55;
  }
  .chev {
    padding: 0 14px;
    color: var(--muted);
    display: grid;
  }
  .empty {
    padding: 16px;
    border-radius: calc(16px * var(--rp));
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--a1);
    text-decoration: underline;
  }
  .error {
    color: var(--danger);
  }
  /* Tablet: tall tiles, three across (the art fills the tile, the bracket in its corner, name, colours,
     record and warnings at the bottom); planned decks under them, two across. */
  .decks.tiles .body {
    display: block;
  }
  .decks.tiles .main-col .rows {
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 14px;
  }
  .decks.tiles .main-col .row.glass {
    position: relative;
    flex-direction: column;
    align-items: stretch;
    justify-content: flex-end;
    gap: 0;
    aspect-ratio: 0.76;
    min-height: 0;
    padding: 12px 14px;
    border-radius: calc(20px * var(--rp));
  }
  .decks.tiles .main-col .row.glass .art {
    position: absolute;
    inset: 0;
    width: 100%;
    -webkit-mask-image: none;
    mask-image: none;
  }
  .decks.tiles .main-col .row.glass::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, transparent 38%, rgba(5, 8, 20, 0.9) 88%);
    pointer-events: none;
  }
  .decks.tiles .main-col .row.glass .text {
    position: absolute;
    z-index: 1;
    left: 14px;
    right: 14px;
    bottom: 12px;
  }
  .decks.tiles .main-col .row.glass .hex {
    position: absolute;
    z-index: 1;
    top: 10px;
    left: 10px;
    transform: scale(0.62);
    transform-origin: top left;
  }
  .decks.tiles .rows:has(.planned),
  .decks.short .rows {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .decks.tiles .main-col .row.glass .name strong {
    font-size: 20px;
  }
  /* Small phones (360 points): a deck's colours drop under its name rather than cutting it. */
  @media (max-width: 400px) {
    .name {
      flex-wrap: wrap;
      row-gap: 2px;
    }
    .name strong {
      max-width: 100%;
    }
  }
</style>
