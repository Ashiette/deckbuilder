<script lang="ts">
  // A deck's Build sub-tab (round 14): how it compares with a usual skeleton, EDHREC's suggestions for its
  // commander (cards you own first; "Show all" opens the build screen, DeckBuildScreen.svelte), and its
  // combos (Commander Spellbook).
  import { cn, cnText } from "$lib/cardnames.svelte";
  import Plus from "@lucide/svelte/icons/plus";
  import { locale, t } from "$lib/i18n";
  const ta = t.advice;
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
  import DeckBuildScreen from "$lib/DeckBuildScreen.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import ArrowRight from "@lucide/svelte/icons/arrow-right";
  import { swaps } from "$lib/swaps";

  let {
    deckId,
    onchange,
    slots = [],
    name = "",
    identity = "",
    theme = null,
    aim = null,
    bracket = 0,
  }: {
    deckId: number;
    /** The deck changed: reload it (awaited, so the screen shows the change when it is done). */
    onchange: () => unknown;
    slots?: SlotView[];
    name?: string;
    /** The deck's colours ("WB"). */
    identity?: string;
    /** The kind of deck and bracket aimed for (Info): the suggestions and swaps follow them. */
    theme?: string | null;
    aim?: number | null;
    /** The bracket shown on the deck: its cards can raise it above the one aimed for. */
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
      void changed();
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
  // The deck's list changed: its two-card combos are looked up again, they count in the bracket.
  async function changed() {
    await onchange();
    await loadCombos();
    await onchange();
  }
  $effect(() => {
    void deckId;
    loadCombos();
  });
  $effect(() => {
    void deckId;
    void theme;
    void aim;
    loadSuggestions();
  });
  // Which EDHREC page the suggestions come from, e.g. "Bracket 3 · Reanimator".
  const themeName = (slug: string | null) => (slug ? (sug?.themes.find((t) => t.slug === slug)?.name ?? slug.replace(/-/g, " ")) : "");
  const pageName = $derived(
    sug ? [sug.filter?.bracket ? ta.bracketN(sug.filter.bracket) : "", themeName(sug.filter?.theme ?? null)].filter(Boolean).join(" · ") || ta.allPages : "",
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
    ta.tags[c.bracket_tag ?? ""] ?? "";

  // The usual skeleton of a 100-card deck: the number to reach (the bar is full there), and the least
  // that still counts as enough.
  const SKELETON: { key: keyof Tally; label: string; goal: number; min: number }[] = [
    { key: "ramp", label: ta.skeleton.ramp, goal: 10, min: 9 },
    { key: "draw", label: ta.skeleton.draw, goal: 10, min: 9 },
    { key: "removal", label: ta.skeleton.removal, goal: 8, min: 8 },
    { key: "board_wipe", label: ta.skeleton.board_wipe, goal: 3, min: 2 },
    { key: "lands", label: ta.skeleton.lands, goal: 36, min: 35 },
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
    if (s.in_boxes) return { text: ta.inABox, kind: "box" };
    if (s.in_decks.length) return { text: ta.inDeck(s.in_decks[0]), kind: "deck" };
    if (s.owned) return { text: ta.owned, kind: "box" };
    return { text: ta.notOwned, kind: "none" };
  }
  async function add(s: Suggestion) {
    adding = s.oracle_id;
    try {
      await addToDeckList(deckId, s.oracle_id!);
      s.in_deck = true;
      if (sug?.tally) sug.tally.cards++;
      void changed();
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
      void changed();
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

{#if showAll && sug}
  <DeckBuildScreen {deckId} {name} {identity} {slots} {bracket} first={sug} {onchange} onclose={() => ((showAll = false), loadSuggestions(), void changed())} />
{/if}

<!-- ---------- Skeleton ---------- -->
{#if sug?.tally}
  {@const tl = sug.tally}
  <section class="card glass">
    <h3>{ta.skeletonTitle} <small class="muted">{ta.nCards(tl.cards)}</small></h3>
    {#if sug.roles_known}
      {#each SKELETON as k (k.key)}
        <div class="bar" class:low={tl[k.key] < k.min}>
          <span>{k.label}</span>
          <b>{tl[k.key]} / {k.goal}</b>
          <span class="track"><span style:width="{Math.min(100, (100 * tl[k.key]) / k.goal)}%"></span></span>
        </div>
      {/each}
      <p class="sub">{ta.rolesNote}</p>
    {:else}
      <p class="sub">{ta.rolesMissing}</p>
      <button class="pill act" disabled={rolesBusy} onclick={getRoles}>{rolesBusy ? ta.downloading : ta.downloadNow}</button>
    {/if}
  </section>
{/if}

<!-- ---------- Swaps ---------- -->
{#if swapList.length}
  <section class="card glass">
    <h3>{ta.swaps} <small class="muted">{ta.inYourBoxes}</small></h3>
    <p class="muted small">{ta.swapsNote((sug?.num_decks ?? 0).toLocaleString(locale), pageName)}</p>
    {#each swapList.slice(0, swapsShown) as w (w.in.oracle_id)}
      <div class="swap">
        <div class="pair">
        <button class="swap-card" onclick={() => ((detail = w.out.oracle_id), (detailList = swapIds))}>
          <img src={cardImage(w.out.scryfall_id, "art_crop")} alt="" loading="lazy" />
          <span><span class="nm">{cn(w.out.name, w.out.oracle_id)}</span><small class="muted">{w.out.inclusion == null ? ta.notOnEdhrec : ta.pctDecks(Math.round(w.out.inclusion))}</small></span>
        </button>
        <button class="swap-card" onclick={() => ((detail = w.in.oracle_id), (detailList = swapIds))}>
          <ArrowRight size={16} class="arrow" />
          {#if w.in.scryfall_id}<img src={cardImage(w.in.scryfall_id, "art_crop")} alt="" loading="lazy" />{/if}
          <span><span class="nm">{cn(w.in.name, w.in.oracle_id)}</span><small class="good">{ta.pctDecks(Math.round(w.in.inclusion))}</small></span>
        </button>
        </div>
        <button class="pill" disabled={swapBusy} onclick={() => swap(w.out.oracle_id, w.in.oracle_id)}>{ta.swap}</button>
      </div>
    {/each}
    {#if swapMessage}<p class="error small">{swapMessage}</p>{/if}
    {#if swapList.length > swapsShown}
      <button class="link" onclick={() => (swapsShown = swapList.length)}>{ta.showMore(swapList.length - swapsShown)}</button>
    {/if}
  </section>
{/if}

<!-- ---------- EDHREC ---------- -->
<section class="card glass">
  <h3>
    {ta.suggestions}
    {#if sug}
      <label class="pill sel">
        <select bind:value={role} aria-label={ta.role}>
          <option value="">{ta.anyRole}</option>
          {#each Object.entries(ta.roles) as [k, v] (k)}<option value={k}>{v}</option>{/each}
        </select>
      </label>
    {/if}
  </h3>
  {#if sugError}
    <p class="error">{sugError}</p>
  {:else if !sug}
    <p class="sub">{ta.asking}</p>
  {:else}
    <p class="sub">{ta.fromEdhrec(sug.num_decks.toLocaleString(locale), pageName)}</p>
    {#if themeMissing}<p class="sub">{ta.noThemePage(themeName(theme))}</p>{/if}
    {#each top as s (s.oracle_id)}
      {@const p = place(s)}
      <div class="sug">
        <button class="sug-main" onclick={() => ((detail = s.oracle_id), (detailList = top.map((x) => x.oracle_id).filter((o): o is string => !!o)))}>
          {#if s.scryfall_id}<img src={cardImage(s.scryfall_id, "art_crop")} alt="" loading="lazy" />{:else}<span class="noimg"></span>{/if}
          <span class="sug-text"><span>{cn(s.name, s.oracle_id)}</span><small class="muted">{ta.inPct(Math.round(s.inclusion))}</small></span>
        </button>
        <span class="where {p.kind}">{p.text}</span>
        <button class="round plus" disabled={adding === s.oracle_id || s.in_deck} onclick={() => add(s)} aria-label={ta.addName(cn(s.name, s.oracle_id))}>
          {#if s.in_deck}<Check size={18} />{:else}<Plus size={18} />{/if}
        </button>
      </div>
    {:else}
      <p class="sub">{ta.nothingLeft(!!role)}</p>
    {/each}
    <p class="links"><button class="link" onclick={() => (showAll = true)}>{ta.showAll}</button> · <button class="link" onclick={() => openUrl(sug!.url)}>{ta.openEdhrec}</button></p>
  {/if}
</section>

<!-- ---------- Combos ---------- -->
<section class="card glass">
  <h3>{ta.combos} <small class="muted">Commander Spellbook</small></h3>
  {#if comboError}
    <p class="error">{ta.spellbookDown(comboError)}</p>
  {:else if !combos}
    <p class="sub">{ta.lookingCombos}</p>
  {:else}
    <h4>{ta.inThisDeck(combos.included.length)}</h4>
    {#each combos.included as c (c.id)}
      {@render combo(c)}
    {:else}
      <p class="sub">{ta.noCombo}</p>
    {/each}
    {#if combos.almost.length}
      <h4>{ta.oneAway(combos.almost.length)}</h4>
      {#each combos.almost.slice(0, open.__more ? undefined : 6) as c (c.id)}
        {@render combo(c)}
      {/each}
      {#if combos.almost.length > 6 && !open.__more}
        <button class="link" onclick={() => (open.__more = true)}>{ta.showAllN(combos.almost.length)}</button>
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
          <span>{c.cards.map(cnText).join(" + ")}{c.produces.length ? `: ${c.produces.slice(0, 2).join(", ").toLowerCase()}` : ""}</span>
          {#if tag(c)}<small class="muted">{tag(c)}</small>{/if}
        </span>
      </button>
      <button class="ext" onclick={() => openUrl(c.url)} aria-label={ta.openSpellbook}><ExternalLink size={18} /></button>
    </div>
    {#each c.missing as m (m)}
      {@const o = owned(m)}
      <p class="missing">
        {ta.missing}
        {#if o?.oracle_id}
          {@const id = o.oracle_id}
          <button class="piece" onclick={() => ((detail = id), (detailList = missingIds))}>{m}</button>
        {:else}<strong>{m}</strong>{/if}
        {#if o?.owned}<span class="have">{o.in_boxes ? ta.inBoxes(o.in_boxes) : ta.otherDeck}</span>{:else}<span class="not">{ta.notOwnedParen}</span>{/if}
      </p>
    {/each}
    {#if open[c.id]}
      {#if c.prerequisites}<p class="pre"><em>{ta.needs}</em> {c.prerequisites}</p>{/if}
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
          ? { label: ta.inTheDeck, done: true, run: () => {} }
          : { label: adding === o ? ta.adding : ta.addToDeck, run: () => addPiece(o) };
      }
      if (!s) return null;
      return s.in_deck
        ? { label: ta.inTheDeck, done: true, run: () => {} }
        : { label: adding === o ? ta.adding : ta.addToDeck, run: () => add(s) };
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
    border-radius: calc(6px * var(--rs));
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
    color: var(--good);
  }
  .small {
    font-size: 13px;
  }
  .card {
    border-radius: calc(20px * var(--rp));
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
    border-radius: calc(7px * var(--rs));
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
    border-radius: var(--r-pill);
    border: 1px solid currentColor;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .where.box {
    color: var(--st-box);
  }
  .where.deck {
    color: var(--st-other);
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
