<script lang="ts">
  // One deck: header, four sub-tabs, and the Cards list grouped by type.
  // Each card shows where it physically is; its status button opens the moves that apply.
  import { onMount } from "svelte";
  import {
    addMissingToProxies,
    addMissingToWishlist,
    addToWishlist,
    pullFromBoxes,
    addProxy,
    addToProxies,
    addZombieCopies,
    bringHere,
    isRatadrabikDeck,
    proxyLang,
    cardImage,
    deckView,
    keep,
    remember,
    type DeckView,
    type MoveResult,
    type SlotView,
  } from "$lib/api";
  import { TYPE_ORDER, plural, typeGroup } from "$lib/grouping";
  import ManaCost from "$lib/ManaCost.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import RemoveFromDeck from "$lib/RemoveFromDeck.svelte";
  import DeckStatsView from "$lib/DeckStatsView.svelte";
  import DeckInfoView from "$lib/DeckInfoView.svelte";
  import PlaymatView from "$lib/PlaymatView.svelte";
  import DeckBuildView from "$lib/DeckBuildView.svelte";
  import DeckImport from "$lib/DeckImport.svelte";
  import { swipe } from "$lib/swipe";
  import { showCommander } from "$lib/theme.svelte";
  const SUBS = ["cards", "stats", "info", "play", "build"] as const;
  /** False on the first or last sub-tab, so the swipe moves to the next main tab instead. */
  const stepSub = (d: number) => {
    const i = SUBS.indexOf(sub) + d;
    if (i < 0 || i >= SUBS.length) return false;
    sub = SUBS[i];
    return true;
  };

  let { deckId, onback }: { deckId: number; onback: () => void } = $props();

  let deck = $state<DeckView | null>(null);
  let error = $state("");
  // Remembered, so the deck reopens on the same sub-tab (also after the app reloads).
  let sub = $state<"cards" | "stats" | "info" | "play" | "build">(remember("deckSub", "cards"));
  let onlyNotHere = $state(remember("onlyNotHere", false));
  let actionsFor = $state<number | null>(null); // slot id whose moves are shown
  let busy = $state(false);
  let importing = $state(false); // the import panel is open
  let message = $state("");
  let detail = $state<string | null>(null);
  // Bumped after each change to the deck, so Stats and Info reload.
  let version = $state(0);

  // The deck's commander colours the app while the deck is open (phase 13).
  $effect(() => {
    showCommander(deck?.commanders[0]?.scryfall_id ?? null, deck?.accent ?? null);
    return () => showCommander(null);
  });

  async function load() {
    try {
      deck = await deckView(deckId);
      error = "";
      version++;
    } catch (e) {
      error = String(e);
    }
  }

  $effect(() => keep("onlyNotHere", onlyNotHere));
  $effect(() => keep("deckSub", sub));

  // Type sections, in deck order: commander first, lands after spells, maybeboard last.
  const SECTIONS = ["Commander", ...TYPE_ORDER.filter((t) => t !== "Other"), "Land", "Other", "Maybe"];
  const sectionOf = (s: SlotView) =>
    s.board === "commander"
      ? "Commander"
      : s.board === "maybe"
        ? "Maybe"
        : /\bLand\b/.test(s.type_line.split(" // ")[0])
          ? "Land"
          : typeGroup(s.type_line);
  const sectionLabel = (k: string) =>
    k === "Commander" ? "Commander" : k === "Maybe" ? "Maybeboard" : k === "Land" ? "Lands" : plural(k);

  const sections = $derived.by(() => {
    if (!deck) return [];
    const map = new Map<string, SlotView[]>();
    for (const s of deck.slots) {
      if (onlyNotHere && (s.status === "here" || s.board === "maybe")) continue;
      const k = sectionOf(s);
      map.set(k, [...(map.get(k) ?? []), s]);
    }
    return SECTIONS.filter((k) => map.has(k)).map((k) => {
      const cards = map.get(k)!;
      return { key: k, cards, count: cards.reduce((n, c) => n + c.qty, 0) };
    });
  });

  // Counts for the summary line (maybeboard left out).
  const counts = $derived.by(() => {
    const c = { cards: 0, here: 0, proxy: 0, in_box: 0, other_deck: 0, missing: 0 };
    for (const s of deck?.slots ?? []) {
      if (s.board === "maybe") continue;
      c.cards += s.qty;
      const short = s.qty - s.here - s.proxies;
      c.here += Math.min(s.here, s.qty);
      c.proxy += Math.min(s.proxies, s.qty - Math.min(s.here, s.qty));
      if (short > 0 && s.status !== "here" && s.status !== "proxy") c[s.status] += short;
    }
    return c;
  });

  function statusLabel(s: SlotView): string {
    switch (s.status) {
      case "here":
        return "Here";
      case "proxy":
        return s.here ? `Here · ${s.proxies} proxy` : "Proxy here";
      case "in_box":
        return `In box: ${s.elsewhere.find((e) => e.kind === "box")?.name ?? ""}`;
      case "other_deck": {
        const [first, ...rest] = s.elsewhere;
        return `In ${first?.name ?? "another deck"}${rest.length ? ` +${rest.length}` : ""}`;
      }
      case "missing":
        return "Missing";
    }
  }

  async function act(what: () => Promise<unknown>, done: string) {
    busy = true;
    message = "";
    try {
      const r = (await what()) as Partial<MoveResult> | undefined;
      const removed = r?.proxies_removed ?? 0;
      message = done;
      if (removed) message += ` ${removed} proxy taken out of the deck.`;
      if (r?.added_to_list) message += ` Added to the deck's list.`;
      actionsFor = null;
      await load();
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }

  const bring = (s: SlotView, from: number, fromName: string) =>
    act(() => bringHere(deckId, s.oracle_id, from), `${s.name}: moved here from ${fromName}.`);
  const proxy = (s: SlotView) => act(() => addProxy(deckId, s.oracle_id), `${s.name}: proxy recorded.`);

  let ratadrabik = $state(false);
  $effect(() => {
    void deckId;
    isRatadrabikDeck(deckId).then((r) => (ratadrabik = r)).catch(() => (ratadrabik = false));
  });

  async function toProxies(what: () => Promise<unknown>, done: (n: unknown) => string) {
    busy = true;
    message = "";
    try {
      message = done(await what());
      actionsFor = null;
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }
  const one = (n: number) => `${n} card${n === 1 ? "" : "s"}`;
  const missingToProxies = () =>
    toProxies(
      () => addMissingToProxies(deckId, proxyLang()),
      (n) => ((n as number) ? `${one(n as number)} added to the proxy list.` : "No missing cards."),
    );
  const zombies = () =>
    toProxies(
      () => addZombieCopies(deckId),
      (n) => ((n as number) ? `${n} Zombie cop${n === 1 ? "y" : "ies"} added to the proxy list.` : "No other legendary creatures in this deck."),
    );
  const missingToWishlist = () =>
    toProxies(
      () => addMissingToWishlist(deckId),
      (n) => ((n as number) ? `${one(n as number)} added to the wishlist.` : "No missing cards (or already wished for)."),
    );
  const slotToWishlist = (s: SlotView) =>
    toProxies(() => addToWishlist(s.oracle_id, Math.max(1, s.qty - s.here), deckId), () => `${s.name} added to the wishlist.`);
  // Cards short here with a real copy waiting in a box (proxies count as short: the real card replaces them).
  const pullable = $derived(
    deck?.slots.filter((s) => s.board !== "maybe" && s.here < s.qty && s.elsewhere.some((e) => e.kind === "box")).length ?? 0,
  );
  async function pullAll() {
    busy = true;
    message = "";
    try {
      const r = await pullFromBoxes(deckId);
      message = r.moved
        ? `${one(r.moved)} pulled from boxes.${r.proxies_removed ? ` ${r.proxies_removed} prox${r.proxies_removed === 1 ? "y" : "ies"} taken out.` : ""}`
        : "Nothing to pull: no card this deck needs is in a box.";
      await load();
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }
  const slotToProxies = (s: SlotView) =>
    toProxies(() => addToProxies("card", s.scryfall_id, 1, deckId, proxyLang()), () => `${s.name} added to the proxy list.`);

  const pips = (identity: string) => (identity ? identity.toLowerCase().split("") : ["c"]);

  onMount(load);
</script>

<div use:swipe={{ left: () => stepSub(1), right: () => stepSub(-1) }}>

<div class="top">
  <button class="back" onclick={onback}>‹ Decks</button>
  {#if deck}
    <h2>{deck.name}</h2>
    <span class="pips">{#each pips(deck.color_identity) as p}<i class="ms ms-{p} ms-cost ms-shadow"></i>{/each}</span>
  {/if}
</div>

{#if deck && deck.commanders.length && sub !== "play"}
  <div class="commanders">
    {#each deck.commanders as c, i (c.oracle_id)}
      <figure>
        <img src={cardImage(c.scryfall_id, "art_crop")} alt={c.name} style:view-transition-name={i === 0 ? "deck-art" : undefined} />
        <figcaption>{c.name}<br /><small>Art: {c.artist ?? "unknown"}</small></figcaption>
      </figure>
    {/each}
  </div>
{/if}

<nav class="sub">
  <button class:on={sub === "cards"} onclick={() => (sub = "cards")}>Cards</button>
  <button class:on={sub === "stats"} onclick={() => (sub = "stats")}>Stats</button>
  <button class:on={sub === "info"} onclick={() => (sub = "info")}>Info</button>
  <button class:on={sub === "play"} onclick={() => (sub = "play")}>Play</button>
  <button class:on={sub === "build"} onclick={() => (sub = "build")}>Build</button>
</nav>

{#if error}
  <p class="error">{error}</p>
{:else if !deck}
  <p class="hint">Loading…</p>
{:else if sub === "stats"}
  <DeckStatsView {deckId} {version} />
{:else if sub === "info"}
  <DeckInfoView {deckId} {version} />
{:else if sub === "play"}
  <PlaymatView {deckId} />
{:else if sub === "build"}
  <DeckBuildView {deckId} onchange={load} />
{:else}
  <div class="bar">
    <p class="summary">
      {counts.cards} cards · {counts.here} here{counts.proxy ? ` · ${counts.proxy} proxies` : ""}{counts.other_deck
        ? ` · ${counts.other_deck} in other decks`
        : ""}{counts.in_box ? ` · ${counts.in_box} in boxes` : ""}{counts.missing ? ` · ${counts.missing} missing` : ""}
    </p>
    <label><input type="checkbox" bind:checked={onlyNotHere} /> Only cards not here</label>
  </div>
  {#if importing}
    <div class="import">
      <div class="import-head">
        <strong>Import into {deck.name}</strong>
        <button class="close" onclick={() => (importing = false)}>Close</button>
      </div>
      <DeckImport deckId={deck.id} ondone={(m) => ((message = m), (importing = false), load())} />
    </div>
  {:else}
    <button class="import-open" onclick={() => ((importing = true), (message = ""))}>＋ Import cards into this deck…</button>
  {/if}
  <div class="bar proxies">
    <button disabled={busy || !pullable} onclick={pullAll}>Pull everything from boxes{pullable ? ` (${pullable})` : ""}</button>
    <button disabled={busy || !counts.missing} onclick={missingToProxies}>Add missing cards to the proxy list</button>
    <button disabled={busy || !counts.missing} onclick={missingToWishlist}>Add missing cards to the wishlist</button>
    {#if ratadrabik}
      <button disabled={busy} onclick={zombies}>Zombie copies of the legendary creatures</button>
    {/if}
  </div>
  {#if message}<p class="message">{message}</p>{/if}

  {#if onlyNotHere && sections.length === 0}
    <p class="hint">Every card of this deck is here.</p>
  {/if}

  {#each sections as sec (sec.key)}
    <h3>{sectionLabel(sec.key)} <span class="count">{sec.count}</span></h3>
    <ul>
      {#each sec.cards as s (s.slot_id)}
        <li>
          <div class="row">
            <button class="card" onclick={() => (detail = s.oracle_id)}>
              <img src={cardImage(s.scryfall_id)} alt="" loading="lazy" />
              <span class="qty">{s.qty > 1 ? s.qty : ""}</span>
              <span class="name">{s.name}</span>
              <ManaCost cost={s.mana_cost} />
            </button>
            <button
              class="status {s.status}"
              onclick={() => (actionsFor = actionsFor === s.slot_id ? null : s.slot_id)}
              aria-expanded={actionsFor === s.slot_id}
            >
              {statusLabel(s)}
            </button>
          </div>
          {#if actionsFor === s.slot_id}
            <div class="actions">
              {#if s.here < s.qty}
                {#each s.elsewhere as e (e.location_id)}
                  <button disabled={busy} onclick={() => bring(s, e.location_id, e.name)}>
                    {e.kind === "box" ? `Pull from box ${e.name}` : `Move here from ${e.name}`}
                    {e.qty > 1 ? ` (${e.qty} there)` : ""}
                  </button>
                {/each}
              {/if}
              {#if s.here + s.proxies < s.qty}
                <button disabled={busy} onclick={() => proxy(s)}>Mark as proxy</button>
              {/if}
              <button disabled={busy} onclick={() => slotToProxies(s)}>Add to proxy list</button>
              <button disabled={busy} onclick={() => slotToWishlist(s)}>Add to wishlist</button>
              <button onclick={() => (detail = s.oracle_id)}>Card detail…</button>
              <RemoveFromDeck
                deckId={deck.id}
                deckName={deck.name}
                oracleId={s.oracle_id}
                cardName={s.name}
                real={s.here}
                proxies={s.proxies}
                basic={/^Basic /.test(s.type_line)}
                onremoved={(m) => ((message = m), (actionsFor = null), load())}
              />
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/each}
{/if}

{#if detail}
  <CardDetailView oracleId={detail} onclose={() => (detail = null)} onchange={load} />
{/if}
</div>

<style>
  .top {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    flex-wrap: wrap;
  }
  .back {
    background: none;
    border: none;
    color: var(--a1);
    font: inherit;
    cursor: pointer;
    padding: 0.3rem 0;
  }
  h2 {
    margin: 0;
    font-size: 1.3rem;
  }
  .pips {
    display: inline-flex;
    gap: 2px;
  }
  .commanders {
    display: flex;
    gap: 0.8rem;
    flex-wrap: wrap;
    margin: 0.6rem 0;
  }
  figure {
    margin: 0;
    flex: 1 1 12rem;
    max-width: 22rem;
  }
  figure img {
    width: 100%;
    aspect-ratio: 626 / 457;
    object-fit: cover;
    border-radius: 8px;
    background: var(--surface-2);
    display: block;
  }
  figcaption {
    font-size: 0.85rem;
    padding-top: 0.2rem;
  }
  figcaption small {
    color: var(--muted);
  }
  .sub {
    display: flex;
    gap: 0.25rem;
    border-bottom: 1px solid var(--line);
    margin: 0.5rem 0;
  }
  .sub button {
    flex: 1;
    max-width: 8rem;
    background: none;
    border: none;
    border-bottom: 2px solid transparent;
    color: inherit;
    font: inherit;
    padding: 0.5rem;
    cursor: pointer;
  }
  .sub button.on {
    border-bottom-color: var(--a1);
    color: var(--a1);
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem 1rem;
    align-items: center;
    justify-content: space-between;
  }
  .bar.proxies {
    justify-content: flex-start;
    margin: 0.4rem 0 0.2rem;
  }
  .bar.proxies button {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    padding: 0.35rem 0.7rem;
    font: inherit;
    font-size: 0.9rem;
    cursor: pointer;
  }
  .bar.proxies button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .summary {
    color: var(--text-soft);
    margin: 0.3rem 0;
  }
  label {
    display: flex;
    gap: 0.3rem;
    align-items: center;
  }
  .message {
    background: #24303a;
    border-radius: 6px;
    padding: 0.4rem 0.6rem;
  }
  h3 {
    font-size: 1rem;
    margin: 1rem 0 0.2rem;
    border-bottom: 1px solid var(--line);
    padding-bottom: 0.2rem;
  }
  .count {
    color: var(--muted);
    font-weight: normal;
    font-size: 0.85em;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    border-bottom: 1px solid var(--surface);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .card {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    background: none;
    border: none;
    color: inherit;
    font: inherit;
    text-align: left;
    padding: 0.3rem 0;
    cursor: pointer;
  }
  .card img {
    width: 34px;
    height: 47px;
    border-radius: 3px;
    background: var(--surface);
    flex: none;
  }
  .qty {
    min-width: 1.2rem;
    color: var(--text-soft);
    text-align: right;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .status {
    flex: none;
    max-width: 45%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: inherit;
    font-size: 0.78rem;
    font-weight: 600;
    border: none;
    border-radius: 4px;
    padding: 0.2rem 0.5rem;
    cursor: pointer;
    color: #fff;
  }
  .status.here {
    background: #2d6a4f;
  }
  .status.proxy {
    background: #6c4fb0;
  }
  .status.in_box {
    background: #2f5d8a;
  }
  .status.other_deck {
    background: #8a5a12;
  }
  .status.missing {
    background: #8a2a2a;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    align-items: center;
    padding: 0.2rem 0 0.6rem 2.6rem;
  }
  .actions button {
    background: var(--line);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 6px;
    padding: 0.35rem 0.7rem;
    font: inherit;
    font-size: 0.85rem;
    cursor: pointer;
  }
  .actions button:disabled {
    opacity: 0.5;
  }
  .hint {
    color: var(--muted);
  }
  .error {
    color: var(--danger);
  }
  .import {
    border: 1px solid var(--line-strong);
    border-radius: 8px;
    padding: 0.75rem;
    margin: 0.5rem 0;
  }
  .import-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 0.6rem;
  }
  .import-open {
    margin: 0.4rem 0;
  }
</style>
