<script module lang="ts">
  const BRACKETS: [number, string, string][] = [
    [1, "Exhibition", "#3fa766"],
    [2, "Battlecruiser", "#3b8de0"],
    [3, "Clash", "#c9a03a"],
    [4, "High-Power", "#d9783a"],
    [5, "Unlimited", "#d24a5a"],
  ];
</script>

<script lang="ts">
  // Build tab (round 40): start a new deck from a commander you own, with the cards you have.
  // 1. Commanders you own as art tiles (colours, Not in a deck, order); a deck in progress is offered
  //    back ("Carry on"). PC: filters on the left, a preview of the chosen commander on the right.
  // 2. Picks from EDHREC (theme, bracket, budget) or from everything you own in its colours, with the
  //    tally against a usual skeleton; Picked lists them by type. Phone: the three lists side by side
  //    (swipes); tablet and PC: Picked always in a pane.
  // 3. Create the deck (a planned deck: only the list), with basic lands from the curve, the bracket
  //    aimed for, and the cards to buy put on the wishlist if wanted.
  import { onMount, tick, untrack } from "svelte";
  import { scrollBox, tabActive } from "$lib/tabs";
  import { backable } from "$lib/back";
  import { pager } from "$lib/pager";
  import { swipeAway } from "$lib/swipeaway";
  import { screen } from "$lib/size.svelte";
  import { showCommander } from "$lib/theme.svelte";
  import { offerLocalUndo } from "$lib/undo.svelte";
  import { forList, stepIn, reveal } from "$lib/listkeys";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import Plus from "@lucide/svelte/icons/plus";
  import FileText from "@lucide/svelte/icons/file-text";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import SearchIcon from "@lucide/svelte/icons/search";
  import Copy from "@lucide/svelte/icons/copy";
  import X from "@lucide/svelte/icons/x";
  import Minus from "@lucide/svelte/icons/minus";
  import ArrowUpDown from "@lucide/svelte/icons/arrow-up-down";
  import {
    addToWishlist,
    averageDecklist,
    buildSuggestions,
    canPair,
    cardDetail,
    cardImage,
    type CardDetail,
    type Face,
    cardMarket,
    checkDecklist,
    commanderCandidates,
    findCommanders,
    onlineCommander,
    partnerOptions,
    commanderPreview,
    createPlannedDeck,
    keep,
    openUrl,
    ownedInIdentity,
    remember,
    ROLE_NAMES,
    searchCards,
    setTargetBracket,
    type Candidate,
    type CommanderPreview,
    type Decklist,
    type EdhrecFilter,
    type Suggestion,
    type Suggestions,
    type Tally,
  } from "$lib/api";
  import { buildWith } from "$lib/buildwith.svelte";
  import SuggestionList from "$lib/SuggestionList.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import Sheet from "$lib/Sheet.svelte";
  import { euros } from "$lib/euros";
  import { landCount } from "$lib/lands";
  import { press } from "$lib/press";
  import { portal } from "$lib/portal";
  import { stillMotion } from "$lib/prefs.svelte";
  import RulesText from "$lib/RulesText.svelte";
  import ManaCost from "$lib/ManaCost.svelte";

  let { opendeck }: { opendeck?: (id: number) => void } = $props();

  type Draft = {
    commanders: Candidate[];
    picked: Suggestion[];
    name: string;
    basics: Record<string, number>;
    filter?: EdhrecFilter;
    /** When it was last changed (ms), for "Carry on … yesterday". */
    at?: number;
  };
  const EMPTY: Draft = { commanders: [], picked: [], name: "", basics: {} };
  const NO_FILTER = (): EdhrecFilter => ({ theme: null, bracket: remember<number | null>("buildBracket", 3), budget: null });

  let draft = $state<Draft>(remember("buildDraft", EMPTY));
  $effect(() => keep("buildDraft", $state.snapshot(draft)));
  // Step 2 is open (a draft can wait on step 1 as "Carry on").
  let building = $state<boolean>(remember("buildOpen", untrack(() => draft.commanders.length > 0)));
  $effect(() => keep("buildOpen", building));
  const filter = $derived(draft.filter ?? NO_FILTER());

  const phone = $derived(screen.size === "phone" || screen.size === "short");
  const pc = $derived(screen.size === "pc");
  const panes = $derived(!phone);

  // ---------- Step 1: the commanders ----------
  let candidates = $state<Candidate[]>([]);
  let search = $state("");
  let colours = $state<string[]>(remember("buildColours", []));
  // Boxes: only cards with a copy in a storage box (not one already used in a deck); Boxes + decks: all.
  // Shared by the commanders and the All I own list.
  let boxesOnly = $state<boolean>(remember("buildBoxesOnly", true));
  type Order = "edhrec" | "name" | "recent";
  let order = $state<Order>(remember("buildOrder", "edhrec"));
  $effect(() => keep("buildColours", colours));
  $effect(() => keep("buildBoxesOnly", boxesOnly));
  $effect(() => keep("buildOrder", order));
  const ORDERS: Record<Order, string> = { edhrec: "Most EDHREC decks", name: "Name", recent: "Recently added" };
  let showColours = $state(false);
  // Mine: commanders owned. All commanders: every card that can lead a deck (the offline list kept by
  // the weekly refresh), owned or not, to build a deck before owning its cards.
  type Scope = "mine" | "all";
  let scope = $state<Scope>(remember("buildScope", "mine"));
  $effect(() => keep("buildScope", scope));
  let online = $state<Candidate[]>([]);
  let onlineBusy = $state(false);
  $effect(() => {
    const q = search.trim();
    if (scope !== "all" || q.length < 2) return void (online = []);
    onlineBusy = true;
    const t = setTimeout(async () => {
      const list = await findCommanders(q).catch(() => []);
      if (search.trim() !== q) return;
      online = list.map(
        (o) =>
          candidates.find((c) => c.oracle_id === o.oracle_id) ?? {
            oracle_id: o.oracle_id,
            name: o.name,
            scryfall_id: o.scryfall_id,
            color_identity: o.color_identity,
            type_line: "",
            leads: [],
            in_boxes: 0,
            edhrec_rank: null,
            added_at: 0,
            not_owned: true,
          },
      );
      onlineBusy = false;
    }, 200);
    return () => clearTimeout(t);
  });
  // `owns`: its card is stored (not still a row of the offline list). `unowned`: no copy at all (also
  // once fetched: no copy has an id, so added_at stays 0).
  const owns = (c: Candidate) => !c.not_owned;
  const unowned = (c: Candidate) => !!c.not_owned || c.added_at === 0;
  const shownOnline = $derived(
    online.filter((c) => !colours.length || colours.every((k) => (k === "C" ? !c.color_identity : c.color_identity.includes(k)))),
  );
  const shownCandidates = $derived(
    candidates
      .filter((c) => !search.trim() || c.name.toLowerCase().includes(search.trim().toLowerCase()))
      .filter((c) => !colours.length || colours.every((k) => (k === "C" ? !c.color_identity : c.color_identity.includes(k))))
      .filter((c) => !boxesOnly || c.in_boxes > 0)
      .sort((a, b) =>
        order === "name"
          ? a.name.localeCompare(b.name)
          : order === "recent"
            ? b.added_at - a.added_at
            : (a.edhrec_rank ?? 1e9) - (b.edhrec_rank ?? 1e9),
      ),
  );
  const shown = $derived(scope === "all" ? shownOnline : shownCandidates);
  const whereOf = (c: Candidate) => (unowned(c) ? "Not owned" : c.leads.length ? `Leads ${c.leads.join(", ")}` : c.in_boxes ? "In a box" : "In a deck");
  // PC: the commander chosen with a click or the arrows, previewed on the right.
  let focusCand = $state<string | null>(null);
  const focused = $derived(shown.find((c) => c.oracle_id === focusCand) ?? null);
  let preview = $state<CommanderPreview | null>(null);
  let previewError = $state("");
  $effect(() => {
    const c = focused;
    preview = null;
    previewError = "";
    if (!c || !pc) return;
    const t = setTimeout(async () => {
      if (!owns(c)) {
        const d = await ensure(c);
        if (!d || focusCand !== c.oracle_id) return;
        online = online.map((x) => (x.oracle_id === d.oracle_id ? d : x));
        return;
      }
      commanderPreview([c.oracle_id])
        .then((p) => focusCand === c.oracle_id && (preview = p))
        .catch((e) => (previewError = String(e)));
    }, 250);
    return () => clearTimeout(t);
  });
  const ago = (ms?: number) => {
    if (!ms) return "";
    const d = Math.floor((Date.now() - ms) / 86_400_000);
    return d <= 0 ? "today" : d === 1 ? "yesterday" : `${d} days ago`;
  };

  onMount(async () => {
    try {
      candidates = await commanderCandidates();
    } catch (e) {
      error = String(e);
    }
    if (building && draft.commanders.length) loadCards();
    else building = false;
  });

  // "Build a deck" on a card elsewhere (Collection): start a deck with it as commander. A draft with
  // cards picked asks first, as choosing another commander here does.
  $effect(() => {
    const o = buildWith.oracle;
    if (!o) return;
    untrack(() => {
      buildWith.oracle = null;
      onlineCommander(o, "")
        .then(choose)
        .catch((e) => (error = String(e)));
    });
  });

  // ---------- Step 2 ----------
  type List = "edhrec" | "owned" | "picked" | "search";
  let found = $state<Suggestion[] | null>(null);
  let list = $state<List>("edhrec");
  const lists = $derived<List[]>([
    "edhrec",
    "owned",
    ...(phone ? (["picked"] as List[]) : []),
    ...(found ? (["search"] as List[]) : []),
  ]);
  $effect(() => {
    if (!lists.includes(list)) list = "edhrec";
  });
  const LIST_NAMES: Record<List, string> = { edhrec: "EDHREC picks", owned: "All I own", picked: "Picked", search: "Search" };

  let partnerFor = $state<Candidate[] | null>(null);
  let partnerFind = $state("");
  const partnersShown = $derived(
    (partnerFor ?? []).filter((c) => !partnerFind.trim() || c.name.toLowerCase().includes(partnerFind.trim().toLowerCase())),
  );
  let query = $state("");
  let searching = $state(false);
  let sug = $state<Suggestions | null>(null);
  let owned = $state<Suggestion[] | null>(null);
  let error = $state("");
  let message = $state("");
  let busy = $state(false);
  let detail = $state<string | null>(null);
  let detailList = $state<string[]>([]);
  let sel = $state<string | null>(null);
  let visible = $state<string[]>([]);
  let showFilters = $state(false);
  let showMenu = $state(false);
  let finishing = $state(false);
  let decklistOpen = $state(false);
  let leaving = $state<null | "drop" | { replace: Candidate }>(null);
  const everything = $derived([...(sug?.cards ?? []), ...(owned ?? []), ...(found ?? [])]);
  const printingFor = (o: string) =>
    everything.find((c) => c.oracle_id === o)?.scryfall_id ?? draft.picked.find((c) => c.oracle_id === o)?.scryfall_id ?? null;

  async function runSearch() {
    const q = query.trim();
    if (!q) return;
    searching = true;
    error = "";
    try {
      found = await searchCards(q, identity);
      list = "search";
    } catch (e) {
      error = String(e);
    } finally {
      searching = false;
    }
  }

  const identity = $derived(
    "WUBRG"
      .split("")
      .filter((c) => draft.commanders.some((k) => k.color_identity.includes(c)))
      .join(""),
  );

  // The commander's art colours the app while building (as a deck does).
  const active = tabActive();
  $effect(() => {
    if (!active() || !building) return;
    showCommander(draft.commanders[0]?.scryfall_id ?? null);
    return () => showCommander(null);
  });

  async function loadCards() {
    sug = null;
    owned = null;
    found = null;
    error = "";
    const ids = draft.commanders.map((c) => c.oracle_id);
    ownedInIdentity(identity)
      .then((o) => (owned = o))
      .catch((e) => (error = String(e)));
    await loadEdhrec();
  }
  let edhrecBusy = $state(false);
  async function loadEdhrec() {
    const ids = draft.commanders.map((c) => c.oracle_id);
    edhrecBusy = true;
    try {
      sug = await buildSuggestions(ids, filter);
      error = "";
    } catch (e) {
      error = `EDHREC: ${e}`;
      if (!sug) list = "owned";
    } finally {
      edhrecBusy = false;
    }
  }
  let themesAll = $state(false);
  const themeName = $derived(filter.theme ? (sug?.themes.find((t) => t.slug === filter.theme)?.name ?? filter.theme) : "Any theme");
  function setFilter(f: Partial<EdhrecFilter>) {
    draft.filter = { ...filter, ...f };
    if ("bracket" in f) keep("buildBracket", f.bracket ?? null);
    loadEdhrec();
  }

  // A commander not owned: its card is fetched from Scryfall and stored first (once).
  let fetching = $state<string | null>(null);
  async function ensure(c: Candidate): Promise<Candidate | null> {
    if (owns(c)) return c;
    fetching = c.oracle_id;
    try {
      return await onlineCommander(c.oracle_id, c.scryfall_id);
    } catch (e) {
      error = String(e);
      return null;
    } finally {
      fetching = null;
    }
  }
  async function choose(picked: Candidate) {
    const c = await ensure(picked);
    if (!c) return;
    if (draft.commanders.length && draft.commanders[0].oracle_id === c.oracle_id) return carryOn();
    if (draft.picked.length) return void (leaving = { replace: c });
    start(c);
  }
  function start(c: Candidate) {
    leaving = null;
    draft = { ...EMPTY, basics: {}, commanders: [c], name: c.name.split(",")[0].split(" // ")[0], filter: NO_FILTER(), at: Date.now() };
    partnerFor = null;
    list = "edhrec";
    building = true;
    loadCards();
    scrollTop();
  }
  function carryOn() {
    building = true;
    list = "edhrec";
    loadCards();
    scrollTop();
  }
  const scrollTop = () => tick().then(() => root && scrollBox(root).scrollTo({ top: 0 }));

  async function findPartners() {
    const first = draft.commanders[0];
    busy = true;
    showMenu = false;
    // Every card that can share the command zone with it, owned or not (owned first); without the
    // network, the owned ones only.
    try {
      partnerFind = "";
      partnerFor = await partnerOptions(first.oracle_id);
    } catch {
      const out: Candidate[] = [];
      for (const c of candidates) {
        if (c.oracle_id !== first.oracle_id && (await canPair(first.scryfall_id, c.scryfall_id).catch(() => false))) out.push(c);
      }
      partnerFor = out;
    }
    busy = false;
  }
  async function addPartner(c: Candidate) {
    draft.commanders = [draft.commanders[0], c];
    partnerFor = null;
    await loadCards();
  }

  // Back to the commanders (‹, Back, Esc): the picks are kept and offered back as "Carry on".
  function goBack() {
    building = false;
    detail = null;
    scrollTop();
  }
  $effect(() => {
    if (!active() || !building) return;
    return untrack(() => backable(() => goBack()));
  });
  function drop() {
    leaving = null;
    draft = { ...EMPTY, basics: {} };
    sug = null;
    owned = null;
    found = null;
    building = false;
  }

  const isPicked = (s: Suggestion) => draft.picked.some((p) => p.oracle_id === s.oracle_id);
  function togglePick(s: Suggestion) {
    draft.at = Date.now();
    if (isPicked(s)) unpick(s);
    else draft.picked = [...draft.picked, { ...s }];
  }
  function unpick(s: Suggestion) {
    const i = draft.picked.findIndex((p) => p.oracle_id === s.oracle_id);
    if (i < 0) return;
    const gone = draft.picked[i];
    draft.picked = draft.picked.filter((_, j) => j !== i);
    offerLocalUndo(`${gone.name} taken out`, () => {
      if (!isPicked(gone)) draft.picked = [...draft.picked.slice(0, i), gone, ...draft.picked.slice(i)];
    });
  }

  // ---------- The tally, what to buy, basic lands ----------
  const BASIC: Record<string, string> = { W: "Plains", U: "Island", B: "Swamp", R: "Mountain", G: "Forest" };
  const basicNames = $derived(identity ? identity.split("").map((c) => BASIC[c]) : ["Wastes"]);
  const basicCount = $derived(Object.values(draft.basics).reduce((n, q) => n + (q || 0), 0));
  const total = $derived(draft.commanders.length + draft.picked.length + basicCount);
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
  const inBoxes = $derived(draft.picked.filter((p) => now(p).owned > 0 && p.in_boxes > 0).length);
  const inDecks = $derived(draft.picked.filter((p) => now(p).owned > 0 && p.in_boxes === 0).length);
  const front = (t: string) => t.split(" // ")[0];
  const isLand = (p: Suggestion) => /\bLand\b/.test(front(p.type_line));
  const landAdvice = $derived(
    landCount(draft.picked.filter((p) => !isLand(p)).map((p) => ({ cmc: p.cmc, ramp: p.roles.includes("ramp"), draw: p.roles.includes("draw") }))),
  );
  const pickedLands = $derived(draft.picked.filter(isLand).length);
  /** Basic lands split evenly between the colours, to reach the land count the curve asks for. */
  function resetBasics(fill: "lands" | "deck" = "lands") {
    const room =
      fill === "deck" ? Math.max(0, 100 - draft.commanders.length - draft.picked.length) : Math.max(0, landAdvice.lands - pickedLands);
    const b: Record<string, number> = {};
    basicNames.forEach((n, i) => (b[n] = Math.floor(room / basicNames.length) + (i < room % basicNames.length ? 1 : 0)));
    draft.basics = b;
  }
  function openFinish() {
    if (basicCount === 0) resetBasics();
    finishing = true;
  }
  const tally = $derived.by<Tally>(() => {
    const t: Tally = { cards: total, lands: basicCount, ramp: 0, draw: 0, removal: 0, board_wipe: 0 };
    for (const p of draft.picked) {
      if (isLand(p)) {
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
  const CELLS: { key: keyof Tally; label: string; of: number; low?: number }[] = [
    { key: "cards", label: "Cards", of: 100 },
    { key: "ramp", label: "Ramp", of: 10, low: 5 },
    { key: "draw", label: "Draw", of: 10, low: 5 },
    { key: "removal", label: "Removal", of: 8, low: 4 },
    { key: "board_wipe", label: "Wipes", of: 3, low: 2 },
    { key: "lands", label: "Lands", of: 36 },
  ];
  // Picked, by EDHREC's type sections.
  const SECTION_ORDER = ["Creatures", "Instants", "Sorceries", "Artifacts", "Enchantments", "Planeswalkers", "Battles", "Lands", "Other"];
  const sectionOf = (p: Suggestion) => {
    const t = front(p.type_line);
    for (const [w, s] of [["Creature", "Creatures"], ["Land", "Lands"], ["Planeswalker", "Planeswalkers"], ["Battle", "Battles"], ["Instant", "Instants"], ["Sorcery", "Sorceries"], ["Artifact", "Artifacts"], ["Enchantment", "Enchantments"]])
      if (t.includes(w)) return s;
    return "Other";
  };
  const pickedGroups = $derived.by(() => {
    const m = new Map<string, Suggestion[]>();
    for (const p of draft.picked) m.set(sectionOf(p), [...(m.get(sectionOf(p)) ?? []), p]);
    return SECTION_ORDER.filter((s) => m.has(s)).map((s) => [s, m.get(s)!] as const);
  });
  let pickedFolded = $state<Record<string, boolean>>({});
  const statusOf = (p: Suggestion): [string, string] =>
    now(p).owned === 0
      ? ["buy", now(p).price_eur != null ? euros(now(p).price_eur!) : "To buy"]
      : p.in_boxes > 0
        ? ["box", "In a box"]
        : ["deck", p.in_decks.length ? `In ${p.in_decks.join(", ")}` : "Owned"];
  async function copyPicked() {
    const lines = [
      ...draft.commanders.map((c) => `1 ${c.name}`),
      ...draft.picked.map((p) => `1 ${p.name}`),
      ...Object.entries(draft.basics)
        .filter(([, q]) => q > 0)
        .map(([n, q]) => `${q} ${n}`),
    ];
    await navigator.clipboard.writeText(lines.join("\n"));
    message = "The list is copied.";
    setTimeout(() => (message = ""), 2500);
  }

  // ---------- Creating the deck ----------
  let toWishlist = $state(true);
  async function create() {
    busy = true;
    error = "";
    try {
      const id = await createPlannedDeck(
        draft.name,
        draft.commanders.map((c) => c.oracle_id),
        draft.picked.map((p) => p.oracle_id!),
        Object.entries(draft.basics).filter(([, q]) => q > 0),
      );
      if (filter.bracket) await setTargetBracket(id, filter.bracket).catch(() => {});
      if (toWishlist) for (const p of toBuy) await addToWishlist(p.oracle_id!, 1, id).catch(() => {});
      const name = draft.name;
      finishing = false;
      drop();
      created = { id, name };
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  let created = $state<{ id: number; name: string } | null>(null);

  // ---------- + Decklist ----------
  type Source = "average" | "paste" | "file";
  let dlSource = $state<Source>("average");
  let dlText = $state("");
  let dl = $state<Decklist | null>(null);
  let dlBusy = $state(false);
  let dlError = $state("");
  let dlOwnedOnly = $state(false);
  let dlReplace = $state(false);
  async function loadAverage() {
    dl = null;
    dlError = "";
    dlBusy = true;
    try {
      dl = await averageDecklist(
        draft.commanders.map((c) => c.oracle_id),
        filter,
      );
    } catch (e) {
      dlError = String(e);
    } finally {
      dlBusy = false;
    }
  }
  async function checkText(text: string) {
    dl = null;
    dlError = "";
    if (!text.trim()) return;
    dlBusy = true;
    try {
      dl = await checkDecklist(text);
    } catch (e) {
      dlError = String(e);
    } finally {
      dlBusy = false;
    }
  }
  function openDecklist() {
    showMenu = false;
    decklistOpen = true;
    dlSource = "average";
    loadAverage();
  }
  const dlCards = $derived(
    (dl?.cards ?? []).filter((c) => !draft.commanders.some((k) => k.oracle_id === c.oracle_id)).filter((c) => !dlOwnedOnly || c.owned > 0),
  );
  const dlStats = $derived({
    owned: dlCards.filter((c) => c.owned > 0).length,
    already: dlCards.filter((c) => isPicked(c)).length,
    buy: dlCards.filter((c) => c.owned === 0),
  });
  function applyDecklist() {
    const add = dlCards.filter((c) => c.oracle_id);
    draft.picked = dlReplace ? add.map((c) => ({ ...c })) : [...draft.picked, ...add.filter((c) => !isPicked(c)).map((c) => ({ ...c }))];
    if (dl?.basics.length) draft.basics = Object.fromEntries(dl.basics);
    draft.at = Date.now();
    decklistOpen = false;
    message = `${add.length} cards ${dlReplace ? "now make your picks" : "added to your picks"}.`;
    setTimeout(() => (message = ""), 3000);
  }

  // ---------- Card types bar (jumps to a type, follows the one on screen) ----------
  let types = $state<string[]>([]);
  let current = $state("");
  let stickyEl: HTMLElement | undefined = $state();
  let root: HTMLElement | undefined = $state();
  const heading = (t: string) =>
    [...(root?.querySelectorAll<HTMLElement>(".blist.on [data-section]") ?? [])].find((h) => h.dataset.section === t);
  // While a jump scrolls, the pill chosen stays lit and the bar is left alone: scrolling the bar with
  // scrollIntoView mid-jump also scrolled the page and, in Android's WebView, stopped the jump on the
  // next section (always the second pill).
  let jumping: ReturnType<typeof setTimeout> | undefined;
  function jump(t: string) {
    const h = heading(t);
    if (!h || !stickyEl || !root) return;
    const box = scrollBox(root);
    // Where the bar's bottom will be once it sticks (before the first scroll it sits lower down).
    const boxTop = box === document.scrollingElement ? 0 : box.getBoundingClientRect().top;
    const stuck = Math.min(stickyEl.getBoundingClientRect().bottom, boxTop + (parseFloat(getComputedStyle(stickyEl).top) || 0) + stickyEl.offsetHeight);
    const top = h.getBoundingClientRect().top + box.scrollTop - stuck - 6;
    current = t;
    centerPill(t);
    clearTimeout(jumping);
    const target = box === document.scrollingElement ? window : box;
    const done = () => (clearTimeout(jumping), (jumping = undefined), target.removeEventListener("scrollend", done));
    target.addEventListener("scrollend", done);
    jumping = setTimeout(done, 1200);
    box.scrollTo({ top, behavior: stillMotion() ? "auto" : "smooth" });
  }
  // Scrolls only the bar of pills (never the page) so the lit pill is in its middle.
  function centerPill(t: string) {
    const nav = root?.querySelector<HTMLElement>(".types");
    const b = nav?.querySelector<HTMLElement>(`[data-type="${CSS.escape(t)}"]`);
    if (!nav || !b) return;
    const left = nav.scrollLeft + b.getBoundingClientRect().left - nav.getBoundingClientRect().left - (nav.clientWidth - b.offsetWidth) / 2;
    nav.scrollTo({ left, behavior: stillMotion() ? "auto" : "smooth" });
  }
  $effect(() => {
    if (!root) return;
    const box = scrollBox(root);
    const target = box === document.scrollingElement ? window : box;
    target.addEventListener("scroll", follow, { passive: true });
    return () => target.removeEventListener("scroll", follow);
  });
  function follow() {
    if (!stickyEl || jumping) return;
    const line = stickyEl.getBoundingClientRect().bottom + 20;
    let on = types[0] ?? "";
    for (const t of types) if ((heading(t)?.getBoundingClientRect().top ?? Infinity) < line) on = t;
    if (on !== current) {
      current = on;
      centerPill(on);
    }
  }

  // ---------- Keys (PC) ----------
  function onkey(e: KeyboardEvent) {
    if (!active() || !forList(e)) return;
    if (!building) {
      const ids = shown.map((c) => c.oracle_id);
      const across = pc ? 4 : phone ? 2 : 3;
      const move = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: across, ArrowUp: -across }[e.key];
      if (move) {
        e.preventDefault();
        const i = focusCand ? ids.indexOf(focusCand) : -1;
        focusCand = ids[Math.max(0, Math.min(ids.length - 1, i < 0 ? 0 : i + move))] ?? null;
        reveal(`.ctile[data-oracle="${focusCand}"]`);
      } else if (e.key === "Enter" && focused) choose(focused);
      else if (e.key === "/") (e.preventDefault(), root?.querySelector<HTMLInputElement>(".csearch input")?.focus());
      return;
    }
    const n = Number(e.key);
    if (n >= 1 && n <= lists.length) return void (list = lists[n - 1]);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      sel = stepIn(visible, sel, e.key === "ArrowDown" ? 1 : -1);
      reveal(`.blist.on [data-oracle="${sel}"]`);
    } else if (e.key === " " && sel) {
      e.preventDefault();
      const s = everything.find((c) => c.oracle_id === sel);
      if (s) togglePick(s);
    } else if (e.key === "Enter" && sel) {
      detail = sel;
      detailList = visible;
    } else if (e.key === "/") {
      e.preventDefault();
      root?.querySelector<HTMLInputElement>(".blist.on [data-find]")?.focus();
    } else if (e.key === "Escape") goBack();
  }

  // The commanders' own text, always at hand while building (Warren: the choice depends on it).
  let cmdCards = $state<CardDetail[]>([]);
  let textShut = $state<boolean>(remember("buildTextShut", false));
  $effect(() => keep("buildTextShut", textShut));
  const cmdKey = $derived(building ? draft.commanders.map((c) => c.oracle_id).join(",") : "");
  $effect(() => {
    const ids = cmdKey ? cmdKey.split(",") : [];
    Promise.all(ids.map((o) => cardDetail(o)))
      .then((d) => (cmdCards = d))
      .catch(() => (cmdCards = []));
  });
  const facesOf = (d: CardDetail): Face[] =>
    d.faces.length
      ? d.faces
      : [{ name: d.name, mana_cost: d.mana_cost, type_line: d.type_line, oracle_text: d.oracle_text, power: d.power, toughness: d.toughness, loyalty: d.loyalty }];
  // Step 1: a long press (or the preview on the PC) shows a commander's whole card and text.
  let peek = $state<string | null>(null);
  let peekText = $state<CardDetail | null>(null);
  $effect(() => {
    const o = focusCand;
    peekText = null;
    if (o && pc && focused && owns(focused)) cardDetail(o).then((d) => focusCand === o && (peekText = d)).catch(() => {});
  });
  const pips = (ci: string) => (ci ? ci.toLowerCase().split("") : ["c"]);
  const names = $derived(draft.commanders.map((c) => c.name).join(" + "));
  const shortType = (t: string) => front(t).split(" — ")[0].replace(/^(Legendary|Basic|Snow) /g, "");
</script>

<svelte:window onkeydown={onkey} />

{#snippet boxesSeg()}
  <div class="seg boxes" role="group" aria-label="Where the card is">
    <button class:soft={boxesOnly} onclick={() => (boxesOnly = true)}>Boxes</button>
    <button class:soft={!boxesOnly} onclick={() => (boxesOnly = false)}>Boxes + decks</button>
  </div>
{/snippet}

{#snippet cmdText()}
  {#if cmdCards.length}
    <section class="lpanel ctext">
      <button class="lhead fold" onclick={() => (textShut = !textShut)} aria-expanded={!textShut}>
        <span class="ltt"><b>{cmdCards.length > 1 ? "What they do" : "What it does"}</b></span>
        <span class="chev" class:shut={textShut}><ChevronDown size={18} /></span>
      </button>
      {#if !textShut}
        {#each cmdCards as d (d.oracle_id)}
          {#each facesOf(d) as f, i (i)}
            <div class="face">
              <div class="fname"><b>{f.name}</b><ManaCost cost={f.mana_cost} /></div>
              <small class="muted">{f.type_line}{#if f.power != null}{` · ${f.power}/${f.toughness}`}{:else if f.loyalty != null}{` · Loyalty ${f.loyalty}`}{/if}</small>
              <RulesText text={f.oracle_text} />
            </div>
          {/each}
        {/each}
      {/if}
    </section>
  {/if}
{/snippet}

{#snippet tallyPanel()}
  <div class="lpanel tally">
    {#each CELLS as c (c.key)}
      {@const v = tally[c.key]}
      <!-- Red only once the deck takes shape: at the start everything is low. -->
      <div class:low={c.low != null && v < c.low && draft.picked.length >= 30}>
        <b>{v}</b>
        <span class="bar"><i style:width="{Math.min(100, (100 * v) / c.of)}%"></i></span>
        <small>{c.label}</small>
        <small class="of">of {c.of}</small>
      </div>
    {/each}
  </div>
{/snippet}

{#snippet actions(withMenu: boolean)}
  <div class="acts">
    {#if draft.commanders.length === 1}<button class="pill" disabled={busy} onclick={findPartners}><Plus size={15} /> Partner</button>{/if}
    <button class="pill" onclick={openDecklist}><FileText size={15} /> Decklist</button>
    {#if withMenu}
      <button class="pill" onclick={() => (showMenu = true)} aria-label="More"><Ellipsis size={16} /></button>
    {:else}
      <button class="pill" onclick={() => (leaving = "drop")}>Start over</button>
    {/if}
  </div>
{/snippet}

{#snippet filtersPanel()}
  {#if showFilters && sug}
    <div class="lpanel efilters">
      <button class="lhead" onclick={() => (showFilters = false)}>
        <SlidersHorizontal size={16} />
        <span class="ltt"><b>EDHREC</b></span>
        <small class="muted">{sug.num_decks.toLocaleString()} decks match</small>
        <span class="chev up"><ChevronDown size={18} /></span>
      </button>
      <h4>Theme</h4>
      <div class="chips wrap">
        <button class="pill" class:soft={!filter.theme} onclick={() => setFilter({ theme: null })}>Any</button>
        {#each sug.themes.slice(0, themesAll ? 40 : 7) as t (t.slug)}
          <button class="pill" class:soft={filter.theme === t.slug} onclick={() => setFilter({ theme: t.slug })}>
            {t.name} <small class="muted">{t.count.toLocaleString()}</small>
          </button>
        {/each}
        {#if sug.themes.length > 7 && !themesAll}<button class="pill" onclick={() => (themesAll = true)}>More ▾</button>{/if}
      </div>
      <h4>Bracket <small class="muted">the one you aim for</small></h4>
      <div class="hexes">
        {#each BRACKETS as [n, label, colour] (n)}
          <button class="hex" class:on={filter.bracket === n} onclick={() => setFilter({ bracket: filter.bracket === n ? null : n })}>
            <i style:background={colour}>{n}</i>{label}<small>{(sug.brackets[String(n)] ?? 0).toLocaleString()}</small>
          </button>
        {/each}
      </div>
      <div class="budget">
        <h4>Budget</h4>
        <div class="seg">
          {#each [[null, "Any"], ["budget", "Budget"], ["expensive", "Expensive"]] as [k, l] (l)}
            <button class:soft={filter.budget === k} onclick={() => setFilter({ budget: k })}>{l}</button>
          {/each}
        </div>
      </div>
      <p class="muted small">From {sug.num_decks.toLocaleString()} decks. <button class="link" onclick={() => openUrl(sug!.url)}>Open on EDHREC</button></p>
    </div>
  {:else}
    <button class="lpanel eline" onclick={() => (showFilters = true)} disabled={!sug}>
      <SlidersHorizontal size={16} />
      <span>{themeName} · {filter.bracket ? `Bracket ${filter.bracket}` : "Any bracket"} · {filter.budget === "budget" ? "Budget" : filter.budget === "expensive" ? "Expensive" : "Any budget"}</span>
      <small class="muted">{edhrecBusy ? "…" : sug ? sug.num_decks.toLocaleString() : ""}</small>
      <span class="chev"><ChevronDown size={18} /></span>
    </button>
  {/if}
{/snippet}

{#snippet pickedRows(compact: boolean)}
  <div class="lpanel ltotal psum">
    <span class="lsum">
      <small>{draft.picked.length} picked · {inBoxes} in boxes · {inDecks} in other decks</small>
      <b>{#if toBuy.length}<span class="buy">{toBuy.length} to buy</span> · {euros(toBuyEur)}{:else}Nothing to buy{/if}</b>
    </span>
    <button class="pill" onclick={copyPicked}><Copy size={15} /> Copy</button>
  </div>
  {#each pickedGroups as [g, cards] (g)}
    <section class="lpanel">
      <button class="lhead fold" onclick={() => (pickedFolded[g] = !pickedFolded[g])}>
        <span class="ltt"><b>{g} <small>{cards.length}</small></b></span>
        <span class="chev" class:shut={pickedFolded[g]}><ChevronDown size={18} /></span>
      </button>
      {#if !pickedFolded[g]}
        {#each cards as p (p.oracle_id)}
          {@const [st, w] = statusOf(p)}
          <div class="lrow prow" class:compact use:swipeAway={() => unpick(p)}>
            <button class="bopen" onclick={() => ((detail = p.oracle_id), (detailList = draft.picked.map((x) => x.oracle_id!)))}>
              {#if p.scryfall_id}<img class="lth" src={cardImage(p.scryfall_id, "art_crop")} alt="" loading="lazy" />{/if}
              <span class="lt">
                <span>{p.name}</span>
                {#if !compact}<small>{p.cmc} · {shortType(p.type_line)}{#if p.inclusion}{" · "}{Math.round(p.inclusion)}% of decks{/if}</small>{/if}
              </span>
            </button>
            <span class="st {st}">● {w}</span>
            {#if !screen.finger}<button class="lrb" onclick={() => unpick(p)} aria-label="Take out"><X size={15} /></button>{/if}
          </div>
        {/each}
        {#if g === "Lands" && basicCount}<p class="muted small">+ {Object.entries(draft.basics).filter(([, q]) => q > 0).map(([n, q]) => `${q} ${n}`).join(" · ")}</p>{/if}
      {/if}
    </section>
  {:else}
    <p class="hint">No card picked yet: tap + on a card of EDHREC picks or All I own.</p>
  {/each}
  {#if !pickedGroups.some(([g]) => g === "Lands")}
    <div class="lpanel">
      <div class="lhead"><span class="ltt"><b>Lands <small>{pickedLands} + {basicCount} basics</small></b><small>{basicCount ? Object.entries(draft.basics).filter(([, q]) => q > 0).map(([n, q]) => `${n} ${q}`).join(" · ") : "Basics are set when you finish"}</small></span></div>
    </div>
  {/if}
{/snippet}

{#snippet listBody()}
  <div class="types-bar" bind:this={stickyEl}>
    {#if lists.length > 1}
      <nav class="subtabs" aria-label="Lists">
        {#each lists as l (l)}
          <button class:on={list === l} onclick={() => (list = l)}>
            {LIST_NAMES[l]}{#if l === "owned" && owned}<sup>{boxesOnly ? owned.filter((c) => c.in_boxes > 0).length : owned.length}</sup>{:else if l === "picked"}<sup>{draft.picked.length}</sup>{/if}
          </button>
        {/each}
      </nav>
    {/if}
    {#if list !== "picked" && types.length > 1}
      <nav class="types" aria-label="Card types">
        {#each types as t (t)}
          <button class="pill" class:soft={current === t} data-type={t} onclick={() => jump(t)}>{t}</button>
        {/each}
      </nav>
    {/if}
  </div>
  <div
    class="pages"
    use:pager={{
      index: lists.indexOf(list),
      count: lists.length,
      onchange: (i) => (list = lists[i]),
      enabled: screen.touch,
    }}
  >
    {#each lists as l, i (l)}
      <div class="blist" class:on={list === l} data-page={i}>
        {#if l === "edhrec"}
          {@render filtersPanel()}
          {#if sug}
            {#if !sug.roles_known}<p class="hint">Roles (ramp, draw…) appear once the weekly Scryfall lists are downloaded.</p>{/if}
            <SuggestionList
              panels
              cards={sug.cards}
              actionLabel="Pick"
              doneText="picked"
              onaction={togglePick}
              picked={isPicked}
              pickedLabel="Picked"
              unpick
              sel={list === l ? sel : null}
              bind:visible={() => visible, (v) => list === l && (visible = v)}
              bind:sectionNames={() => types, (v) => list === l && (types = v)}
              onopen={(s, o) => ((detail = s.oracle_id), (detailList = o))}
            />
          {:else if edhrecBusy}
            <p class="hint">Asking EDHREC…</p>
          {/if}
        {:else if l === "owned"}
          {#if owned}
            {@render boxesSeg()}
            <SuggestionList
              panels
              cards={boxesOnly ? owned.filter((c) => c.in_boxes > 0) : owned}
              actionLabel="Pick"
              doneText="picked"
              onaction={togglePick}
              picked={isPicked}
              pickedLabel="Picked"
              unpick
              sel={list === l ? sel : null}
              bind:visible={() => visible, (v) => list === l && (visible = v)}
              bind:sectionNames={() => types, (v) => list === l && (types = v)}
              onopen={(s, o) => ((detail = s.oracle_id), (detailList = o))}
            />
          {:else}
            <p class="hint">Loading your cards…</p>
          {/if}
        {:else if l === "search" && found}
          <p class="hint">“{query}”: most played first.</p>
          <SuggestionList
            panels
            cards={found}
            actionLabel="Pick"
            doneText="picked"
            onaction={togglePick}
            picked={isPicked}
            pickedLabel="Picked"
            unpick
            sel={list === l ? sel : null}
            bind:visible={() => visible, (v) => list === l && (visible = v)}
            bind:sectionNames={() => types, (v) => list === l && (types = v)}
            onopen={(s, o) => ((detail = s.oracle_id), (detailList = o))}
          />
        {:else if l === "picked"}
          {@render pickedRows(false)}
        {/if}
        {#if l !== "picked"}
          <form class="scry" onsubmit={(e) => (e.preventDefault(), runSearch())}>
            <span class="muted small">Not here? Every card in these colours, from Scryfall:</span>
            <label class="find">
              <SearchIcon size={16} />
              <input type="search" bind:value={query} placeholder="Name or Scryfall search (t:creature, o:draw…)" enterkeyhint="search" />
            </label>
            {#if searching}<span class="muted small">Searching…</span>{/if}
          </form>
        {/if}
      </div>
    {/each}
  </div>
{/snippet}

<!-- While building, a swipe right anywhere (the art, the commander's text, the first list) goes back to
     the commanders; the lists' own pager passes it on at its first page. -->
<div
  class="build"
  class:pc
  class:middle={screen.size === "middle"}
  class:phone
  bind:this={root}
  use:pager={{
    index: 0,
    count: 1,
    onchange: () => {},
    enabled: screen.touch && building,
    back: { el: () => root ?? null, under: () => null, done: goBack },
  }}
>
  {#if error}<p class="error">{error}</p>{/if}
  {#if created}
    <div class="lpanel created">
      <span class="lsum"><b>“{created.name}” is created</b><small>A planned deck: its cards show where they are, and “Pull everything from boxes” fills it.</small></span>
      {#if opendeck}<button class="pill soft" onclick={() => (opendeck(created!.id), (created = null))}>Open it</button>{/if}
      <button class="lrb" onclick={() => (created = null)} aria-label="Close"><X size={15} /></button>
    </div>
  {/if}

  {#if !building}
    <!-- ---------- Step 1: the commanders ---------- -->
    <div class="step1">
      {#if pc}
        <aside class="lpanel cfilters">
          <h4>Colours</h4>
          <div class="cpips">
            {#each ["W", "U", "B", "R", "G", "C"] as k (k)}
              <button class="cpip" class:on={colours.includes(k)} onclick={() => (colours = colours.includes(k) ? colours.filter((x) => x !== k) : [...colours, k])} aria-pressed={colours.includes(k)} aria-label={k}>
                <i class="ms ms-{k.toLowerCase()} ms-cost ms-shadow"></i>
              </button>
            {/each}
          </div>
          {#if scope === "mine"}
            <h4>Where the card is</h4>
            {@render boxesSeg()}
            <h4>Order</h4>
            <div class="vnav">
              {#each Object.entries(ORDERS) as [k, l] (k)}
                <button class:on={order === k} onclick={() => (order = k as Order)}>{l}</button>
              {/each}
            </div>
          {/if}
          <div class="keys">
            <span><kbd>←</kbd><kbd>→</kbd><kbd>↑</kbd><kbd>↓</kbd> move</span>
            <span><kbd>Enter</kbd> start a deck</span>
            <span><kbd>/</kbd> search</span>
          </div>
        </aside>
      {/if}
      <div class="cmain">
        {#if draft.commanders.length}
          <div class="lpanel resume">
            <img src={cardImage(draft.commanders[0].scryfall_id, "art_crop")} alt="" />
            <span class="lsum"><b>Carry on with {names}</b><small>{draft.picked.length} card{draft.picked.length === 1 ? "" : "s"} picked{draft.at ? ` · ${ago(draft.at)}` : ""}</small></span>
            <button class="primary" onclick={carryOn}>Carry on</button>
            <button class="lrb" onclick={() => (draft.picked.length ? (leaving = "drop") : drop())} aria-label="Drop it"><X size={15} /></button>
          </div>
        {/if}
        <div class="seg scope" role="group" aria-label="Which commanders">
          <button class:soft={scope === "mine"} onclick={() => (scope = "mine")}>Mine</button>
          <button class:soft={scope === "all"} onclick={() => (scope = "all")}>All commanders</button>
        </div>
        <label class="find csearch">
          <SearchIcon size={18} />
          <input type="search" bind:value={search} placeholder={scope === "all" ? "Any commander's name" : "Search your commanders"} />
          {#if scope === "mine" && (colours.length || boxesOnly)}<small class="muted">{shownCandidates.length} of {candidates.length}</small>{/if}
        </label>
        {#if !pc}
          {#if scope === "mine"}{@render boxesSeg()}{/if}
          <div class="chips">
            <button class="pill" class:soft={colours.length > 0} onclick={() => (showColours = true)}>
              {#if colours.length}{#each colours as k (k)}<i class="ms ms-{k.toLowerCase()} ms-cost"></i>{/each}{:else}All colours{/if} ▾
            </button>
            {#if scope === "mine"}<button class="pill" onclick={() => (order = order === "edhrec" ? "name" : order === "name" ? "recent" : "edhrec")}><ArrowUpDown size={13} /> {ORDERS[order]}</button>{/if}
          </div>
        {/if}
        <p class="hint">
          {#if scope === "all"}
            {#if search.trim().length < 2}Type a commander's name: every card that can lead a deck, owned or not.
            {:else if onlineBusy}Searching…
            {:else}{shownOnline.length} found{#if shownOnline.some(unowned)}{" · "}{shownOnline.filter(unowned).length} not owned: EDHREC's picks show what to buy{/if}{/if}
          {:else}
          {candidates.length} commander{candidates.length === 1 ? "" : "s"} you own{#if candidates.some((c) => c.leads.length)}{" · "}{candidates.filter((c) => c.leads.length).length} already lead a deck{/if}
          {/if}
        </p>
        <div class="ctiles">
          {#each shown as c (c.oracle_id)}
            <button
              class="ctile"
              class:busy={fetching === c.oracle_id}
              class:unowned={unowned(c)}
              class:sel={pc && focusCand === c.oracle_id}
              data-oracle={c.oracle_id}
              use:press={() => ensure(c).then((d) => d && (peek = d.oracle_id))}
              onclick={() => (pc ? (focusCand === c.oracle_id ? choose(c) : (focusCand = c.oracle_id)) : choose(c))}
              ondblclick={() => choose(c)}
            >
              <img src={cardImage(c.scryfall_id, "art_crop")} alt="" loading="lazy" />
              <span class="f">
                <b>{c.name}</b>
                <span class="fl"><span>{#each pips(c.color_identity) as p}<i class="ms ms-{p} ms-cost ms-shadow"></i>{/each}</span><small>{whereOf(c)}</small></span>
              </span>
            </button>
          {:else}
            {#if scope === "mine"}<p class="hint">{candidates.length ? "No commander matches." : "No card you own can lead a deck yet."}</p>
            {:else if search.trim().length >= 2 && !onlineBusy}<p class="hint">No commander matches.</p>{/if}
          {/each}
        </div>
      </div>
      {#if pc}
        <aside class="lpanel cpreview">
          {#if focused}
            <div class="part" style:background-image="url({cardImage(focused.scryfall_id, 'art_crop')})"></div>
            <div class="pbody">
              <h2>{focused.name}</h2>
              <small class="muted"><span>{#each pips(focused.color_identity) as p}<i class="ms ms-{p} ms-cost ms-shadow"></i>{/each}</span> {front(focused.type_line)} · {whereOf(focused).toLowerCase()}</small>
              {#if peekText}
                <div class="lpanel ptext">
                  {#each facesOf(peekText) as f, i (i)}
                    <div class="face">
                      {#if facesOf(peekText).length > 1}<div class="fname"><b>{f.name}</b><ManaCost cost={f.mana_cost} /></div>{/if}
                      <RulesText text={f.oracle_text} />
                    </div>
                  {/each}
                </div>
              {/if}
              <div class="lpanel">
                {#if preview}
                  <div class="prow1"><span>On EDHREC</span><span class="muted">{preview.num_decks.toLocaleString()} decks</span></div>
                  {#if preview.themes.length}
                    <h4>Most played themes</h4>
                    <div class="chips wrap">{#each preview.themes.slice(0, 4) as t (t.slug)}<span class="pill">{t.name} <small class="muted">{t.count.toLocaleString()}</small></span>{/each}</div>
                  {/if}
                  {#if preview.average_total}
                    <p>You own <b>{preview.average_owned}</b> of its average deck's {preview.average_total} cards</p>
                    <span class="own"><i style:width="{(100 * preview.average_owned) / preview.average_total}%"></i></span>
                  {/if}
                {:else if previewError}
                  <p class="muted small">EDHREC: {previewError}</p>
                {:else}
                  <p class="muted small">Asking EDHREC…</p>
                {/if}
              </div>
              <div class="pacts">
                {#if draft.commanders[0]?.oracle_id === focused.oracle_id}
                  <button class="primary" onclick={carryOn}>Carry on · {draft.picked.length} picked</button>
                {:else}
                  <button class="primary" onclick={() => choose(focused!)}>Start a deck</button>
                {/if}
              </div>
            </div>
          {:else}
            <p class="hint center">Choose a commander to see it here; Enter or a second click starts the deck.</p>
          {/if}
        </aside>
      {/if}
    </div>
  {:else}
    <!-- ---------- Step 2: the cards ---------- -->
    {#if pc}
      <div class="step2 three">
        <aside class="lpanel side" style:--art="url({cardImage(draft.commanders[0].scryfall_id, 'art_crop')})">
          <button class="lrb back" onclick={goBack} aria-label="Back to the commanders"><ChevronLeft size={20} /></button>
          <div class="sbody">
            <h2>{names}</h2>
            <small class="muted"><span>{#each pips(identity) as p}<i class="ms ms-{p} ms-cost ms-shadow"></i>{/each}</span> {sug ? `${sug.num_decks.toLocaleString()} decks on EDHREC` : ""}</small>
            {@render actions(false)}
            {@render tallyPanel()}
            {@render cmdText()}
            <div class="keys">
              <span><kbd>1</kbd>–<kbd>{lists.length}</kbd> lists</span><span><kbd>↑</kbd><kbd>↓</kbd> move</span><span><kbd>Space</kbd> pick</span>
              <span><kbd>Enter</kbd> card details</span><span><kbd>/</kbd> find</span><span><kbd>Esc</kbd> back</span>
            </div>
          </div>
        </aside>
        <div class="mid">{@render listBody()}</div>
        <aside class="lpanel pickpane">
          <div class="phead"><b>Picked</b><small class="muted">{draft.picked.length}{toBuy.length ? ` · ${toBuy.length} to buy · ${euros(toBuyEur)}` : ""}</small></div>
          <div class="pscroll">{@render pickedRows(true)}</div>
          <button class="primary finish" onclick={openFinish}>Finish · {total} card{total === 1 ? "" : "s"}</button>
        </aside>
      </div>
    {:else}
      <header class="bhero" class:card={!phone}>
        <div class="hart" style:background-image="url({cardImage(draft.commanders[0].scryfall_id, 'art_crop')})"></div>
        <button class="lrb back" onclick={goBack} aria-label="Back to the commanders"><ChevronLeft size={20} /></button>
        <div class="htext">
          <h2>{names}</h2>
          <small><span>{#each pips(identity) as p}<i class="ms ms-{p} ms-cost ms-shadow"></i>{/each}</span> {sug ? `${sug.num_decks.toLocaleString()} decks on EDHREC` : edhrecBusy ? "asking EDHREC…" : ""}</small>
          {@render actions(true)}
        </div>
        {#if !phone}<div class="htally">{@render tallyPanel()}</div>{/if}
      </header>
      {#if phone}{@render tallyPanel()}{/if}
      {@render cmdText()}
      {#if phone}
        {@render listBody()}
        <button class="primary finish stick" onclick={openFinish}>Finish · {total} card{total === 1 ? "" : "s"}</button>
      {:else}
        <div class="step2 two">
          <div class="mid">{@render listBody()}</div>
          <aside class="lpanel pickpane">
            <div class="phead"><b>Picked</b><small class="muted">{draft.picked.length}{toBuy.length ? ` · ${toBuy.length} to buy` : ""}</small></div>
            <div class="pscroll">{@render pickedRows(true)}</div>
            <button class="primary finish" onclick={openFinish}>Finish · {total} card{total === 1 ? "" : "s"}</button>
          </aside>
        </div>
      {/if}
    {/if}
    {#if message}<div use:portal><button class="toast glass" onclick={() => (message = "")}>{message}</button></div>{/if}
  {/if}
</div>

{#if showColours}
  <Sheet label="Colours" onclose={() => (showColours = false)}>
    <h3>Colours</h3>
    <p class="muted small">Commanders that have every colour chosen.</p>
    <div class="cpips big">
      {#each ["W", "U", "B", "R", "G", "C"] as k (k)}
        <button class="cpip" class:on={colours.includes(k)} onclick={() => (colours = colours.includes(k) ? colours.filter((x) => x !== k) : [...colours, k])} aria-pressed={colours.includes(k)} aria-label={k}>
          <i class="ms ms-{k.toLowerCase()} ms-cost ms-shadow"></i>
        </button>
      {/each}
    </div>
    <div class="sheet-acts">
      <button class="pill" onclick={() => (colours = [])}>All colours</button>
      <button class="primary" onclick={() => (showColours = false)}>Show {shownCandidates.length}</button>
    </div>
  </Sheet>
{/if}

{#if showMenu}
  <Sheet label="More" onclose={() => (showMenu = false)}>
    <div class="menu">
      <button onclick={() => ((showMenu = false), (detail = draft.commanders[0].oracle_id), (detailList = draft.commanders.map((c) => c.oracle_id)))}>Card details of {draft.commanders[0].name}</button>
      {#if sug}<button onclick={() => ((showMenu = false), openUrl(sug!.url))}>Open on EDHREC</button>{/if}
      <button onclick={() => ((showMenu = false), copyPicked())}>Copy the list</button>
      <button class="danger" onclick={() => ((showMenu = false), (leaving = "drop"))}>Start over</button>
    </div>
  </Sheet>
{/if}

{#if partnerFor}
  <Sheet label="Partner" onclose={() => (partnerFor = null)}>
    <h3>Together with {draft.commanders[0].name}</h3>
    {#if partnerFor.length}
      <p class="muted">{partnerFor.filter((c) => !unowned(c)).length} you own{partnerFor.some(unowned) ? ` · ${partnerFor.filter(unowned).length} not owned` : ""}</p>
      {#if partnerFor.length > 8}
        <label class="find"><SearchIcon size={18} /><input type="search" bind:value={partnerFind} placeholder="Find a partner" /></label>
      {/if}
      <div class="ctiles small">
        {#each partnersShown as c (c.oracle_id)}
          <button class="ctile" class:unowned={unowned(c)} onclick={() => addPartner(c)}>
            <img src={cardImage(c.scryfall_id, "art_crop")} alt="" />
            <span class="f"><b>{c.name}</b><span class="fl"><small>{whereOf(c)}</small></span></span>
          </button>
        {/each}
      </div>
    {:else}
      <p class="muted">No card can lead together with {draft.commanders[0].name}: it has no Partner, Friends forever, Background or Doctor's companion.</p>
    {/if}
  </Sheet>
{/if}

{#if leaving}
  <Sheet label="Start over?" onclose={() => (leaving = null)}>
    <h3>{leaving === "drop" ? "Start over?" : `Start a deck with ${leaving.replace.name}?`}</h3>
    <p class="muted">The {draft.picked.length} card{draft.picked.length === 1 ? "" : "s"} picked for {names} will be forgotten.</p>
    <div class="sheet-acts">
      <button class="pill" onclick={() => (leaving = null)}>Keep them</button>
      <button class="primary" onclick={() => (leaving === "drop" ? drop() : start((leaving as { replace: Candidate }).replace))}>
        {leaving === "drop" ? "Start over" : "Start the new deck"}
      </button>
    </div>
  </Sheet>
{/if}

{#if finishing}
  <Sheet label="Create the deck" onclose={() => (finishing = false)} width={560}>
    <h3>Create the deck</h3>
    <label class="field"><span class="muted small">Name</span><input bind:value={draft.name} /></label>
    <div class="bhead">
      <span class="muted small">Basic lands</span>
      <small class="muted">{landAdvice.fromCurve ? `${landAdvice.lands} lands suit this curve (Karsten)` : "36 lands until 15 spells are picked"}</small>
    </div>
    {#each basicNames as b (b)}
      <div class="trow">
        <span>{b}</span>
        <span class="stepper">
          <button onclick={() => (draft.basics[b] = Math.max(0, (draft.basics[b] ?? 0) - 1))} aria-label="One fewer"><Minus size={14} /></button>
          <b>{draft.basics[b] ?? 0}</b>
          <button onclick={() => (draft.basics[b] = (draft.basics[b] ?? 0) + 1)} aria-label="One more"><Plus size={14} /></button>
        </span>
      </div>
    {/each}
    <div class="chips wrap">
      <button class="pill" onclick={() => resetBasics("lands")}>Lands to {landAdvice.lands}</button>
      <button class="pill" onclick={() => resetBasics("deck")}>Fill to 100</button>
    </div>
    <div class="lpanel fsum">
      <div><span>{total} cards</span><small class="muted">{draft.commanders.length} commander{draft.commanders.length > 1 ? "s" : ""} · {draft.picked.length} + {basicCount} basics</small></div>
      <div class="cols"><span class="box">{inBoxes} in boxes</span><span class="deck">{inDecks} in other decks</span>{#if toBuy.length}<span class="buy">{toBuy.length} to buy · {euros(toBuyEur)}</span>{/if}</div>
      {#if filter.bracket}<small class="muted">Aims for bracket {filter.bracket} (from your EDHREC choice)</small>{/if}
    </div>
    {#if toBuy.length}
      <label class="trow"><span>Put the {toBuy.length} to buy on the wishlist, for this deck</span><input class="toggle" type="checkbox" role="switch" bind:checked={toWishlist} /></label>
    {/if}
    <p class="muted small">Created as a planned deck: only the list. Its “Pull everything from boxes” fetches the cards.</p>
    <div class="sheet-acts">
      <button class="pill" onclick={() => (finishing = false)}>Back</button>
      <button class="primary" disabled={busy || !draft.name.trim()} onclick={create}>Create the deck</button>
    </div>
  </Sheet>
{/if}

{#if decklistOpen}
  <Sheet label="Start from a decklist" onclose={() => (decklistOpen = false)} width={560}>
    <h3>Start from a decklist</h3>
    <div class="seg">
      <button class:soft={dlSource === "average"} onclick={() => ((dlSource = "average"), loadAverage())}>EDHREC average</button>
      <button class:soft={dlSource === "paste"} onclick={() => ((dlSource = "paste"), (dl = null), checkText(dlText))}>Paste</button>
      <button class:soft={dlSource === "file"} onclick={() => ((dlSource = "file"), (dl = null))}>File</button>
    </div>
    {#if dlSource === "paste"}
      <textarea rows="6" bind:value={dlText} placeholder={"1 Sol Ring\n1 Swords to Plowshares\n…"} onblur={() => checkText(dlText)}></textarea>
      <button class="pill" onclick={() => checkText(dlText)}>Check the list</button>
    {:else if dlSource === "file"}
      <input type="file" accept=".txt,.dec,.dck,text/plain" onchange={async (e) => { const f = (e.currentTarget as HTMLInputElement).files?.[0]; if (f) checkText(await f.text()); }} />
    {/if}
    {#if dlBusy}
      <p class="muted">Checking the cards…</p>
    {:else if dlError}
      <p class="error">{dlError}</p>
    {:else if dl}
      <div class="lpanel dlsum">
        {#if dlSource === "average"}
          <div class="dlhead">
            <img src={cardImage(draft.commanders[0].scryfall_id, "art_crop")} alt="" />
            <span class="lsum"><b>Average {draft.commanders[0].name.split(",")[0]} deck</b><small>{themeName} · {filter.bracket ? `bracket ${filter.bracket}` : "any bracket"}{sug ? ` · from ${sug.num_decks.toLocaleString()} decks` : ""}</small></span>
          </div>
        {/if}
        <div class="stats">
          <div><b class="box">{dlStats.owned}</b><small>you own</small></div>
          <div><b>{dlStats.already}</b><small>already picked</small></div>
          <div><b class="buy">{dlStats.buy.length}</b><small>to buy</small></div>
        </div>
        <small class="muted center">
          {dlCards.length} cards{#if dl.basics.length}{` + ${dl.basics.reduce((n, [, q]) => n + q, 0)} basic lands`}{/if}{#if dlStats.buy.length}{` · to buy ≈ ${euros(dlStats.buy.reduce((n, c) => n + (c.price_eur ?? 0), 0))}`}{/if}
        </small>
        {#if dl.unknown.length}<small class="muted">Not found: {dl.unknown.join(", ")}</small>{/if}
      </div>
      <label class="trow"><span>Only the cards I own</span><input class="toggle" type="checkbox" role="switch" bind:checked={dlOwnedOnly} /></label>
      <div class="seg">
        <button class:soft={!dlReplace} onclick={() => (dlReplace = false)}>Add to my picks</button>
        <button class:soft={dlReplace} onclick={() => (dlReplace = true)}>Replace my picks</button>
      </div>
      <div class="sheet-acts">
        <button class="pill" onclick={() => (decklistOpen = false)}>Cancel</button>
        <button class="primary" disabled={!dlCards.length} onclick={applyDecklist}>
          {dlReplace ? `Use these ${dlCards.length} cards` : `Add ${dlCards.filter((c) => !isPicked(c)).length} cards`}
        </button>
      </div>
    {/if}
  </Sheet>
{/if}

{#snippet forDeck(o: string)}
  {@const s = everything.find((c) => c.oracle_id === o) ?? draft.picked.find((c) => c.oracle_id === o)}
  {#if s && !draft.commanders.some((c) => c.oracle_id === o)}
    {@const [st, w] = s.owned === 0 ? ["buy", `Not owned${s.price_eur != null ? ` · ${euros(s.price_eur)}` : ""}`] : s.in_boxes > 0 ? ["box", "In a box"] : ["deck", `In ${s.in_decks.join(", ")}`]}
    <div class="lpanel fordeck">
      <span class="lsum">
        <b>For {draft.commanders[0].name.split(",")[0]}</b>
        <small>
          {#if s.inclusion}{Math.round(s.inclusion)}% of decks · <span class="syn">{s.synergy >= 0 ? "+" : ""}{Math.round(s.synergy * 100)}% synergy</span>{:else}{shortType(s.type_line)}{/if}
          {#each s.roles as r (r)} · {ROLE_NAMES[r] ?? r}{/each}
        </small>
        <span class="tagline"><span class="btag {st}">{w}</span></span>
      </span>
    </div>
  {/if}
{/snippet}

{#if peek}
  <CardDetailView page="build" oracleId={peek} scryfallId={shown.find((c) => c.oracle_id === peek)?.scryfall_id ?? null} onclose={() => (peek = null)} />
{/if}

{#if detail}
  <CardDetailView
    oracleId={detail}
    scryfallId={printingFor(detail)}
    list={detailList}
    {printingFor}
    page="build"
    context={forDeck}
    action={(o) => {
      if (draft.commanders.some((c) => c.oracle_id === o)) return null;
      const s = everything.find((c) => c.oracle_id === o) ?? draft.picked.find((c) => c.oracle_id === o);
      return s ? { label: isPicked(s) ? "Picked ✓ · tap to take out" : "+ Pick", done: isPicked(s), run: () => togglePick(s) } : null;
    }}
    onclose={() => (detail = null)}
  />
{/if}

<style>
  .build {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-bottom: 20px;
  }
  .small {
    font-size: 12.5px;
  }
  .center {
    text-align: center;
  }
  .hint {
    color: var(--muted);
    font-size: 13px;
    margin: 6px 4px;
  }
  .error {
    color: var(--danger);
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--a1);
    cursor: pointer;
    font: inherit;
  }
  .lpanel {
    margin-top: 0;
  }
  .chips {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .chips.wrap {
    flex-wrap: wrap;
    overflow: visible;
  }
  .chips .pill,
  .acts .pill {
    flex: none;
    cursor: pointer;
  }
  .find {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 46px;
    padding: 0 16px;
    border-radius: 999px;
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
  .chev {
    display: flex;
    color: var(--muted);
    transition: transform 0.2s;
  }
  .chev.shut {
    transform: rotate(-90deg);
  }
  .chev.up {
    transform: rotate(180deg);
  }
  .lhead.fold,
  .efilters .lhead {
    width: 100%;
    background: none;
    border: none;
    padding: 0;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .ltt small {
    display: inline;
    font-size: 13px;
    margin-left: 4px;
    color: var(--muted);
  }
  .lsum {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
  }
  .lsum small {
    color: var(--muted);
    font-size: 12.5px;
  }
  .lsum b {
    font-weight: 500;
    font-size: 15px;
  }
  .buy {
    color: var(--danger);
  }
  .box {
    color: var(--win);
  }
  .deck {
    color: var(--info);
  }
  .toast {
    position: fixed;
    z-index: 30;
    left: 50%;
    transform: translateX(-50%);
    bottom: calc(160px + env(safe-area-inset-bottom));
    padding: 10px 16px;
    border-radius: 999px;
    color: var(--text);
    border: 1px solid var(--edge);
  }

  /* ---------- Step 1 ---------- */
  .step1 {
    display: flex;
    gap: 16px;
    align-items: flex-start;
  }
  .cmain {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .resume,
  .created {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-color: color-mix(in srgb, var(--a1) 50%, transparent);
  }
  .resume img {
    width: 52px;
    height: 52px;
    border-radius: 14px;
    object-fit: cover;
    flex: none;
  }
  .resume .primary {
    padding: 9px 16px;
    border-radius: 999px;
  }
  .ctiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: 10px;
  }
  .phone .ctiles {
    grid-template-columns: 1fr 1fr;
  }
  .ctiles.small {
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
  }
  .ctile {
    position: relative;
    border-radius: 18px;
    overflow: hidden;
    aspect-ratio: 1 / 1.08;
    border: 1px solid var(--edge);
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.25);
    padding: 0;
    background: var(--glass);
    cursor: pointer;
    text-align: left;
  }
  .ctile img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .ctile .f {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    padding: 30px 10px 9px;
    background: linear-gradient(transparent, rgba(5, 6, 20, 0.92) 55%);
    color: #fff;
    display: flex;
    flex-direction: column;
  }
  .ctile .f b {
    font-size: 15px;
    font-weight: 600;
    line-height: 1.2;
  }
  .ctile .fl {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 5px;
  }
  .ctile .fl small {
    margin-left: auto;
    font-size: 11.5px;
    opacity: 0.75;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ctile.sel {
    box-shadow: 0 0 0 3px var(--a1), 0 0 22px var(--glow);
  }
  .cfilters,
  .cpreview {
    position: sticky;
    top: var(--content-top, 0px);
    flex: none;
  }
  .cfilters {
    width: 240px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .cfilters h4,
  .efilters h4 {
    margin: 10px 0 4px;
    font-size: 13px;
    font-weight: 500;
    color: var(--muted);
  }
  .cpips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .cpip {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    border: 1px solid var(--edge);
    background: var(--glass);
    padding: 0;
    cursor: pointer;
  }
  .cpips.big .cpip {
    width: 48px;
    height: 48px;
  }
  .cpip.on {
    border: 2px solid var(--a1);
    box-shadow: 0 0 14px var(--glow);
  }
  .trow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 9px 0;
    border-bottom: 1px solid var(--edge);
  }
  .vnav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .vnav button {
    text-align: left;
    padding: 10px 12px;
    border-radius: 12px;
    background: none;
    border: none;
    color: var(--muted);
    font: inherit;
    cursor: pointer;
  }
  .vnav button.on {
    background: color-mix(in srgb, var(--a1) 18%, transparent);
    color: var(--text);
    outline: 1px solid color-mix(in srgb, var(--a1) 50%, transparent);
  }
  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 12px;
    font-size: 12px;
    color: var(--muted);
    margin-top: 12px;
  }
  .cpreview {
    width: 420px;
    padding: 0;
    overflow: hidden;
    min-height: 420px;
  }
  .part {
    height: 300px;
    background-size: cover;
    background-position: 50% 25%;
    -webkit-mask-image: linear-gradient(180deg, #000 55%, transparent);
    mask-image: linear-gradient(180deg, #000 55%, transparent);
  }
  .pbody {
    padding: 0 18px 18px;
    margin-top: -70px;
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .pbody h2 {
    margin: 0;
    font-size: 26px;
    font-weight: 600;
  }
  .pbody .lpanel h4 {
    margin: 10px 0 6px;
    font-size: 13px;
    font-weight: 500;
    color: var(--muted);
  }
  .prow1 {
    display: flex;
    justify-content: space-between;
  }
  .own {
    display: block;
    height: 8px;
    border-radius: 4px;
    background: var(--faint);
    overflow: hidden;
  }
  .own i {
    display: block;
    height: 100%;
    background: var(--win);
  }
  .pacts .primary {
    width: 100%;
    height: 50px;
    border-radius: 999px;
    font-size: 16px;
  }

  /* ---------- Step 2 ---------- */
  .bhero {
    position: relative;
    margin: 0 -16px;
    min-height: 260px;
    display: flex;
    align-items: flex-end;
    padding: 0 16px 6px;
  }
  .bhero.card {
    margin: 0;
    border-radius: 22px;
    overflow: hidden;
    min-height: 220px;
    border: 1px solid var(--edge);
    padding: 16px;
    gap: 16px;
    align-items: flex-end;
    justify-content: space-between;
  }
  .hart {
    position: absolute;
    inset: 0;
    background-size: cover;
    background-position: 50% 22%;
  }
  .bhero:not(.card) .hart {
    -webkit-mask-image: linear-gradient(180deg, #000 55%, transparent);
    mask-image: linear-gradient(180deg, #000 55%, transparent);
  }
  .bhero.card .hart::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, rgba(8, 6, 2, 0.85), rgba(8, 6, 2, 0.15) 65%);
  }
  .back {
    position: absolute;
    left: 14px;
    top: calc(14px + env(safe-area-inset-top));
    z-index: 2;
    width: 40px;
    height: 40px;
    background: color-mix(in srgb, var(--bg) 55%, transparent);
    backdrop-filter: blur(8px);
  }
  .htext {
    position: relative;
    z-index: 1;
    min-width: 0;
  }
  /* The name sits on the art in both themes: light text with a shadow, on a dark fade (round 40, 2b). */
  .htext h2 {
    margin: 0;
    font-size: 28px;
    font-weight: 600;
    color: #fff;
    text-shadow: 0 2px 12px rgba(0, 0, 0, 0.8), 0 0 2px rgba(0, 0, 0, 0.9);
  }
  .htext small {
    color: rgba(255, 255, 255, 0.85);
    text-shadow: 0 1px 6px rgba(0, 0, 0, 0.9);
    font-size: 13px;
  }
  .bhero:not(.card)::before {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 170px;
    background: linear-gradient(180deg, transparent, rgba(0, 0, 0, 0.45) 45%, transparent);
    pointer-events: none;
  }
  .acts {
    display: flex;
    gap: 8px;
    margin-top: 10px;
    flex-wrap: wrap;
  }
  .htally {
    position: relative;
    z-index: 1;
    width: 340px;
    flex: none;
  }
  .tally {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 4px;
    text-align: center;
    padding: 10px 6px;
  }
  .tally b {
    display: block;
    font-size: 21px;
    font-weight: 600;
    line-height: 1.1;
  }
  .tally small {
    display: block;
    font-size: 11px;
    color: var(--muted);
  }
  .tally .of {
    opacity: 0.7;
  }
  .tally .bar {
    display: block;
    height: 4px;
    border-radius: 2px;
    background: var(--faint);
    margin: 5px 6px 3px;
    overflow: hidden;
  }
  .tally .bar i {
    display: block;
    height: 100%;
    background: var(--a1);
  }
  .tally .low b {
    color: var(--danger);
  }
  .tally .low .bar i {
    background: var(--danger);
  }
  .types-bar {
    position: sticky;
    top: var(--content-top, 0px);
    z-index: 5;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 6px 0;
    margin: 0 -4px;
    padding-inline: 4px;
    background: linear-gradient(180deg, var(--bg) 70%, transparent);
  }
  .phone .types-bar {
    top: env(safe-area-inset-top);
  }
  .subtabs {
    display: flex;
    padding: 4px;
    border-radius: 999px;
    background: var(--glass-strong);
    border: 1px solid var(--edge);
  }
  .subtabs button {
    flex: 1;
    padding: 8px 4px;
    border-radius: 999px;
    font-size: 14px;
    color: var(--muted);
    background: none;
    border: none;
    white-space: nowrap;
    cursor: pointer;
  }
  .subtabs sup {
    font-size: 10px;
    margin-left: 3px;
  }
  .subtabs button.on {
    background: color-mix(in srgb, var(--a1) 22%, transparent);
    color: var(--a1);
    font-weight: 600;
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--a1) 50%, transparent);
  }
  .types {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .types .pill {
    flex: none;
    cursor: pointer;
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
  .eline {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px 10px 14px;
    width: 100%;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .eline span:not(.chev) {
    flex: 1;
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .efilters .lhead {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .efilters .ltt b {
    font-size: 16px;
  }
  .hexes {
    display: flex;
    gap: 5px;
  }
  .hex {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 8px 2px;
    border-radius: 14px;
    border: 1px solid var(--edge);
    background: none;
    color: var(--text);
    font: inherit;
    font-size: 11.5px;
    cursor: pointer;
    min-width: 0;
  }
  .hex i {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
    font-style: normal;
    font-weight: 700;
    font-size: 13px;
    color: #fff;
  }
  .hex small {
    color: var(--muted);
    font-size: 10.5px;
  }
  .hex.on {
    background: color-mix(in srgb, var(--a1) 18%, transparent);
    border-color: color-mix(in srgb, var(--a1) 55%, transparent);
  }
  .budget {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 10px;
  }
  .budget h4 {
    margin: 0;
  }
  .budget .seg {
    flex: 1;
  }
  .scry {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 14px;
  }
  .scry .find {
    height: 42px;
  }
  .psum {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .prow {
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
  .prow.compact .lth {
    width: 44px;
    height: 32px;
  }
  .prow .st {
    font-size: 12px;
    white-space: nowrap;
    flex: none;
    max-width: 40%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .st.box {
    color: var(--win);
  }
  .st.deck {
    color: var(--info);
  }
  .st.buy {
    color: var(--danger);
  }
  .finish {
    height: 50px;
    border-radius: 999px;
    font-size: 16px;
  }
  /* Kept above the tab bar while the list scrolls, then rests under the last card. Sticky, not fixed:
     the tab's page moves (tab slides), which made a fixed button scroll away with the list. */
  .finish.stick {
    position: sticky;
    z-index: 19;
    bottom: calc(90px + env(safe-area-inset-bottom));
    margin-top: 6px;
  }
  .step2 {
    display: grid;
    gap: 16px;
    align-items: start;
  }
  .step2.two {
    grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr);
  }
  .step2.three {
    grid-template-columns: 320px minmax(0, 1fr) 400px;
  }
  .mid {
    min-width: 0;
  }
  .side,
  .pickpane {
    position: sticky;
    top: var(--content-top, 0px);
    height: calc(var(--page-h, calc(100dvh - var(--top-h, 0px))) - 40px);
    padding: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }
  /* The art stays put while what is under it scrolls (a tablet held sideways is short). */
  .side {
    overflow-y: auto;
    scrollbar-width: none;
    background:
      linear-gradient(180deg, transparent 20%, var(--bg) 75%),
      var(--art) 40% 20% / cover no-repeat;
  }
  .side .back {
    position: sticky;
    top: 14px;
    left: 14px;
    flex: none;
    margin: 14px 0 0 14px;
  }
  .sbody {
    position: relative;
    margin-top: auto;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .sbody h2 {
    margin: 0;
    font-size: 26px;
    font-weight: 600;
  }
  .pickpane {
    padding: 14px;
    gap: 8px;
  }
  .phead {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    font-size: 18px;
  }
  .phead b {
    font-weight: 500;
  }
  .pscroll {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    scrollbar-width: thin;
  }
  .pickpane .lpanel {
    padding: 8px 12px;
  }
  .sheet-acts {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    margin-top: 16px;
  }
  .sheet-acts .primary {
    flex: 2;
    height: 48px;
    border-radius: 999px;
  }
  .sheet-acts .pill {
    flex: 1;
    justify-content: center;
    cursor: pointer;
  }
  .menu {
    display: flex;
    flex-direction: column;
  }
  .menu button {
    text-align: left;
    padding: 14px 6px;
    background: none;
    border: none;
    border-bottom: 1px solid var(--edge);
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }
  .menu .danger {
    color: var(--danger);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .field input,
  textarea {
    border: 1px solid var(--edge);
    background: var(--glass);
    border-radius: 14px;
    padding: 11px 14px;
    font: inherit;
    color: var(--text);
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    margin-top: 10px;
  }
  .bhead {
    display: flex;
    justify-content: space-between;
    margin-top: 16px;
  }
  .fsum {
    margin-top: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .fsum > div:first-child {
    display: flex;
    justify-content: space-between;
  }
  .fsum .cols {
    display: flex;
    gap: 14px;
    flex-wrap: wrap;
    font-size: 14px;
  }
  .dlsum {
    margin-top: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .dlhead {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .dlhead img {
    width: 44px;
    height: 44px;
    border-radius: 12px;
    object-fit: cover;
  }
  .stats {
    display: flex;
    border-top: 1px solid var(--edge);
    padding-top: 10px;
  }
  .stats div {
    flex: 1;
    text-align: center;
  }
  .stats b {
    display: block;
    font-size: 24px;
    font-weight: 600;
  }
  .stats small {
    color: var(--muted);
    font-size: 12px;
  }
  .seg.scope {
    align-self: stretch;
  }
  .ctile.unowned img {
    filter: saturate(0.75);
  }
  .ctile.busy {
    opacity: 0.6;
    pointer-events: none;
  }
  .seg.boxes {
    align-self: flex-start;
  }
  .ctext .face,
  .ptext .face {
    margin-top: 10px;
  }
  .ptext .face:first-child {
    margin-top: 0;
  }
  .fname {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  .fname b {
    font-weight: 500;
  }
  .ctext :global(p),
  .ptext :global(p) {
    margin: 6px 0 0;
    font-size: 14px;
    line-height: 1.45;
  }
  .fordeck {
    margin: 12px 0 4px;
  }
  .syn {
    color: var(--win);
  }
  .tagline {
    display: flex !important;
    margin-top: 4px;
  }
  .btag {
    font-size: 11px;
    padding: 0 7px;
    border-radius: 999px;
    border: 1px solid var(--edge);
    white-space: nowrap;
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
</style>
