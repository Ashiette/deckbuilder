<script lang="ts">
  // Build tab: start a new deck from a commander you own, with the cards you have.
  // 1. Pick a commander (and a partner or background if it allows one).
  // 2. Pick cards from EDHREC's suggestions or from everything you own in its colours,
  //    watching the tally against a usual skeleton.
  // 3. Create the deck: only the list is recorded; the deck then shows where each card is,
  //    and "Pull everything from boxes" fills it.
  import { onMount, untrack } from "svelte";
  import { scrollBox, tabActive } from "$lib/tabs";
  import { backable } from "$lib/back";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import {
    buildSuggestions,
    canPair,
    cardImage,
    commanderCandidates,
    createPlannedDeck,
    keep,
    openUrl,
    ownedInIdentity,
    searchCards,
    cardMarket,
    remember,
    SKELETON,
    type Candidate,
    type Suggestion,
    type Suggestions,
    type Tally,
  } from "$lib/api";
  import SuggestionList from "$lib/SuggestionList.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import Sheet from "$lib/Sheet.svelte";
  import { euros } from "$lib/euros";
  import { landCount } from "$lib/lands";
  import SearchIcon from "@lucide/svelte/icons/search";

  type Draft = { commanders: Candidate[]; picked: Suggestion[]; name: string; basics: Record<string, number> };
  const EMPTY: Draft = { commanders: [], picked: [], name: "", basics: {} };

  let draft = $state<Draft>(remember("buildDraft", EMPTY));
  $effect(() => keep("buildDraft", $state.snapshot(draft)));

  let candidates = $state<Candidate[]>([]);
  let search = $state("");
  let partnerFor = $state<Candidate[] | null>(null); // candidates that can pair with the first commander
  let source = $state<"edhrec" | "owned" | "search">("edhrec");
  // Search: every card in the commander's colours (Scryfall), most played first.
  let query = $state("");
  let found = $state<Suggestion[] | null>(null);
  let searching = $state(false);
  async function runSearch() {
    const q = query.trim();
    if (!q) return;
    source = "search";
    searching = true;
    error = "";
    try {
      found = await searchCards(q, identity);
    } catch (e) {
      error = String(e);
    } finally {
      searching = false;
    }
  }
  let sug = $state<Suggestions | null>(null);
  let owned = $state<Suggestion[] | null>(null);
  let error = $state("");
  let message = $state("");
  let busy = $state(false);
  let detail = $state<string | null>(null);
  let detailList = $state<string[]>([]);
  const printingFor = (o: string) => [...(sug?.cards ?? []), ...(owned ?? []), ...(found ?? [])].find((c) => c.oracle_id === o)?.scryfall_id ?? null;
  let showPicked = $state(false);

  // The card-type bar under the tally: jumps to a type, and follows the one on screen.
  let types = $state<string[]>([]);
  let current = $state("");
  let stickyEl: HTMLElement | undefined = $state();
  // Looked for inside this screen only: a deck's Build sub-tab has the same sections in another tab.
  let root: HTMLElement | undefined = $state();
  const heading = (t: string) => [...(root?.querySelectorAll<HTMLElement>("[data-section]") ?? [])].find((h) => h.dataset.section === t);
  function jump(t: string) {
    const h = heading(t);
    if (!h || !stickyEl) return;
    const box = scrollBox(root);
    const top = h.getBoundingClientRect().top + box.scrollTop - stickyEl.getBoundingClientRect().bottom - 6;
    box.scrollTo({ top, behavior: "smooth" });
  }
  // The section bar follows the page's scrolling (its tab's page scrolls, not the window).
  $effect(() => {
    if (!root) return;
    const box = scrollBox(root);
    const target = box === document.scrollingElement ? window : box;
    target.addEventListener("scroll", follow, { passive: true });
    return () => target.removeEventListener("scroll", follow);
  });
  function follow() {
    if (!stickyEl) return;
    const line = stickyEl.getBoundingClientRect().bottom + 20;
    let on = types[0] ?? "";
    for (const t of types) if ((heading(t)?.getBoundingClientRect().top ?? Infinity) < line) on = t;
    if (on !== current) {
      current = on;
      root?.querySelector<HTMLElement>(`.types [data-type="${CSS.escape(on)}"]`)?.scrollIntoView({ block: "nearest", inline: "center" });
    }
  }

  onMount(async () => {
    try {
      candidates = await commanderCandidates();
    } catch (e) {
      error = String(e);
    }
    if (draft.commanders.length) loadCards();
  });

  const identity = $derived(
    "WUBRG"
      .split("")
      .filter((c) => draft.commanders.some((k) => k.color_identity.includes(c)))
      .join(""),
  );
  const shownCandidates = $derived(
    candidates.filter((c) => !search.trim() || c.name.toLowerCase().includes(search.trim().toLowerCase())),
  );

  async function loadCards() {
    sug = null;
    owned = null;
    found = null;
    if (source === "search") source = "edhrec";
    error = "";
    const ids = draft.commanders.map((c) => c.oracle_id);
    ownedInIdentity(identity)
      .then((o) => (owned = o))
      .catch((e) => (error = String(e)));
    try {
      sug = await buildSuggestions(ids);
    } catch (e) {
      error = `EDHREC: ${e}`;
      source = "owned";
    }
  }

  async function choose(c: Candidate) {
    draft.commanders = [c];
    draft.picked = draft.picked.filter((p) => p.oracle_id !== c.oracle_id);
    if (!draft.name) draft.name = c.name.split(",")[0].split(" // ")[0];
    partnerFor = null;
    resetBasics();
    await loadCards();
  }

  async function findPartners() {
    const first = draft.commanders[0];
    busy = true;
    const out: Candidate[] = [];
    for (const c of candidates) {
      if (c.oracle_id !== first.oracle_id && (await canPair(first.scryfall_id, c.scryfall_id).catch(() => false))) out.push(c);
    }
    partnerFor = out;
    busy = false;
  }

  async function addPartner(c: Candidate) {
    draft.commanders = [draft.commanders[0], c];
    partnerFor = null;
    resetBasics();
    await loadCards();
  }

  // Back to the list of commanders (‹, or Android's back gesture). Cards already picked are lost,
  // so that asks first.
  let leaving = $state(false);
  const goBack = () => (draft.picked.length ? (leaving = true) : startOver());
  const active = tabActive();
  $effect(() => {
    if (!active() || !draft.commanders.length) return;
    return untrack(() => backable(() => goBack()));
  });

  function startOver() {
    leaving = false;
    draft = { ...EMPTY, basics: {} };
    sug = null;
    owned = null;
    partnerFor = null;
    message = "";
  }

  const isPicked = (s: Suggestion) => draft.picked.some((p) => p.oracle_id === s.oracle_id);
  function togglePick(s: Suggestion) {
    if (isPicked(s)) draft.picked = draft.picked.filter((p) => p.oracle_id !== s.oracle_id);
    else draft.picked = [...draft.picked, { ...s }];
  }

  // ---------- Basic lands and the tally ----------
  const BASIC: Record<string, string> = { W: "Plains", U: "Island", B: "Swamp", R: "Mountain", G: "Forest" };
  const basicNames = $derived(identity ? identity.split("").map((c) => BASIC[c]) : ["Wastes"]);
  const basicCount = $derived(Object.values(draft.basics).reduce((n, q) => n + (q || 0), 0));
  const total = $derived(draft.commanders.length + draft.picked.length + basicCount);
  // What the picks you don't own would cost (cheapest printings).
  // Every pick's ownership and price as of now (a pick stores what was true when it was picked, and
  // picks made before prices existed have none).
  let market = $state<Record<string, { owned: number; price_eur: number | null }>>({});
  const pickedIds = $derived(draft.picked.map((p) => p.oracle_id).filter((o): o is string => !!o).join(","));
  $effect(() => {
    const ids = pickedIds ? pickedIds.split(",") : [];
    cardMarket(ids)
      .then((rows) => (market = Object.fromEntries(rows.map((r) => [r.oracle_id, r]))))
      .catch(() => {});
  });
  const now = (p: Suggestion) => (p.oracle_id && market[p.oracle_id]) || { owned: p.owned, price_eur: p.price_eur ?? null };
  const toBuy = $derived(draft.picked.filter((p) => now(p).owned === 0));
  const toBuyEur = $derived(toBuy.reduce((n, p) => n + (now(p).price_eur ?? 0), 0));

  // Lands the curve asks for (Frank Karsten's rule, lands.ts), from the spells picked so far.
  const landAdvice = $derived(
    landCount(
      draft.picked
        .filter((p) => !/\bLand\b/.test(front(p.type_line)))
        .map((p) => ({ cmc: p.cmc, ramp: p.roles.includes("ramp"), draw: p.roles.includes("draw") })),
    ),
  );

  // Saving with no basic land chosen yet: start from the count the curve asks for.
  $effect(() => {
    if (showPicked && untrack(() => basicCount) === 0) untrack(() => resetBasics("lands"));
  });

  /** Basic lands split evenly between the deck's colours: none, enough to reach the land count the
   *  curve asks for, or enough to fill the deck to 100 cards. */
  function resetBasics(fill: "none" | "lands" | "deck" = "none") {
    const names = identity ? identity.split("").map((c) => BASIC[c]) : ["Wastes"];
    const pickedLands = draft.picked.filter((p) => /\bLand\b/.test(front(p.type_line))).length;
    const room =
      fill === "deck"
        ? Math.max(0, 100 - draft.commanders.length - draft.picked.length)
        : fill === "lands"
          ? Math.max(0, landAdvice.lands - pickedLands)
          : 0;
    const b: Record<string, number> = {};
    names.forEach((n, i) => (b[n] = Math.floor(room / names.length) + (i < room % names.length ? 1 : 0)));
    draft.basics = b;
  }

  const front = (t: string) => t.split(" // ")[0];
  const tally = $derived.by<Tally>(() => {
    const t: Tally = { cards: total, lands: basicCount, ramp: 0, draw: 0, removal: 0, board_wipe: 0 };
    for (const p of draft.picked) {
      if (/\bLand\b/.test(front(p.type_line))) {
        t.lands++;
        continue;
      }
      if (p.roles.includes("ramp")) t.ramp++;
      if (p.roles.includes("draw")) t.draw++;
      if (p.roles.includes("board-wipe")) t.board_wipe++;
      else if (p.roles.includes("removal")) t.removal++;
    }
    return t;
  });

  async function create() {
    busy = true;
    message = "";
    try {
      await createPlannedDeck(
        draft.name,
        draft.commanders.map((c) => c.oracle_id),
        draft.picked.map((p) => p.oracle_id!),
        Object.entries(draft.basics).filter(([, q]) => q > 0),
      );
      message = `Deck “${draft.name}” created with ${total} cards. Open it in the Decks tab: each card shows where it is, and “Pull everything from boxes” fills it.`;
      const keepMsg = message;
      startOver();
      showPicked = false;
      message = keepMsg;
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }

  const pips = (ci: string) => (ci ? ci.toLowerCase().split("") : ["c"]);
</script>



<div class="build-root" bind:this={root}>
{#if error}<p class="error">{error}</p>{/if}
{#if message}<p class="message">{message}</p>{/if}

{#if !draft.commanders.length}
  <!-- ---------- Step 1: the commander ---------- -->
  <h2>Pick a commander you own</h2>
  <input class="search" placeholder="Search…" bind:value={search} />
  <p class="hint">{shownCandidates.length} card{shownCandidates.length === 1 ? "" : "s"} in your collection can lead a deck.</p>
  <div class="grid">
    {#each shownCandidates as c (c.oracle_id)}
      <button class="cand" onclick={() => choose(c)}>
        <img src={cardImage(c.scryfall_id)} alt={c.name} loading="lazy" />
        <span class="pips">{#each pips(c.color_identity) as p}<i class="ms ms-{p} ms-cost"></i>{/each}</span>
        <small>{c.leads.length ? `Leads ${c.leads.join(", ")}` : c.in_boxes ? "In a box" : "In a deck"}</small>
      </button>
    {/each}
  </div>
{:else}
  <!-- ---------- Step 2: the cards ---------- -->
  <div class="head">
    <button class="round back" onclick={goBack} aria-label="Back to the commanders"><ChevronLeft size={20} /></button>
    {#each draft.commanders as c (c.oracle_id)}
      <figure>
        <img src={cardImage(c.scryfall_id, "art_crop")} alt="" />
        <figcaption>{c.name}</figcaption>
      </figure>
    {/each}
    <div class="headacts">
      <span class="pips">{#each pips(identity) as p}<i class="ms ms-{p} ms-cost ms-shadow"></i>{/each}</span>
      {#if draft.commanders.length === 1}
        <button disabled={busy} onclick={findPartners}>Add a partner or background…</button>
      {/if}
    </div>
  </div>
  {#if partnerFor}
    <div class="partners">
      {#if partnerFor.length}
        <p>Can lead together with {draft.commanders[0].name}:</p>
        <div class="grid">
          {#each partnerFor as c (c.oracle_id)}
            <button class="cand" onclick={() => addPartner(c)}><img src={cardImage(c.scryfall_id)} alt={c.name} /></button>
          {/each}
        </div>
      {:else}
        <p class="hint">No card you own can lead together with {draft.commanders[0].name}.</p>
      {/if}
      <button class="link" onclick={() => (partnerFor = null)}>Close</button>
    </div>
  {/if}

  <section class="sticky" bind:this={stickyEl}>
    <div class="tally">
      <div><strong>{tally.cards}</strong><span>Cards</span><small>100</small></div>
      {#each SKELETON as k}
        <div class:low={tally[k.key] < k.min}>
          <strong>{tally[k.key]}</strong><span>{k.label}</span><small>{k.target}</small>
        </div>
      {/each}
    </div>
    {#if types.length > 1}
      <nav class="types" aria-label="Card types">
        {#each types as t (t)}
          <button class="pill" class:on={current === t} data-type={t} onclick={() => jump(t)}>{t}</button>
        {/each}
      </nav>
    {/if}
  </section>

  <!-- Always in reach: the picks so far and saving the deck. -->
  <div class="savebar glass">
    <span>
      <strong>{total} cards</strong>
      <small class="muted">{draft.picked.length} picked{#if toBuy.length}&nbsp;· {toBuy.length} to buy ≈ {euros(toBuyEur)}{/if}</small>
    </span>
    <button class="primary" onclick={() => (showPicked = true)}>Save the deck ›</button>
  </div>

  {#if showPicked}
    <Sheet label="Save the deck" onclose={() => (showPicked = false)} width={600}>
    <section class="finish">
      <h3>Save the deck</h3>
      <ul class="picked">
        {#each draft.picked as p (p.oracle_id)}
          <li>
            <span>{p.name}</span>
            <small>{now(p).owned ? (p.in_boxes ? "in a box" : p.in_decks.length ? `in ${p.in_decks.join(", ")}` : "owned") : `to buy${now(p).price_eur != null ? ` · ${euros(now(p).price_eur)}` : ""}`}</small>
            <button class="link" onclick={() => togglePick(p)}>Remove</button>
          </li>
        {:else}
          <li class="hint">No card picked yet.</li>
        {/each}
      </ul>
      <h4>Basic lands</h4>
      <div class="basics">
        {#each basicNames as b}
          <label>{b} <input type="number" min="0" max="99" bind:value={draft.basics[b]} /></label>
        {/each}
        <button onclick={() => resetBasics("lands")}>Lands to {landAdvice.lands}</button>
        <button onclick={() => resetBasics("deck")}>Fill to 100</button>
      </div>
      <p class="hint">
        {#if landAdvice.fromCurve}
          {landAdvice.lands} lands for an average mana value of {landAdvice.avg}{landAdvice.cheap ? ` and ${landAdvice.cheap} cheap ramp or draw spells` : ""} (Frank Karsten's rule for Commander).
        {:else}
          36 lands until at least 15 spells are picked; then the count follows their mana values.
        {/if}
      </p>
      <label class="name">Deck name <input bind:value={draft.name} /></label>
      <button class="primary" disabled={busy || !draft.name.trim()} onclick={create}>Create the deck ({total} cards)</button>
      <p class="hint">Only the list is recorded: no card moves until you pull it from its box.</p>
    </section>
    </Sheet>
  {/if}

  <form class="search glass" onsubmit={(e) => (e.preventDefault(), runSearch())}>
    <SearchIcon size={18} />
    <input type="search" bind:value={query} placeholder="Search every card in these colours (Scryfall)" enterkeyhint="search" />
    {#if query}<button type="submit" class="pill">Search</button>{/if}
  </form>
  <nav class="sub">
    <button class:on={source === "edhrec"} onclick={() => (source = "edhrec")}>EDHREC</button>
    <button class:on={source === "owned"} onclick={() => (source = "owned")}>All I own</button>
    {#if found}<button class:on={source === "search"} onclick={() => (source = "search")}>Search results</button>{/if}
  </nav>
  {#if source === "edhrec"}
    {#if sug}
      <p class="hint">
        From {sug.num_decks.toLocaleString()} decks. <button class="link" onclick={() => openUrl(sug!.url)}>Open on EDHREC</button>
        {#if !sug.roles_known}<br />Roles (ramp, draw…) appear once the weekly Scryfall lists are downloaded (Stats or Build sub-tab of a deck).{/if}
      </p>
      <SuggestionList cards={sug.cards} actionLabel="Pick" doneText="picked" onaction={togglePick} picked={isPicked} pickedLabel="Picked" unpick bind:sectionNames={types} onopen={(s, o) => ((detail = s.oracle_id), (detailList = o))} />
    {:else if !error}
      <p class="hint">Asking EDHREC…</p>
    {/if}
  {:else if source === "search"}
    {#if searching}
      <p class="hint">Searching Scryfall…</p>
    {:else if found?.length}
      <p class="hint">Most played first. Scryfall's search words work too (t:creature, o:draw, mv&lt;=2…).</p>
      <SuggestionList cards={found} actionLabel="Pick" doneText="picked" onaction={togglePick} picked={isPicked} pickedLabel="Picked" unpick bind:sectionNames={types} onopen={(s, o) => ((detail = s.oracle_id), (detailList = o))} />
    {:else if found}
      <p class="hint">No card in these colours matches “{query}”.</p>
    {/if}
  {:else if owned}
    <SuggestionList cards={owned} actionLabel="Pick" doneText="picked" onaction={togglePick} picked={isPicked} pickedLabel="Picked" unpick bind:sectionNames={types} onopen={(s, o) => ((detail = s.oracle_id), (detailList = o))} />
  {:else}
    <p class="hint">Loading your cards…</p>
  {/if}
  <div class="under-savebar"></div>
{/if}

{#if leaving}
  <Sheet label="Leave this deck?" onclose={() => (leaving = false)}>
    <h3>Back to the commanders?</h3>
    <p class="muted">The {draft.picked.length} card{draft.picked.length === 1 ? "" : "s"} picked for {draft.commanders.map((c) => c.name).join(" + ")} will be lost.</p>
    <div class="leave">
      <button onclick={() => (leaving = false)}>Keep building</button>
      <button class="primary" onclick={startOver}>Start over</button>
    </div>
  </Sheet>
{/if}

{#if detail}
  <CardDetailView
    oracleId={detail}
    scryfallId={printingFor(detail)}
    list={detailList}
    {printingFor}
    action={(o) => {
      const s = [...(sug?.cards ?? []), ...(owned ?? []), ...(found ?? [])].find((c) => c.oracle_id === o);
      return s ? { label: isPicked(s) ? "Picked ✓ · tap to unpick" : "Pick", done: isPicked(s), run: () => togglePick(s) } : null;
    }}
    onclose={() => (detail = null)}
  />
{/if}
</div>

<style>
  .build-root {
    display: contents;
  }
  .savebar {
    position: fixed;
    z-index: 19;
    left: 14px;
    right: 14px;
    bottom: calc(92px + env(safe-area-inset-bottom));
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 8px 8px 18px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--bg2) 92%, var(--bg));
  }
  :global(.wide) .savebar {
    left: auto;
    right: 24px;
    bottom: 24px;
    width: 360px;
  }
  .savebar span {
    display: flex;
    flex-direction: column;
  }
  .savebar small {
    font-size: 12px;
  }
  .savebar .primary {
    border-radius: 999px;
    padding: 10px 18px;
  }
  .types {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
    padding: 8px 0 2px;
  }
  .types .pill {
    flex: none;
    cursor: pointer;
    white-space: nowrap;
  }
  .types .pill.on {
    background: color-mix(in srgb, var(--a1) 22%, transparent);
    border-color: color-mix(in srgb, var(--a1) 60%, transparent);
    color: var(--text);
  }
  .under-savebar {
    height: 70px;
  }
  .finish h3 {
    margin: 0 0 10px;
  }
  h2 {
    font-size: 1.1rem;
  }
  .search,
  .name input,
  .basics input {
    background: var(--surface);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 0.3rem;
    padding: 0.35rem;
  }
  .search {
    width: 100%;
    box-sizing: border-box;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(6.5rem, 1fr));
    gap: 0.5rem;
    margin: 0.5rem 0;
  }
  .cand {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.15rem;
    padding: 0;
    background: none;
    border: none;
    color: inherit;
    cursor: pointer;
  }
  .cand img {
    width: 100%;
    border-radius: 5px;
  }
  .cand small {
    font-size: 0.7rem;
    opacity: 0.7;
    text-align: center;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    align-items: flex-end;
  }
  figure {
    margin: 0;
    width: 9rem;
  }
  figure img {
    width: 100%;
    border-radius: 0.4rem;
  }
  figcaption {
    font-size: 0.85rem;
  }
  .back {
    align-self: flex-start;
  }
  .leave {
    display: flex;
    gap: 10px;
    justify-content: flex-end;
    margin-top: 12px;
  }
  .headacts {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    align-items: flex-start;
  }
  .partners {
    border: 1px solid var(--line);
    border-radius: 0.4rem;
    padding: 0.5rem;
    margin: 0.5rem 0;
  }
  .sticky {
    position: sticky;
    /* Under the phone's app bar (the PC's bar does not stick). */
    top: calc(62px + env(safe-area-inset-top));
    z-index: 5;
    background: var(--bg);
    padding: 0.4rem 0;
  }
  .tally {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 0.25rem;
  }
  .tally div {
    display: flex;
    flex-direction: column;
    align-items: center;
    border: 1px solid var(--line);
    border-radius: 0.35rem;
    padding: 0.2rem;
    font-size: 0.7rem;
    text-align: center;
  }
  .tally strong {
    font-size: 1.05rem;
  }
  .tally .low strong {
    color: var(--a1);
  }
  .tally small {
    opacity: 0.6;
  }
  .finish {
    border: 1px solid var(--line);
    border-radius: 0.4rem;
    padding: 0.5rem;
    margin-bottom: 0.6rem;
  }
  .picked {
    list-style: none;
    padding: 0;
    margin: 0;
    max-height: 16rem;
    overflow-y: auto;
  }
  .picked li {
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
    padding: 0.15rem 0;
  }
  .picked span {
    flex: 1;
  }
  .picked small {
    opacity: 0.7;
  }
  .basics {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  .basics input {
    width: 3.5rem;
  }
  .name {
    display: block;
    margin: 0.6rem 0;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 12px 0 4px;
    padding: 4px 6px 4px 14px;
    border-radius: 999px;
    color: var(--muted);
  }
  .search input {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    outline: none;
    color: var(--text);
    font: inherit;
    padding: 8px 0;
  }
  .sub {
    display: flex;
    gap: 0.25rem;
    margin: 0.6rem 0;
  }
  .sub button {
    flex: 1;
    background: none;
    border: 1px solid var(--line);
    color: inherit;
    padding: 0.4rem;
    border-radius: 0.3rem;
    cursor: pointer;
  }
  .sub button.on {
    background: var(--line);
    font-weight: 600;
  }
  button {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 0.3rem;
    padding: 0.3rem 0.5rem;
    cursor: pointer;
  }
  button.primary {
    border-color: var(--a1);
  }
  .link {
    background: none;
    border: none;
    color: var(--info);
    padding: 0;
  }
  .hint {
    opacity: 0.75;
    font-size: 0.85rem;
  }
  .message {
    color: var(--win);
  }
  .error {
    color: var(--danger);
  }
</style>
