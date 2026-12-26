<script lang="ts">
  // One deck (rounds 11, 13-15): a header (back, name, colours, bracket, ⋯), the commander's big art with
  // the deck's pills (cards, missing, record › its game history), pinned sub-tabs, then the sub-tab.
  // Scrolled (or on another sub-tab), the header turns into a slim bar with a thumbnail.
  import Radar from "@lucide/svelte/icons/radar";
  import { aimAt } from "$lib/recon.svelte";
  import { figures, findings, points, pressing, type Finding } from "$lib/recon";
  import { findingText, fromSlot, NO_FACTS } from "$lib/recontext";
  import { cn } from "$lib/cardnames.svelte";
  import { onDataChanged } from "$lib/undo.svelte";
  import { t } from "$lib/i18n";
  const tk = t.deck;
  import { onMount, tick, untrack } from "svelte";
  import { BACK, backable } from "$lib/back";
  import Arrows from "$lib/own/Arrows.svelte";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import Plus from "@lucide/svelte/icons/plus";
  import Package from "@lucide/svelte/icons/package";
  import Trophy from "@lucide/svelte/icons/trophy";
  import {
    cardFacts,
    addMissingToProxies,
    addMissingToWishlist,
    addZombieCopies,
    cardImage,
    deckView,
    games as loadGames,
    isRatadrabikDeck,
    keep,
    proxyLang,
    pullFromBoxes,
    remember,
    type DeckView,
    type Game,
  } from "$lib/api";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import Sheet from "$lib/Sheet.svelte";
  import ReadyCheck from "$lib/ReadyCheck.svelte";
  import GatherSheet from "$lib/GatherSheet.svelte";
  import DeckCards from "$lib/DeckCards.svelte";
  import { Picker } from "$lib/picker.svelte";
  import ListChecks from "@lucide/svelte/icons/list-checks";
  import DeckStatsView from "$lib/DeckStatsView.svelte";
  import DeckInfoView from "$lib/DeckInfoView.svelte";
  import DeckBuildView from "$lib/DeckBuildView.svelte";
  import DeckImportView from "$lib/DeckImportView.svelte";
  import AddCardSheet from "$lib/AddCardSheet.svelte";
  import WhereSheet, { type WhereCard } from "$lib/WhereSheet.svelte";
  import DeckColours from "$lib/DeckColours.svelte";
  import { pager, slide } from "$lib/pager";
  import { SvelteSet } from "svelte/reactivity";
  import { scrollBox, tabActive } from "$lib/tabs";
  import { own } from "$lib/own/own.svelte";
  import { byKind } from "$lib/own/tools";
  import Rows from "@lucide/svelte/icons/rows-3";
  import { showCommander, theme } from "$lib/theme.svelte";
  import { moon, readiness } from "$lib/moon";
  import { screen } from "$lib/size.svelte";
  import DeckCardPane from "$lib/DeckCardPane.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import type { SlotView } from "$lib/api";
  import ListIcon from "@lucide/svelte/icons/list";
  import ChartColumn from "@lucide/svelte/icons/chart-column";
  import InfoIcon from "@lucide/svelte/icons/info";
  import Swords from "@lucide/svelte/icons/swords";
  import Hammer from "@lucide/svelte/icons/hammer";

  const SUBS = ["cards", "stats", "info", "play", "build"] as const;
  type Sub = (typeof SUBS)[number];
  const SUB_LABEL = tk.subs as Record<Sub, string>;
  const SUB_ICON = { cards: ListIcon, stats: ChartColumn, info: InfoIcon, play: Swords, build: Hammer };

  let {
    deckId,
    onback,
    wide = false,
    under,
  }: {
    deckId: number;
    /** `swiped`: the deck was already dragged away (no transition). */
    onback: (swiped?: boolean) => void;
    wide?: boolean;
    /** What a swipe to the right shows underneath while it takes the deck away (the deck list). */
    under?: () => HTMLElement | null;
  } = $props();
  // Only while the Decks tab is the one showing (tabs stay open in the background, lib/tabs.ts).
  const active = tabActive();
  // Back gesture: back to all decks (a deck's game history, when open, closes first).
  $effect(() => {
    if (!active()) return;
    return untrack(() =>
      backable(() => {
        if (history) {
          history = false;
          load();
          return true;
        }
        onback();
      }, BACK.screen),
    );
  });

  let deck = $state<DeckView | null>(null);
  // Two panes (tablet, phone sideways, PC; round 37): the left pane shows the commander, or the card
  // tapped in the list (with the list's order, for its next / previous).
  const panes = $derived(screen.panes);
  const short = $derived(screen.size === "short");
  // PC (round 23): three columns: the commander (left, with the sub-tab icons), the list, and the
  // clicked card on the right (the commander until a card is clicked).
  const pc = $derived(screen.size === "pc");
  let focusId = $state<number | null>(null);
  let focusOrder = $state<SlotView[]>([]);
  let fullDetail = $state<string | null>(null);
  const focusSlot = $derived(focusId === null ? null : (deck?.slots.find((x) => x.slot_id === focusId) ?? null));
  // PC: the right pane shows the list's first card (after the commander) until a card is clicked.
  const firstCard = $derived(focusOrder.find((x) => x.board !== "commander") ?? focusOrder[0] ?? null);
  const rightSlot = $derived(focusSlot ?? (pc ? firstCard : null));
  const shownId = $derived(pc ? (rightSlot?.slot_id ?? null) : focusId);
  const focusAt = $derived(focusOrder.findIndex((x) => x.slot_id === shownId));
  const canFocus = (dir: 1 | -1) => focusAt >= 0 && focusAt + dir >= 0 && focusAt + dir < focusOrder.length;
  const stepFocus = (dir: 1 | -1) => {
    if (!canFocus(dir)) return;
    focusId = focusOrder[focusAt + dir].slot_id;
    // The row follows in the list.
    tick().then(() => deckEl?.querySelector(`[data-slot="${focusId}"]`)?.scrollIntoView({ block: "nearest", behavior: "smooth" }));
  };
  // PC and tablet keyboards: ← and → show the previous and next card (on the Cards sub-tab, when
  // nothing else has the keys: a text field, an open sheet or dialog).
  function arrows(e: KeyboardEvent) {
    if (!panes || !active() || sub !== "cards" || e.altKey || e.ctrlKey || e.metaKey) return;
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    const t = e.target instanceof Element ? e.target : null;
    if (t?.closest("input, textarea, select, [contenteditable]") || document.querySelector("[role=dialog], .overlay")) return;
    e.preventDefault();
    if (!focusSlot && !pc) {
      // Tablet with the commander showing: → shows the first card.
      if (e.key === "ArrowRight" && firstCard) focusId = firstCard.slot_id;
      return;
    }
    stepFocus(e.key === "ArrowRight" ? 1 : -1);
  }
  let error = $state("");
  // Remembered, so the deck reopens on the same sub-tab (also after the app reloads).
  let sub = $state<Sub>(remember("deckSub", "cards"));
  let onlyNotHere = $state(remember("onlyNotHere", false));
  // Several cards chosen at once (mark as owned, wishlist, proxies, remove); stops on another deck or sub-tab.
  const picker = new Picker<number>();
  $effect(() => {
    void deckId;
    void sub;
    untrack(() => picker.stop());
  });
  let busy = $state(false);
  let importing = $state(false);
  // "+ Add card", then "Where is it?".
  let addingCards = $state(false);
  // "N missing ›": what to do with the cards found nowhere.
  let missingSheet = $state(false);
  let whereCards = $state<WhereCard[] | null>(null);
  let more = $state(false);
  let readyCheck = $state(false);
  // The full-screen Playmat: "carry" goes on with the saved game, "new" deals a new one.
  let mat = $state<"carry" | "new" | null>(null);
  /** The saved Playmat game, read again whenever the Play page shows or the Playmat closes. */
  function matSaved(_again: boolean): { turn: number; life: number } | null {
    const s = remember<{ game: { turn: number; life: number; kept: boolean } } | null>(`game.${deckId}`, null);
    return s && (s.game.kept || s.game.turn > 1) ? { turn: s.game.turn, life: s.game.life } : null;
  }
  let history = $state(false);
  let colours = $state(false);
  let message = $state("");
  let deckGames = $state<Game[]>([]);
  // Bumped after each change to the deck, so Stats and Info reload.
  let version = $state(0);
  // The big art is off screen: the header shows the slim bar.
  let scrolled = $state(false);
  let panel: HTMLElement | undefined = $state();

  // The deck's commander colours the app while the deck is open (phase 13).
  $effect(() => {
    if (!active()) return;
    showCommander(deck?.commanders[0]?.scryfall_id ?? null, deck?.accent ?? null);
    return () => showCommander(null);
  });
  // The phone's app bar makes way for the deck's own header (see +page.svelte).
  $effect(() => {
    document.body.classList.add("in-deck");
    return () => document.body.classList.remove("in-deck");
  });
  $effect(() => {
    if (!panel) return;
    const io = new IntersectionObserver(([e]) => (scrolled = !e.isIntersecting), { rootMargin: "-70px 0px 0px 0px" });
    io.observe(panel);
    return () => io.disconnect();
  });

  async function load() {
    try {
      deck = await deckView(deckId);
      error = "";
      version++;
    } catch (e) {
      error = String(e);
    }
    loadGames()
      .then((g) => (deckGames = g.filter((x) => x.deck_id === deckId)))
      .catch(() => {});
  }

  // What Recon finds first (a role short, too few lands…), as buttons over the cards; they open it in Stats.
  let gaps = $state.raw<Finding[]>([]);
  $effect(() => {
    const d = deck;
    if (!d) return;
    let on = true;
    const slots = d.slots.filter((s) => s.board !== "maybe");
    cardFacts(deckId, slots.map((s) => s.oracle_id))
      .then((all) => {
        if (!on) return;
        const facts = new Map(all.map((f) => [f.oracle_id, f]));
        const p = points(slots.map((s) => fromSlot(s, facts.get(s.oracle_id) ?? NO_FACTS, null)));
        gaps = pressing(findings(figures(p, d.color_identity, false), d.target, all.some((f) => f.roles.length)), p.length);
      })
      .catch(() => {});
    return () => void (on = false);
  });
  /** A card read on the radar: the pane beside shows it. */
  const readCard = (oracle: string) => {
    const s = panes && deck?.slots.find((x) => x.oracle_id === oracle);
    if (s) focusId = s.slot_id;
  };
  $effect(() => keep("onlyNotHere", onlyNotHere));
  $effect(() => keep("deckSub", sub));

  // Counts for the pills (maybeboard left out).
  // A design of its own shows the deck its way (lib/own); the plain list is one tap away, and does the rest.
  let asList = $state<boolean>(remember("own.cardList", false));
  $effect(() => keep("own.cardList", asList));
  const ownable = $derived(short ? null : own.set);
  const mine = $derived(asList || (ownable?.ring && (picker.on || onlyNotHere)) ? null : ownable);
  // Beside a design's own list the pane shows the card tapped, and the arrows follow the rows as they are drawn.
  $effect(() => {
    if (mine && panes && active()) own.slot = shownId;
    return () => void (own.slot = null);
  });
  const usual = $derived.by(() => {
    const s = deck?.slots ?? [];
    return [...s.filter((x) => x.board === "commander"), ...byKind(s.filter((x) => x.board !== "commander")).flatMap((k) => k.slots)];
  });
  $effect(() => {
    if (mine?.ring && panes) focusOrder = usual;
  });
  function openOwn(s: SlotView) {
    const all = deck!.slots;
    const drawn = [...(deckEl?.querySelectorAll<HTMLElement>(".own [data-slot]") ?? [])].flatMap((e) => all.find((x) => x.slot_id === Number(e.dataset.slot)) ?? []);
    focusOrder = drawn.some((x) => x.slot_id === s.slot_id) ? drawn : usual;
    if (panes) focusId = s.slot_id;
    else ((own.slot = null), (fullDetail = s.oracle_id));
  }
  const toggleList = () => {
    if (mine) return void (asList = true);
    asList = false;
    if (ownable?.ring) ((onlyNotHere = false), picker.stop());
  };
  // Swiped to another card in the details: the design's drawing goes to it too.
  const shownInDetails = (o: string) => mine && !panes && (own.slot = focusOrder.find((x) => x.oracle_id === o)?.slot_id ?? null);
  const results = $derived([...deckGames].sort((a, b) => b.played_at - a.played_at).map((g) => g.result));
  const counts = $derived.by(() => {
    const c = { cards: 0, here: 0, proxy: 0, in_box: 0, other_deck: 0, missing: 0 };
    for (const s of deck?.slots ?? []) {
      if (s.board === "maybe") continue;
      c.cards += s.qty;
      c.here += Math.min(s.here + s.proxies, s.qty);
      const short = s.qty - s.here - s.proxies;
      c.proxy += Math.min(s.proxies, s.qty - Math.min(s.here, s.qty));
      if (short > 0 && s.status !== "here" && s.status !== "proxy") c[s.status] += short;
    }
    return c;
  });
  const record = $derived.by(() => {
    const wins = deckGames.filter((g) => g.result === "win").length;
    const losses = deckGames.filter((g) => g.result === "loss").length;
    return { games: deckGames.length, wins, losses, rate: deckGames.length ? Math.round((100 * wins) / deckGames.length) : 0 };
  });
  const bracket = $derived(deck?.bracket ?? null);
  // Cards short here with a real copy waiting in a box (proxies count as short: the real card replaces them).
  const pullable = $derived(deck?.slots.filter((s) => s.board !== "maybe" && s.here < s.qty && s.elsewhere.some((e) => e.kind === "box")).length ?? 0);
  const slim = $derived(!panes && (sub !== "cards" || scrolled));

  let ratadrabik = $state(false);
  $effect(() => {
    void deckId;
    isRatadrabikDeck(deckId)
      .then((r) => (ratadrabik = r))
      .catch(() => (ratadrabik = false));
  });

  const one = (n: number) => tk.cards(n);
  async function run(what: () => Promise<string>, reload = false) {
    busy = true;
    message = "";
    more = false;
    try {
      message = await what();
      if (reload) await load();
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }
  const missingToProxies = () =>
    run(async () => {
      const n = await addMissingToProxies(deckId, proxyLang());
      return n ? tk.addedProxies(one(n)) : tk.noMissing;
    });
  const missingToWishlist = () =>
    run(async () => {
      const n = await addMissingToWishlist(deckId);
      return n ? tk.addedWishlist(one(n)) : tk.noMissingWished;
    });
  const zombies = () =>
    run(async () => {
      const n = await addZombieCopies(deckId);
      return n ? tk.zombies(n) : tk.noLegends;
    });
  // "Gather from boxes": the box-by-box checklist.
  let gathering = $state(false);
  const pullAll = () =>
    run(async () => {
      const r = await pullFromBoxes(deckId);
      return r.moved
        ? `${tk.pulled(one(r.moved))}${r.proxies_removed ? ` ${tk.proxiesOut(r.proxies_removed)}` : ""}`
        : tk.nothingToPull;
    }, true);

  // Sub-tabs opened so far (and the neighbours of the current one, for a swipe to show).
  // The card list always: the side panes follow its order, whichever sub-tab the deck opens on.
  const seenSubs = new SvelteSet<Sub>(["cards"]);
  $effect(() => {
    const i = SUBS.indexOf(sub);
    seenSubs.add(sub);
    const t = setTimeout(() => [SUBS[i - 1], SUBS[i + 1]].forEach((x) => x && seenSubs.add(x)), 400);
    return () => clearTimeout(t);
  });
  let subEl: HTMLElement | undefined = $state();
  let deckEl: HTMLElement | undefined = $state();
  // The bar's highlight: the current sub-tab, or in between while a swipe moves.
  let at = $state(0);
  // The highlight sits under the real tab: tabs are as wide as their label (« Construire » is wider
  // than « Infos »), so their places are measured, and a swipe slides between two of them.
  // PC: the list passes under the row of sub-tabs, which then needs a ground of its own.
  let stuck = $state(false);
  $effect(() => {
    if (!pc || !deckEl) return;
    const box = scrollBox(deckEl), target = box === document.documentElement ? window : box;
    const look = () => (stuck = box.scrollTop > 6);
    look();
    target.addEventListener("scroll", look, { passive: true });
    return () => target.removeEventListener("scroll", look);
  });
  let chipsEl: HTMLElement | undefined = $state();
  let subBtns: HTMLButtonElement[] = $state([]);
  let subBox = $state<{ left: number; width: number }[]>([]);
  function measureSubs() {
    subBox = subBtns.filter(Boolean).map((b) => ({ left: b.offsetLeft, width: b.offsetWidth }));
  }
  $effect(() => {
    const list = subBtns.filter(Boolean);
    if (!list.length) return;
    measureSubs();
    const ro = new ResizeObserver(measureSubs);
    for (const b of list) ro.observe(b);
    return () => ro.disconnect();
  });
  const glide = $derived.by(() => {
    if (!subBox.length) return null;
    const i = Math.max(0, Math.min(subBox.length - 1, Math.floor(at)));
    const j = Math.min(subBox.length - 1, i + 1);
    const f = Math.max(0, Math.min(1, at - i));
    const a = subBox[i], b = subBox[j];
    return { left: a.left + (b.left - a.left) * f, width: a.width + (b.width - a.width) * f };
  });
  let dragging = $state(false);
  $effect(() => {
    at = SUBS.indexOf(sub);
    dragging = false;
  });
  let subSliding = false;
  /** A tap on a sub-tab: the same slide as a swipe. */
  function goSub(s: Sub) {
    if (s === sub || subSliding || !subEl) return tab(s);
    seenSubs.add(s);
    subSliding = true;
    at = SUBS.indexOf(s);
    tick().then(() => slide(subEl!, SUBS.indexOf(sub), SUBS.indexOf(s), () => ((subSliding = false), tab(s))));
  }
  function tab(s: Sub) {
    sub = s;
    // A new sub-tab starts at the top.
    if (scrolled) scrollBox(panel).scrollTo({ top: 0 });
  }

  onMount(load);
  // Undo changed the data: show it again.
  onMount(() => onDataChanged(load));
</script>

<svelte:window onkeydown={arrows} />

{#snippet hero(deck: DeckView)}
  {@const title = deck.commanders.length ? deck.commanders.map((c) => cn(c.name, c.oracle_id)).join(" + ") : deck.name}
  <section class="hero" style:--moon={theme.design === "phases" ? moon(readiness({ ...counts, planned: !counts.here })) : undefined} class:glass={!pc} class:in-pane={panes} class:pc bind:this={panel}>
          <div class="art" class:pair={deck.commanders.length > 1} class:none={!deck.commanders.length}>
            {#each deck.commanders as c, i (c.oracle_id)}
              <img src={cardImage(c.scryfall_id, "art_crop")} alt={cn(c.name, c.oracle_id)} style:view-transition-name={i === 0 ? "deck-art" : undefined} />
            {/each}
          </div>
          <div class="hero-text">
            {#if pc}
              {#if deck.commanders.length && deck.name !== deck.commanders[0]?.name}<span class="deck-name">{deck.name}</span>{/if}
              <div class="name-row">
                {#if bracket !== null}<Hex n={bracket} size={46} name="deck-hex" />{/if}
                <h2 style:view-transition-name={deck.commanders.length ? undefined : "deck-name"}>
                  {title}
                </h2>
              </div>
              <small class="pips-art">
                <span style:view-transition-name="deck-pips"><Pips identity={deck.color_identity} size={16} /></span>
                {#if deck.commanders.length}· {tk.art(deck.commanders.map((c) => c.artist ?? tk.unknown).join(" · "))}{:else}· {tk.noCommander}{/if}
              </small>
            {:else}
            <h2>{title}</h2>
            <small>{deck.commanders.length ? tk.art(deck.commanders.map((c) => c.artist ?? tk.unknown).join(" · ")) : tk.noCommander}</small>
            {/if}
            <div class="pills">
              <span class="pill">{tk.nCards(counts.cards)}</span>
              {#if counts.missing}<button class="pill bad" onclick={() => (missingSheet = true)}>{tk.missing(counts.missing)}</button>{/if}
              {#if counts.in_box}<span class="pill box">{tk.inBox(counts.in_box)}</span>{/if}
              {#if counts.other_deck}<span class="pill deckp">{tk.inOtherDecks(counts.other_deck)}</span>{/if}
              {#if counts.proxy}<span class="pill proxy">{tk.proxies(counts.proxy)}</span>{/if}
              <button class="pill record" onclick={() => (history = true)}>
                <Trophy size={14} />
                {record.games ? tk.record(record.wins, record.losses, record.rate) : tk.noGame} ›
              </button>
            </div>
          </div>
        </section>
{/snippet}

{#snippet subBar(icons: boolean)}
      <nav class="subs glass" style:--n={SUBS.length} style:--at={at}>
        <span class="glider" class:dragging class:measured={!!glide} style:--gl={glide ? `${glide.left}px` : undefined} style:--gw={glide ? `${glide.width}px` : undefined} aria-hidden="true"></span>
        {#each SUBS as s, i (s)}
          {@const Icon = SUB_ICON[s]}
          <button bind:this={subBtns[i]} class:on={sub === s} aria-current={icons && sub === s ? "page" : undefined} onclick={() => goSub(s)}>{#if icons}<Icon size={17} />{/if}{SUB_LABEL[s]}</button>
        {/each}
      </nav>
{/snippet}

{#snippet subIcons()}
  <nav class="subs-bottom glass">
    {#each SUBS as s (s)}
      {@const Icon = SUB_ICON[s]}
      <button class:on={sub === s} onclick={() => goSub(s)}><span class="ic"><Icon size={20} /></span>{SUB_LABEL[s]}</button>
    {/each}
  </nav>
{/snippet}

<!-- PC: the actions are in the row above already. -->
{#snippet none()}{/snippet}
{#snippet chips()}
  <div class="chips" bind:this={chipsEl}>
    {#each gaps as f (f.key + ("role" in f ? f.role : ""))}
      <button class="pill gap" onclick={() => (aimAt(deckId, f), goSub("stats"))} title={findingText(f)[1]}><Radar size={15} /> {f.key === "lands" ? t.recon.landsGap(f.n, f.want) : findingText(f)[0]} ›</button>
    {/each}
    <button class="pill" onclick={() => ((addingCards = true), (message = ""))}><Plus size={15} /> {tk.addCard}</button>
    <button class="pill" class:on={picker.on} aria-pressed={picker.on} onclick={() => (picker.on ? picker.stop() : picker.start())}
      ><ListChecks size={15} /> {tk.select}</button
    >
    <button class="pill" class:on={onlyNotHere} aria-pressed={onlyNotHere} onclick={() => (onlyNotHere = !onlyNotHere)}>{tk.onlyNotHere}</button>
    {#if ownable}<button class="pill" class:on={!mine} aria-pressed={!mine} onclick={toggleList}><Rows size={15} /> {t.own.asList}</button>{/if}
    {#if pullable}<button class="pill" disabled={busy} onclick={() => (gathering = true)}><Package size={15} /> {tk.gather(pullable)}</button>{/if}
    {#if counts.missing}<button class="pill bad" disabled={busy} onclick={() => (missingSheet = true)}>{tk.missingMore(counts.missing)}</button>{/if}
  </div>
{/snippet}

{#snippet cardList(only: ((s: SlotView) => boolean) | null)}
  {#if deck}
    <DeckCards
      {deck}
      {picker}
      {onlyNotHere}
      {only}
      onchange={load}
      notify={(m) => (message = m)}
      focused={panes ? shownId : null}
      onfocus={panes ? (sl, order) => ((focusId = sl.slot_id), (focusOrder = order)) : undefined}
      onorder={(o) => (focusOrder = o)}
    />
  {/if}
{/snippet}

{#if history}
  {#await import("$lib/GameHistory.svelte") then { default: GameHistory }}<GameHistory {wide} deck={deckId} onback={() => ((history = false), load())} />{/await}
{:else}
  <div class="deck" class:panes class:pc bind:this={deckEl}>
    {#if panes}
      <!-- Two panes (round 37): the commander, or the card tapped in the list; it stays in place. -->
      <!-- A swipe to the right on it goes back to the deck list, like on the list's first sub-tab. -->
      <aside
        class="side"
        data-noswipe
        use:pager={{
          index: 0,
          count: 1,
          onchange: () => {},
          back: { el: () => deckEl ?? null, under: () => under?.() ?? null, done: () => onback(true) },
        }}
      >
        {#if focusSlot && !pc}
          <DeckCardPane
            slot={focusSlot}
            onclose={() => (focusId = null)}
            ondetails={(o) => (fullDetail = o)}
            can={canFocus}
            step={stepFocus}
            vertical={screen.size === "middle"}
            neighbours={[focusOrder[focusAt - 1], focusOrder[focusAt + 1]].filter((x): x is SlotView => !!x)}
          />
        {:else if deck}
          {@render hero(deck)}
        {/if}
      </aside>
    {/if}
    <div class="main">
    {#if pc}
      <!-- PC: "‹ All decks", the sub-tabs and ⋯ stay at the top of the list; its actions in a row under them. -->
      <header class="pc-row" class:stuck>
        <button class="back" onclick={() => onback()} title={tk.allDecks} aria-label={tk.allDecks}><ChevronLeft size={20} /></button>
        {#if deck && !error}{@render subBar(true)}{:else}<span class="spacer"></span>{/if}
        <button class="round" onclick={() => (more = true)} aria-label={tk.more}><Ellipsis size={20} /></button>
      </header>
      {#if deck && sub === "cards"}<div class="pc-chips">{@render chips()}<Arrows el={chipsEl} /></div>{/if}
    {:else}
    <header class="head" class:slim>
      <button class="round" onclick={() => onback()} aria-label={tk.allDecks}><ChevronLeft size={20} /></button>
      {#if deck}
        {#if slim && deck.commanders[0]}<img class="thumb" src={cardImage(deck.commanders[0].scryfall_id, "art_crop")} alt="" />{/if}
        <span class="title">
          <strong style:view-transition-name="deck-name">{deck.name}</strong>
          {#if slim}
            <small class="muted">{tk.nCards(counts.cards)}{record.games ? ` · ${record.wins}–${record.losses}` : ""}</small>
          {:else}
            <span class="pips-wrap" style:view-transition-name="deck-pips"><Pips identity={deck.color_identity} size={15} /></span>
          {/if}
        </span>
        {#if bracket !== null}<Hex n={bracket} size={36} name="deck-hex" />{/if}
      {/if}
      {#if short && deck}
        <!-- Phone sideways: the sub-tabs as icons in the header. -->
        <nav class="icon-subs">
          {#each SUBS as s (s)}
            {@const Icon = SUB_ICON[s]}
            <button class:on={sub === s} onclick={() => goSub(s)} aria-label={SUB_LABEL[s]} title={SUB_LABEL[s]}><Icon size={20} /></button>
          {/each}
        </nav>
      {/if}
      <button class="round" onclick={() => (more = true)} aria-label={tk.more}><Ellipsis size={20} /></button>
    </header>
    {/if}

    {#if error}
      <p class="error">{error}</p>
    {:else if !deck}
      <p class="muted">{t.common.loading}</p>
    {:else}
      <!-- One bar for every sub-tab, staying in place; its highlight glides to the tab (and follows a swipe). -->
      {#if !panes}{@render subBar(false)}{/if}

      <!-- The sub-tabs' contents side by side, following the finger (lib/pager.ts); each keeps its state once opened. -->
      <div
        class="subpages"
        bind:this={subEl}
        use:pager={{
          index: SUBS.indexOf(sub),
          count: SUBS.length,
          onchange: (i) => tab(SUBS[i]),
          onmove: (p) => ((dragging = Math.abs(p - Math.round(p)) > 0.001), (at = p)),
          back: { el: () => deckEl ?? null, under: () => under?.() ?? null, done: () => onback(true) },
        }}
      >
        {#each SUBS as ps, i (ps)}
          <div class="subpage" class:on={sub === ps} data-page={i}>
            {#if seenSubs.has(ps)}
              {#if ps === "cards" && deck.commanders.length && !panes && !mine}
                {@render hero(deck)}
              {/if}
              {#if sub === ps}{#if message}<button class="message glass" onclick={() => (message = "")}>{message}</button>{/if}{/if}
              {#if ps === "stats"}
                <DeckStatsView {deckId} {version} shown={sub === "stats" && active()} onread={readCard} onchange={load} />
              {:else if ps === "info"}
                <DeckInfoView {deckId} {version} onchange={load} oncolours={() => (colours = true)} />
              {:else if ps === "play"}
                {@const away = counts.in_box + counts.other_deck + counts.missing}
                <button class="ready glass" class:ok={!away} onclick={() => (readyCheck = true)}>
                  {#if away}<strong>{tk.notInDeck(away)}</strong> · {tk.checkBefore}{:else}{tk.allHere}{/if}
                </button>
                {@const saved = matSaved(sub === "play" || mat !== null)}
                <div class="matlaunch glass">
                  {#if deck.commanders[0]}<img src={cardImage(deck.commanders[0].scryfall_id, "art_crop")} alt="" />{/if}
                  <div class="mlt">
                    <strong>{tk.playmat}</strong>
                    <span>{tk.playmatText}</span>
                    {#if saved}<span class="muted">{tk.inProgress(saved.turn, saved.life)}</span>{/if}
                  </div>
                  <div class="mlb">
                    {#if saved}
                      <button class="primary" onclick={() => (mat = "carry")}>{tk.carryOn(saved.turn)}</button>
                      <button onclick={() => (mat = "new")}>{tk.newGame}</button>
                    {:else}
                      <button class="primary" onclick={() => (mat = "new")}>{tk.play}</button>
                    {/if}
                  </div>
                </div>
              {:else if ps === "build"}
                <DeckBuildView {deckId} name={deck.name} identity={deck.color_identity} onchange={load} slots={deck.slots} theme={deck.theme} aim={deck.target} bracket={deck.bracket} />
              {:else if mine}
                <mine.Deck
                  {deck}
                  {counts}
                  {record}
                  results={results}
                  {pullable}
                  open={openOwn}
                  gather={() => (gathering = true)}
                  history={() => (history = true)}
                  tools={pc ? none : chips}
                  cards={cardList}
                  onlyAway={onlyNotHere}
                  setAway={(on) => (onlyNotHere = on)}
                />
              {:else}
                {#if !pc}{@render chips()}{/if}
                {@render cardList(null)}
              {/if}
            {/if}
          </div>
        {/each}
      </div>
      {#if panes && !short && !pc}
        <!-- Tablet: the sub-tabs as icons under the list (PC: at the top of the list). -->
        {@render subIcons()}
      {/if}
    {/if}
    </div>
    {#if pc}
      <!-- PC: the clicked card (the commander until one is clicked), its art coming in from the right. -->
      <aside class="side right">
        {#if rightSlot}
          <DeckCardPane
            slot={rightSlot}
            bleed
            closable={!!focusSlot}
            onclose={() => (focusId = null)}
            ondetails={(o) => (fullDetail = o)}
            can={canFocus}
            step={stepFocus}
            neighbours={[focusOrder[focusAt - 1], focusOrder[focusAt + 1]].filter((x): x is SlotView => !!x)}
          />
        {/if}
      </aside>
    {/if}
  </div>
{/if}

{#if missingSheet && deck}
  <Sheet label={tk.missingCards} onclose={() => (missingSheet = false)}>
    <h3 class="sheet-title">{tk.missingFrom(counts.missing, deck.name)}</h3>
    <p class="muted msheet-note">{tk.missingNote}</p>
    <div class="menu">
      <button disabled={busy} onclick={() => ((missingSheet = false), missingToWishlist())}>{tk.themWishlist}</button>
      <button disabled={busy} onclick={() => ((missingSheet = false), missingToProxies())}>{tk.themProxies}</button>
      <button onclick={() => ((missingSheet = false), (onlyNotHere = true))}>{tk.onlyNotHereLong}</button>
    </div>
  </Sheet>
{/if}

{#if more && deck}
  <Sheet label={tk.actions} onclose={() => (more = false)}>
    <div class="menu">
      <button onclick={() => ((readyCheck = true), (more = false))}>{tk.ready}</button>
      <button onclick={() => ((importing = true), (more = false))}>{tk.importInto}</button>
      <button disabled={busy || !pullable} onclick={pullAll}>{tk.pullAll(pullable)}</button>
      <button disabled={busy || !counts.missing} onclick={missingToWishlist}>{tk.missingWishlist}</button>
      <button disabled={busy || !counts.missing} onclick={missingToProxies}>{tk.missingProxies}</button>
      {#if ratadrabik}<button disabled={busy} onclick={zombies}>{tk.zombieCopies}</button>{/if}
      <button onclick={() => ((colours = true), (more = false))}>{tk.colours}</button>
      <button onclick={() => ((history = true), (more = false))}>{tk.games}</button>
    </div>
  </Sheet>
{/if}

{#if fullDetail}
  <CardDetailView page="decks" oracleId={fullDetail} list={focusOrder.map((x) => x.oracle_id)} onclose={() => (fullDetail = null)} onshow={shownInDetails} onchange={load} />
{/if}

<!-- Screens used now and then load the first time they open (a lighter start). -->
{#if mat}{#await import("$lib/PlaymatView.svelte") then { default: PlaymatView }}<PlaymatView {deckId} fresh={mat === "new"} onclose={() => (mat = null)} />{/await}{/if}
{#if readyCheck}
  <ReadyCheck {deckId} onclose={() => (readyCheck = false)} onchange={load} />
{/if}
{#if gathering}
  <GatherSheet {deckId} onclose={() => (gathering = false)} onchange={load} />
{/if}

{#if colours && deck}
  <DeckColours
    {deck}
    record={record.games ? tk.record(record.wins, record.losses, record.rate) : tk.noGame}
    onclose={(saved) => ((colours = false), saved && load())}
  />
{/if}

{#if importing && deck}
  <DeckImportView deckId={deck.id} onclose={(done) => ((importing = false), done && ((message = done.message), load()))} />
{/if}

{#if addingCards && deck}
  <AddCardSheet {deck} onclose={() => (addingCards = false)} onnext={(cards) => ((addingCards = false), (whereCards = cards))} />
{/if}

{#if whereCards && deck}
  <WhereSheet
    {deck}
    cards={whereCards}
    onclose={() => (whereCards = null)}
    ondone={(m) => ((message = m), (whereCards = null), load())}
  />
{/if}

<style>
  /* Sub-tabs stacked in one place: only the current one (and its neighbour during a swipe) is laid out. */
  /* Sub-tabs' contents: the current one in the flow, the others laid out but invisible on top of it
     (so a swipe shows them at once), clipped to the current one's height. */
  .subpages {
    position: relative;
    overflow: clip;
  }
  .subpage {
    min-width: 0;
  }
  .subpage:not(.on) {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    visibility: hidden;
  }
  .subpage:global(.peek) {
    visibility: visible;
  }
  .pips-wrap {
    display: inline-flex;
    width: fit-content;
  }
  .deck {
    max-width: 760px;
    margin: 0 auto;
    --head: 62px;
  }
  /* Phone: the deck covers the whole screen with the app's background, so that while a swipe drags it
     away (back to the deck list) the list shows only beside it, not through its glass. */
  :global(.app:not(.wide)) .deck {
    margin: -6px -14px 0;
    padding: 6px 14px 0;
    min-height: 100vh;
    background:
      radial-gradient(120% 60% at 50% 0%, var(--bg2), var(--bg) 70%) fixed,
      var(--bg);
    box-shadow: -12px 0 30px rgba(0, 0, 0, 0.35);
  }
  .head {
    position: sticky;
    top: 0;
    z-index: 15;
    display: flex;
    align-items: center;
    gap: 10px;
    height: var(--head);
    margin: 0 -14px;
    padding: env(safe-area-inset-top) 14px 0;
    box-sizing: content-box;
    background: linear-gradient(180deg, var(--bg) 82%, transparent);
  }
  :global(.wide) .head {
    position: static;
    margin: 0;
    padding: 0 0 6px;
    background: none;
  }
  .thumb {
    width: 46px;
    height: 34px;
    object-fit: cover;
    border-radius: calc(8px * var(--rs));
  }
  .title {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .title strong {
    width: fit-content; /* the name's own width: it grows from the list row's name when the deck opens */
    max-width: 100%;
    font-size: 21px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .slim .title strong {
    font-size: 18px;
  }
  .title small {
    font-size: 13px;
  }
  .hero {
    position: relative;
    overflow: hidden;
    border-radius: calc(22px * var(--rp));
    margin-bottom: 12px;
  }
  .art {
    display: flex;
    aspect-ratio: 626 / 400;
  }
  /* PC until its three-column layout (step 4): a shorter strip. */
  :global(.wide) .art {
    aspect-ratio: auto;
    height: 300px;
  }
  .art img {
    flex: 1;
    min-width: 0;
    height: 100%;
    object-fit: cover;
  }
  .hero::after {
    content: "";
    position: absolute;
    inset: 40% 0 0;
    background: linear-gradient(180deg, transparent, color-mix(in srgb, var(--bg) 92%, transparent) 75%);
    pointer-events: none;
  }
  /* By day the art fades sooner: the dark name lies on the page's colour, whatever the picture. */
  :global(html[data-design="khonsu"][data-theme="light"]) .hero:not(.pc, .in-pane)::after {
    inset: 22% 0 0;
    background: linear-gradient(180deg, transparent, color-mix(in srgb, var(--bg) 86%, transparent) 36%, color-mix(in srgb, var(--bg) 95%, transparent) 75%);
  }
  .hero-text {
    position: absolute;
    z-index: 1;
    left: 16px;
    right: 16px;
    bottom: 14px;
  }
  .hero-text h2 {
    margin: 0;
    font-size: 23px;
    font-weight: 600;
  }
  .hero-text small {
    color: var(--muted);
    font-size: 12px;
  }
  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
  .pills .pill {
    background: color-mix(in srgb, var(--bg) 60%, transparent);
  }
  .pill.bad {
    color: var(--danger);
    border-color: color-mix(in srgb, var(--danger) 50%, transparent);
  }
  .pill.box {
    color: var(--st-box);
  }
  .pill.deckp {
    color: var(--st-other);
  }
  .pill.proxy {
    color: var(--a1);
  }
  .pills .record {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: none;
    background: var(--fill);
    color: var(--on-accent);
    cursor: pointer;
  }
  .subs {
    position: sticky;
    isolation: isolate;
    top: calc(var(--head) + env(safe-area-inset-top));
    z-index: 14;
    display: flex;
    gap: 4px;
    padding: 5px;
    border-radius: var(--r-pill);
    margin-bottom: 12px;
    background: color-mix(in srgb, var(--bg2) 88%, var(--bg));
  }
  :global(.wide) .subs {
    top: 0;
  }
  .glider {
    position: absolute;
    top: 5px;
    bottom: 5px;
    left: 5px;
    width: calc((100% - 10px - 4px * (var(--n) - 1)) / var(--n));
    border-radius: var(--r-pill);
    background: var(--fill);
    box-shadow: 0 0 14px var(--glow);
    transform: translateX(calc(var(--at) * (100% + 4px)));
    transition: transform 260ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .glider.measured {
    left: 0;
    width: var(--gw);
    transform: translateX(var(--gl));
    transition:
      transform 260ms cubic-bezier(0.2, 0.8, 0.2, 1),
      width 260ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .glider.dragging {
    transition: none;
  }
  .subs button {
    position: relative;
    flex: 1 1 auto;
    white-space: nowrap;
    border: none;
    background: none;
    border-radius: var(--r-pill);
    padding: 9px 4px;
    color: var(--muted);
  }
  .subs button.on {
    color: var(--on-accent);
    transition: color 200ms;
  }
  .chips {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    scrollbar-width: none;
    margin-bottom: 12px;
  }
  .chips .gap {
    border-color: color-mix(in srgb, var(--a1) 55%, transparent);
  }
  .chips .pill {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
    white-space: nowrap;
  }
  .chips .pill:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .chips .pill.on {
    background: color-mix(in srgb, var(--a1) 22%, transparent);
    border-color: color-mix(in srgb, var(--a1) 60%, transparent);
  }
  .message {
    display: block;
    width: 100%;
    text-align: left;
    border-radius: calc(14px * var(--rp));
    margin-bottom: 12px;
  }
  .ready {
    display: block;
    width: 100%;
    text-align: left;
    border-radius: calc(14px * var(--rp));
    margin: 0 0 12px;
    padding: 10px 14px;
    color: var(--text);
  }
  .ready strong {
    color: var(--warn);
  }
  .ready.ok {
    color: var(--muted);
  }
  .matlaunch {
    position: relative;
    overflow: hidden;
    border-radius: calc(22px * var(--rp));
    padding: 0 0 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .matlaunch img {
    width: 100%;
    height: 170px;
    object-fit: cover;
    object-position: 50% 25%;
    -webkit-mask-image: linear-gradient(180deg, #000 55%, transparent);
    mask-image: linear-gradient(180deg, #000 55%, transparent);
  }
  .mlt,
  .mlb {
    padding: 0 16px;
  }
  .mlt {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .mlt strong {
    font-size: 1.2rem;
  }
  .mlb {
    display: flex;
    gap: 8px;
  }
  .mlb .primary {
    flex: 1;
  }
  .menu {
    display: grid;
  }
  .menu button {
    background: none;
    border: none;
    text-align: left;
    padding: 13px 4px;
    font-size: 16px;
    border-radius: calc(10px * var(--rs));
  }
  .sheet-title {
    margin: 0 0 10px;
  }
  .msheet-note {
    margin: -6px 0 6px;
    font-size: 13px;
  }
  .error {
    color: var(--danger);
  }
  /* Two panes (tablet, phone sideways, PC; round 37): the side pane stays in place while the list
     scrolls; the sub-tabs as icons under the list (tablet, PC) or in the header (phone sideways). */
  .deck.panes {
    max-width: none;
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
    gap: 16px;
    align-items: start;
  }
  /* Sticks where it starts, so it does not move at all when the list scrolls. */
  .side {
    position: sticky;
    top: var(--content-top, 0px);
    height: calc(var(--page-h, calc(100dvh - var(--top-h, 0px))) - var(--bottom-h, 0px) - 40px - env(safe-area-inset-bottom));
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: none;
    border-radius: calc(20px * var(--rp));
  }
  .main {
    min-width: 0;
  }
  /* In the side pane: the art across the top, fading down into the pane; name, pills and record at
     the bottom. */
  .hero.in-pane {
    min-height: 100%;
    margin: 0;
  }
  .hero.in-pane .art {
    position: absolute;
    inset: 0 0 auto;
    height: 72%;
    aspect-ratio: auto;
    -webkit-mask-image: linear-gradient(180deg, #000 60%, transparent);
    mask-image: linear-gradient(180deg, #000 60%, transparent);
  }
  .hero.in-pane::after {
    inset: 45% 0 0;
  }
  /* Solid: the list scrolling under it must not make the labels hard to read. */
  .subs-bottom {
    background: var(--bg2);
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
    position: sticky;
    bottom: calc(12px + env(safe-area-inset-bottom));
    z-index: 10;
    display: flex;
    justify-content: space-around;
    margin-top: 14px;
    padding: 6px;
    border-radius: calc(22px * var(--rp));
  }
  .subs-bottom button {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    background: none;
    border: none;
    padding: 2px 0;
    font-size: 12px;
    color: var(--muted);
  }
  .subs-bottom .ic {
    width: 46px;
    height: 32px;
    border-radius: calc(12px * var(--rs));
    display: grid;
    place-items: center;
    transition: background 0.2s;
  }
  .subs-bottom button.on {
    color: var(--text);
  }
  .subs-bottom button.on .ic {
    background: var(--fill);
    color: var(--on-accent);
    box-shadow: 0 0 14px var(--glow);
  }
  .icon-subs {
    display: flex;
    gap: 2px;
    margin-left: auto;
  }
  .icon-subs button {
    background: none;
    border: none;
    padding: 8px;
    border-radius: calc(12px * var(--rs));
    color: var(--muted);
  }
  .icon-subs button.on {
    color: var(--soft-text);
    background: color-mix(in srgb, var(--a1) 14%, transparent);
  }
  /* No stretch at the ends of the list (Android): it would move the side pane too. */
  :global(section.page:has(.deck.panes)) {
    overscroll-behavior-y: none;
  }
  /* PC (round 23): three columns. The commander's art comes in from the window's left edge and the
     clicked card's from the right edge; both panes stay in place while the list scrolls. */
  .deck.pc {
    grid-template-columns: minmax(260px, 1fr) minmax(0, 2fr) minmax(300px, 1.15fr);
    gap: 20px;
    margin: 0 -20px;
  }
  .pc .side {
    border-radius: 0;
  }
  .pc .main {
    padding: 14px 16px 16px;
    border-radius: calc(22px * var(--rp));
    background: color-mix(in srgb, var(--bg2) 82%, transparent);
    border: 1px solid var(--edge);
    min-height: calc(var(--page-h, calc(100dvh - var(--top-h, 0px))) - 40px);
  }
  .pc-row {
    display: flex;
    align-items: center;
    gap: 10px;
    position: sticky;
    top: 0;
    z-index: 14;
    margin: -14px -16px 0;
    padding: 12px 16px;
    border-radius: calc(22px * var(--rp)) calc(22px * var(--rp)) 0 0;
  }
  .pc-row.stuck {
    /* What .main looks like, opaque. */
    background: color-mix(in srgb, var(--bg2) 82%, var(--bg));
  }
  .pc-row .subs {
    position: relative;
    top: 0;
    flex: 1;
    min-width: 0;
    margin: 0;
  }
  .pc-row .subs button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    cursor: pointer;
  }
  .pc-chips {
    position: relative;
    margin-bottom: 12px;
  }
  .pc-chips .chips {
    margin: 0;
  }
  .pc-row .spacer {
    flex: 1;
  }
  .back {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 8px;
    border-radius: var(--r-pill);
    color: var(--muted);
  }
  .hero.pc {
    min-height: 100%;
    margin: 0;
    background: none;
    border: none;
    border-radius: 0;
    box-shadow: none;
    overflow: hidden;
  }
  .hero.pc .art {
    position: absolute;
    inset: 0;
    height: auto;
    aspect-ratio: auto;
    -webkit-mask-image: linear-gradient(180deg, #000 45%, transparent 85%), linear-gradient(270deg, transparent, #000 30%);
    -webkit-mask-composite: source-in;
    mask-image: linear-gradient(180deg, #000 45%, transparent 85%), linear-gradient(270deg, transparent, #000 30%);
    mask-composite: intersect;
  }
  .hero.pc::after {
    display: none;
  }
  .hero.pc .hero-text {
    left: 20px;
    right: 8px;
    bottom: 14px;
  }
  .deck-name {
    font-size: 13px;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .name-row {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .hero.pc h2 {
    font-size: 30px;
    line-height: 1.1;
  }
  .pips-art {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
  }
  /* A deck without a commander yet (planned): the pane keeps its place, without art. */
  .art.none {
    background: radial-gradient(120% 80% at 30% 20%, color-mix(in srgb, var(--a1) 18%, transparent), transparent 70%);
  }
</style>
