<script lang="ts">
  // A deck's Build sub-tab (round 14): how it compares with a usual skeleton, EDHREC's suggestions for its
  // commander (cards you own first; "Show all" opens the full list with its filters), and its combos
  // (Commander Spellbook).
  import Plus from "@lucide/svelte/icons/plus";
  import Check from "@lucide/svelte/icons/check";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import {
    addToDeckList,
    deckCombos,
    deckSuggestions,
    openUrl,
    refreshCardLists,
    swapCards,
    cardImage,
    ROLE_NAMES,
    type Combo,
    type DeckCombos,
    type Suggestion,
    type Suggestions,
    type SlotView,
    type Tally,
  } from "$lib/api";
  import SuggestionList from "$lib/SuggestionList.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import ArrowRight from "@lucide/svelte/icons/arrow-right";
  import { swaps } from "$lib/swaps";

  let {
    deckId,
    onchange,
    slots = [],
    theme = null,
    bracket = 0,
  }: {
    deckId: number;
    onchange: () => void;
    slots?: SlotView[];
    /** The kind of deck and bracket aimed for (Info): the suggestions and swaps follow them. */
    theme?: string | null;
    bracket?: number;
  } = $props();

  let sug = $state<Suggestions | null>(null);
  let sugError = $state("");
  let combos = $state<DeckCombos | null>(null);
  let comboError = $state("");
  let rolesBusy = $state(false);
  let detail = $state<string | null>(null);
  let detailList = $state<string[]>([]);
  let open = $state<Record<string, boolean>>({});

  // Swaps to consider: owned cards in boxes that EDHREC's players run more than the deck's weakest.
  const swapList = $derived(sug ? swaps(slots, sug.cards) : []);
  // Card details opened from a swap go through the swaps' cards, out then in.
  const swapIds = $derived(swapList.flatMap((w) => [w.out.oracle_id, w.in.oracle_id]).filter((o): o is string => !!o));
  let swapsShown = $state(3);
  let swapBusy = $state(false);
  let swapMessage = $state("");
  async function swap(outOracle: string, inOracle: string) {
    swapBusy = true;
    swapMessage = "";
    try {
      await swapCards(deckId, outOracle, inOracle);
      onchange();
      await loadSuggestions();
    } catch (e) {
      swapMessage = String(e);
    } finally {
      swapBusy = false;
    }
  }

  async function loadSuggestions() {
    try {
      sug = await deckSuggestions(deckId);
      sugError = "";
    } catch (e) {
      sugError = String(e);
    }
  }
  async function loadCombos() {
    try {
      combos = await deckCombos(deckId);
      comboError = "";
    } catch (e) {
      comboError = String(e);
    }
  }
  $effect(() => {
    void deckId;
    loadCombos();
  });
  $effect(() => {
    void deckId;
    void theme;
    void bracket;
    loadSuggestions();
  });
  // Which EDHREC page the suggestions come from, e.g. "Bracket 3 · Reanimator".
  const themeName = (slug: string | null) => (slug ? (sug?.themes.find((t) => t.slug === slug)?.name ?? slug.replace(/-/g, " ")) : "");
  const pageName = $derived(
    sug ? [sug.filter?.bracket ? `Bracket ${sug.filter.bracket}` : "", themeName(sug.filter?.theme ?? null)].filter(Boolean).join(" · ") || "all brackets and themes" : "",
  );
  // The theme chosen has no EDHREC page (for this bracket): a broader one was used.
  const themeMissing = $derived(!!sug?.filter && !!theme && sug.filter.theme !== theme);

  async function getRoles() {
    rolesBusy = true;
    try {
      await refreshCardLists(false);
      await loadSuggestions();
    } catch (e) {
      sugError = String(e);
    } finally {
      rolesBusy = false;
    }
  }

  const owned = (name: string) => combos?.missing.find((m) => m.name === name);
  // Card details opened from a missing combo piece go through every missing piece.
  const missingIds = $derived((combos?.missing ?? []).map((m) => m.oracle_id).filter((o): o is string => !!o));
  const piece = (o: string) => combos?.missing.find((m) => m.oracle_id === o);
  let added = $state<Record<string, boolean>>({});
  const tag = (c: Combo) =>
    ({ R: "Ruthless", S: "Spicy", P: "Powerful", O: "Oddball", C: "Casual", E: "Exhibition", B: "Bracket 2-ish" })[c.bracket_tag ?? ""] ?? "";

  // The usual skeleton of a 100-card deck: the number to reach (the bar is full there), and the least
  // that still counts as enough.
  const SKELETON: { key: keyof Tally; label: string; goal: number; min: number }[] = [
    { key: "ramp", label: "Ramp", goal: 10, min: 9 },
    { key: "draw", label: "Card draw", goal: 10, min: 9 },
    { key: "removal", label: "Removal", goal: 8, min: 8 },
    { key: "board_wipe", label: "Board wipes", goal: 3, min: 2 },
    { key: "lands", label: "Lands", goal: 36, min: 35 },
  ];

  let role = $state("");
  let showAll = $state(false);
  let adding = $state<string | null>(null);
  // Cards you own first, then the most played; the ones already in the deck left out.
  const top = $derived(
    (sug?.cards ?? [])
      .filter((s) => s.oracle_id && !s.in_deck && (!role || s.roles.includes(role)))
      .sort((a, b) => Number(b.owned > 0) - Number(a.owned > 0) || b.inclusion - a.inclusion)
      .slice(0, 6),
  );
  function place(s: Suggestion): { text: string; kind: string } {
    if (s.in_boxes) return { text: "In a box", kind: "box" };
    if (s.in_decks.length) return { text: `In ${s.in_decks[0]}`, kind: "deck" };
    if (s.owned) return { text: "Owned", kind: "box" };
    return { text: "Not owned", kind: "none" };
  }
  async function add(s: Suggestion) {
    adding = s.oracle_id;
    try {
      await addToDeckList(deckId, s.oracle_id!);
      s.in_deck = true;
      if (sug?.tally) sug.tally.cards++;
      onchange();
    } catch (e) {
      sugError = String(e);
    } finally {
      adding = null;
    }
  }
  const printingOf = (o: string) => {
    const m = piece(o);
    return sug?.cards.find((c) => c.oracle_id === o)?.scryfall_id ?? (m ? (combos?.pictures?.[m.name] ?? null) : null);
  };
  async function addPiece(o: string) {
    adding = o;
    try {
      await addToDeckList(deckId, o);
      added[o] = true;
      onchange();
    } catch (e) {
      comboError = String(e);
    } finally {
      adding = null;
    }
  }
  // A combo piece's picture: the deck's own printing, else EDHREC's, else any printing (fetched once).
  const art = (name: string) =>
    slots.find((s) => s.name === name)?.scryfall_id ?? sug?.cards.find((c) => c.name === name)?.scryfall_id ?? combos?.pictures?.[name] ?? null;
</script>

<!-- ---------- Skeleton ---------- -->
{#if sug?.tally}
  {@const t = sug.tally}
  <section class="card glass">
    <h3>Against a usual skeleton <small class="muted">{t.cards} cards</small></h3>
    {#if sug.roles_known}
      {#each SKELETON as k (k.key)}
        <div class="bar" class:low={t[k.key] < k.min}>
          <span>{k.label}</span>
          <b>{t[k.key]} / {k.goal}</b>
          <span class="track"><span style:width="{Math.min(100, (100 * t[k.key]) / k.goal)}%"></span></span>
        </div>
      {/each}
      <p class="sub">Roles come from Scryfall's community tags; a card can count in several.</p>
    {:else}
      <p class="sub">Ramp, card draw, removal and board wipes come from Scryfall's tags, downloaded once a week.</p>
      <button class="pill act" disabled={rolesBusy} onclick={getRoles}>{rolesBusy ? "Downloading (about a minute)…" : "Download them now"}</button>
    {/if}
  </section>
{/if}

<!-- ---------- Swaps ---------- -->
{#if swapList.length}
  <section class="card glass">
    <h3>Swaps to consider <small class="muted">cards in your boxes</small></h3>
    <p class="muted small">Each card in a box beside the card of the same kind that EDHREC's {sug?.num_decks.toLocaleString()} decks ({pageName}) play the least. The card out goes to that box.</p>
    {#each swapList.slice(0, swapsShown) as w (w.in.oracle_id)}
      <div class="swap">
        <div class="pair">
        <button class="swap-card" onclick={() => ((detail = w.out.oracle_id), (detailList = swapIds))}>
          <img src={cardImage(w.out.scryfall_id, "art_crop")} alt="" loading="lazy" />
          <span><span class="nm">{w.out.name}</span><small class="muted">{w.out.inclusion == null ? "not on EDHREC" : `${Math.round(w.out.inclusion)} % of decks`}</small></span>
        </button>
        <button class="swap-card" onclick={() => ((detail = w.in.oracle_id), (detailList = swapIds))}>
          <ArrowRight size={16} class="arrow" />
          {#if w.in.scryfall_id}<img src={cardImage(w.in.scryfall_id, "art_crop")} alt="" loading="lazy" />{/if}
          <span><span class="nm">{w.in.name}</span><small class="good">{Math.round(w.in.inclusion)} % of decks</small></span>
        </button>
        </div>
        <button class="pill" disabled={swapBusy} onclick={() => swap(w.out.oracle_id, w.in.oracle_id)}>Swap</button>
      </div>
    {/each}
    {#if swapMessage}<p class="error small">{swapMessage}</p>{/if}
    {#if swapList.length > swapsShown}
      <button class="link" onclick={() => (swapsShown = swapList.length)}>Show {swapList.length - swapsShown} more ›</button>
    {/if}
  </section>
{/if}

<!-- ---------- EDHREC ---------- -->
<section class="card glass">
  <h3>
    Suggestions
    {#if sug && !showAll}
      <label class="pill sel">
        <select bind:value={role} aria-label="Role">
          <option value="">Any role</option>
          {#each Object.entries(ROLE_NAMES) as [k, v] (k)}<option value={k}>{v}</option>{/each}
        </select>
      </label>
    {/if}
  </h3>
  {#if sugError}
    <p class="error">{sugError}</p>
  {:else if !sug}
    <p class="sub">Asking EDHREC (and Scryfall for cards this device has not seen yet)…</p>
  {:else if showAll}
    <p class="sub">From {sug.num_decks.toLocaleString()} decks with {sug.commanders.join(" + ")} ({pageName}).</p>
    <SuggestionList
      cards={sug.cards}
      actionLabel="Add to deck"
      doneText="added to the deck"
      onaction={async (s) => {
        await addToDeckList(deckId, s.oracle_id!);
        s.in_deck = true;
        if (sug?.tally) sug.tally.cards++;
        onchange();
      }}
      onopen={(s, o) => ((detail = s.oracle_id), (detailList = o))}
    />
    <p class="links"><button class="link" onclick={() => (showAll = false)}>Show fewer</button> · <button class="link" onclick={() => openUrl(sug!.url)}>Open on EDHREC</button></p>
  {:else}
    <p class="sub">From EDHREC ({sug.num_decks.toLocaleString()} decks · {pageName}), cards you own first.</p>
    {#if themeMissing}<p class="sub">EDHREC has no {themeName(theme)} page for this commander: these come from a broader page.</p>{/if}
    {#each top as s (s.oracle_id)}
      {@const p = place(s)}
      <div class="sug">
        <button class="sug-main" onclick={() => ((detail = s.oracle_id), (detailList = top.map((t) => t.oracle_id).filter((o): o is string => !!o)))}>
          {#if s.scryfall_id}<img src={cardImage(s.scryfall_id, "art_crop")} alt="" loading="lazy" />{:else}<span class="noimg"></span>{/if}
          <span class="sug-text"><span>{s.name}</span><small class="muted">In {Math.round(s.inclusion)}% of decks</small></span>
        </button>
        <span class="where {p.kind}">{p.text}</span>
        <button class="round plus" disabled={adding === s.oracle_id || s.in_deck} onclick={() => add(s)} aria-label="Add {s.name} to the deck">
          {#if s.in_deck}<Check size={18} />{:else}<Plus size={18} />{/if}
        </button>
      </div>
    {:else}
      <p class="sub">Nothing left to suggest{role ? " for this role" : ""}.</p>
    {/each}
    <p class="links"><button class="link" onclick={() => (showAll = true)}>Show all</button> · <button class="link" onclick={() => openUrl(sug!.url)}>Open on EDHREC</button></p>
  {/if}
</section>

<!-- ---------- Combos ---------- -->
<section class="card glass">
  <h3>Combos <small class="muted">Commander Spellbook</small></h3>
  {#if comboError}
    <p class="error">Could not reach Commander Spellbook: {comboError}</p>
  {:else if !combos}
    <p class="sub">Looking for combos…</p>
  {:else}
    <h4>In this deck · {combos.included.length}</h4>
    {#each combos.included as c (c.id)}
      {@render combo(c)}
    {:else}
      <p class="sub">No known combo in this deck.</p>
    {/each}
    {#if combos.almost.length}
      <h4>One card away · {combos.almost.length}</h4>
      {#each combos.almost.slice(0, open.__more ? undefined : 6) as c (c.id)}
        {@render combo(c)}
      {/each}
      {#if combos.almost.length > 6 && !open.__more}
        <button class="link" onclick={() => (open.__more = true)}>Show all {combos.almost.length}</button>
      {/if}
    {/if}
  {/if}
</section>

{#snippet combo(c: Combo)}
  <div class="combo">
    <div class="combo-row">
      <button class="combo-main" onclick={() => (open[c.id] = !open[c.id])} aria-expanded={!!open[c.id]}>
        <span class="pics">
          {#each c.cards.slice(0, 2) as name (name)}
            {@const id = art(name)}
            {#if id}<img src={cardImage(id, "small")} alt="" loading="lazy" />{:else}<span class="pic">{name.charAt(0)}</span>{/if}
          {/each}
        </span>
        <span class="combo-text">
          <span>{c.cards.join(" + ")}{c.produces.length ? `: ${c.produces.slice(0, 2).join(", ").toLowerCase()}` : ""}</span>
          {#if tag(c)}<small class="muted">{tag(c)}</small>{/if}
        </span>
      </button>
      <button class="ext" onclick={() => openUrl(c.url)} aria-label="Open on Commander Spellbook"><ExternalLink size={18} /></button>
    </div>
    {#each c.missing as m (m)}
      {@const o = owned(m)}
      <p class="missing">
        Missing:
        {#if o?.oracle_id}
          {@const id = o.oracle_id}
          <button class="piece" onclick={() => ((detail = id), (detailList = missingIds))}>{m}</button>
        {:else}<strong>{m}</strong>{/if}
        {#if o?.owned}<span class="have">({o.in_boxes ? `${o.in_boxes} in your boxes` : "you own it, in another deck"})</span>{:else}<span class="not">(not owned)</span>{/if}
      </p>
    {/each}
    {#if open[c.id]}
      {#if c.prerequisites}<p class="pre"><em>Needs:</em> {c.prerequisites}</p>{/if}
      <pre>{c.steps}</pre>
    {/if}
  </div>
{/snippet}

{#if detail}
  <CardDetailView
    page="decks"
    oracleId={detail}
    scryfallId={printingOf(detail)}
    list={detailList}
    printingFor={printingOf}
    action={(o) => {
      const s = sug?.cards.find((c) => c.oracle_id === o);
      const m = s ? undefined : piece(o);
      if (m) {
        return added[o]
          ? { label: "In the deck ✓", done: true, run: () => {} }
          : { label: adding === o ? "Adding…" : "Add to deck", run: () => addPiece(o) };
      }
      if (!s) return null;
      return s.in_deck
        ? { label: "In the deck ✓", done: true, run: () => {} }
        : { label: adding === o ? "Adding…" : "Add to deck", run: () => add(s) };
    }}
    onclose={() => ((detail = null), (detailList = []))}
  />
{/if}

<style>
  .swap {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 8px;
    padding: 8px 0;
    border-top: 1px solid var(--edge);
  }
  .pair {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .swap :global(.arrow) {
    color: var(--a1);
    flex: none;
    margin: 0 -4px 0 0;
  }
  .swap-card:first-child {
    opacity: 0.75;
  }
  .swap-card:first-child img {
    margin-left: 20px;
  }
  .swap-card {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    background: none;
    border: none;
    padding: 0;
    text-align: left;
    color: var(--text);
    cursor: pointer;
  }
  .swap-card img {
    width: 44px;
    height: 32px;
    object-fit: cover;
    border-radius: 6px;
    flex: none;
  }
  .swap-card > span {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .swap-card .nm {
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .swap-card small {
    font-size: 12px;
  }
  .good {
    color: var(--good, #4cc38a);
  }
  .small {
    font-size: 13px;
  }
  .card {
    border-radius: 20px;
    padding: 14px 16px;
    margin-bottom: 12px;
  }
  h3 {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin: 0 0 10px;
    font-size: 18px;
    font-weight: 600;
  }
  h3 small {
    font-size: 14px;
    font-weight: 400;
  }
  h4 {
    margin: 12px 0 4px;
    font-size: 14px;
    font-weight: 500;
    color: var(--muted);
  }
  .sub {
    color: var(--muted);
    font-size: 13px;
    margin: 6px 0;
  }
  .bar {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 4px 8px;
    margin-bottom: 10px;
  }
  .bar b {
    font-weight: 500;
    color: var(--a1);
  }
  .bar.low b {
    color: #d6a94a;
  }
  .track {
    grid-column: 1 / -1;
    height: 8px;
    border-radius: 4px;
    background: var(--surface-2);
    overflow: hidden;
  }
  .track span {
    display: block;
    height: 100%;
    border-radius: 4px;
    background: linear-gradient(90deg, var(--a1), var(--a2));
  }
  .low .track span {
    background: #d6a94a;
  }
  .sel {
    display: inline-flex;
    padding: 0 4px 0 8px;
    font-size: 14px;
    font-weight: 400;
  }
  .sel select {
    background: none !important;
    border: none !important;
    padding: 5px 2px !important;
    color: var(--text);
  }
  .sug {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 0;
    border-bottom: 1px solid var(--edge);
  }
  .sug-main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    background: none;
    border: none;
    padding: 0;
    text-align: left;
  }
  .sug-main img,
  .noimg {
    width: 58px;
    height: 42px;
    border-radius: 7px;
    object-fit: cover;
    flex: none;
    background: var(--surface-2);
  }
  .sug-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    font-size: 15px;
  }
  .sug-text small {
    font-size: 13px;
  }
  .where {
    flex: none;
    width: 80px;
    text-align: center;
    font-size: 12px;
    padding: 2px 4px;
    border-radius: 999px;
    border: 1px solid currentColor;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .where.box {
    color: #5aa6cf;
  }
  .where.deck {
    color: #c9a95e;
  }
  .where.none {
    color: var(--muted);
  }
  .plus {
    flex: none;
    width: 36px;
    height: 36px;
  }
  .links {
    text-align: center;
    margin: 10px 0 0;
    color: var(--a1);
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--a1);
  }
  .act {
    cursor: pointer;
  }
  .missing .piece {
    font: inherit;
    font-weight: 700;
    color: var(--a1);
    background: none;
    border: 0;
    padding: 0;
    cursor: pointer;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .combo {
    padding: 8px 0;
    border-bottom: 1px solid var(--edge);
  }
  .combo:last-child {
    border-bottom: none;
  }
  .combo-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .combo-main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    background: none;
    border: none;
    padding: 0;
    text-align: left;
  }
  .pics {
    display: flex;
    flex: none;
  }
  .pics img,
  .pic {
    width: 36px;
    height: 50px;
    border-radius: 4px;
    object-fit: cover;
    background: var(--surface-2);
    display: grid;
    place-items: center;
  }
  .pics > :nth-child(2) {
    margin-left: -12px;
    transform: rotate(6deg);
  }
  .combo-text {
    display: flex;
    flex-direction: column;
    font-size: 15px;
  }
  .ext {
    flex: none;
    background: none;
    border: none;
    color: var(--muted);
    padding: 6px;
  }
  .missing {
    margin: 6px 0 0;
    font-size: 14px;
  }
  .have {
    color: var(--win);
  }
  .not {
    color: var(--muted);
  }
  .pre {
    font-size: 14px;
  }
  pre {
    white-space: pre-wrap;
    font-family: inherit;
    font-size: 14px;
    color: var(--muted);
    margin: 6px 0 0;
  }
  .error {
    color: var(--danger);
  }
</style>
