<script lang="ts">
  // Collection tab (round 38): every card in the storage boxes (and in decks with "Boxes + decks"),
  // in groups that fold (by colour, or type, set, box) with light dividers by type inside; mythic →
  // common, then by name. Totals with the colour bar, search, the filters in use as chips (the full
  // filters in a sheet, or a panel under the PC's Filters button), a colour rail to jump between colours.
  // Phone: a tap opens the card's details. Tablet, phone sideways and PC: the card shows in a pane
  // beside the grid; arrow keys move, Enter opens all details, Esc closes, / searches, F filters,
  // Ctrl + / − (or Ctrl + wheel) changes the size. Pinch sets how many cards across.
  import { cn, textFaces, typeLine } from "$lib/cardnames.svelte";
  import { onDataChanged } from "$lib/undo.svelte";
  import { onMount, tick } from "svelte";
  import { addToProxies, addToWishlist, cardImage, collectionEntries, keep, proxyLang, remember, type CollectionEntry } from "$lib/api";
  import { press } from "$lib/press";
  import { sharpen } from "$lib/images";
  import { pinch } from "$lib/pinch";
  import { own, type ColourPile } from "$lib/own/own.svelte";
  import Rows from "@lucide/svelte/icons/rows-3";
  import Shapes from "@lucide/svelte/icons/shapes";
  import { screen } from "$lib/size.svelte";
  import { manaStyle } from "$lib/designs";
  import { theme } from "$lib/theme.svelte";
  import { prefs } from "$lib/prefs.svelte";
  import { scrollBox, tabActive } from "$lib/tabs";
  import Sheet from "$lib/Sheet.svelte";
  import CollectionAddSheet from "$lib/CollectionAddSheet.svelte";
  import { locale, t } from "$lib/i18n";
  import { fabs } from "$lib/fab.svelte";
  const tc = t.collection;
  import CardDetailView from "$lib/CardDetailView.svelte";
  import CollectionCardPane from "$lib/CollectionCardPane.svelte";
  import CollectionFilters, { NO_FILTERS, manaLabel, type Filters } from "$lib/CollectionFilters.svelte";
  import ManaCost from "$lib/ManaCost.svelte";
  import Info from "@lucide/svelte/icons/info";
  import Heart from "@lucide/svelte/icons/heart";
  import Printer from "@lucide/svelte/icons/printer";
  import Search from "@lucide/svelte/icons/search";
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import LayoutGrid from "@lucide/svelte/icons/layout-grid";
  import ListIcon from "@lucide/svelte/icons/list";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import ArrowUpDown from "@lucide/svelte/icons/arrow-up-down";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import X from "@lucide/svelte/icons/x";
  import Package from "@lucide/svelte/icons/package";
  import Layers from "@lucide/svelte/icons/layers";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import Minus from "@lucide/svelte/icons/minus";
  import Plus from "@lucide/svelte/icons/plus";
  import ScanLine from "@lucide/svelte/icons/scan-line";
  import { BAR, barKey, buildGroups, capitalise, inPile, rarityGroup, type GroupBy } from "$lib/grouping";

  const active = tabActive();
  const pc = $derived(screen.size === "pc");
  const panes = $derived(screen.panes);
  const layout = $derived<"card" | "side" | "bleed">(pc ? "bleed" : screen.size === "short" ? "side" : "card");

  let entries = $state<CollectionEntry[]>([]);
  let loaded = $state(false);
  // "Split multicolour": a multicolour card also shows in each of its colours (and still in its own group).
  let split = $state(remember("split", false));
  let includeDecks = $state(remember("includeDecks", false));
  let view = $state<"grid" | "list">(remember("view", "grid"));
  let groupBy = $state<GroupBy>(remember("collectionGroup", "colour"));
  // Cards across: pinched on the phone (2–4), per size elsewhere (2–7).
  let cols = $state<number>(remember("collectionCols", 3));
  let wideCols = $state<Record<string, number>>(remember("collectionColsWide", { middle: 3, short: 4, pc: 6 }));
  const across = $derived(screen.size === "phone" ? cols : (wideCols[screen.size] ?? 4));
  function setAcross(n: number) {
    if (screen.size === "phone") cols = Math.min(4, Math.max(2, n));
    else wideCols = { ...wideCols, [screen.size]: Math.min(7, Math.max(2, n)) };
  }
  $effect(() => keep("collectionCols", cols));
  $effect(() => keep("collectionColsWide", wideCols));
  $effect(() => keep("split", split));
  $effect(() => keep("view", view));
  $effect(() => keep("collectionGroup", groupBy));
  let zoom = $state(1);
  let origin = $state<[number, number]>([0, 0]);
  // Pinch (grid), like a photo gallery: the cards grow and shrink with the fingers all along (the
  // grid is scaled), and the number across changes whenever another count fits the size the fingers
  // ask for better; the scale is then worked out again for it, so the size on screen does not jump.
  // The card under the fingers stays where it is.
  let pinch0: { w: number; across: number } | null = null;
  let pinchLog = 0;
  let pinching = $state(false); // the grid eases back to its size only once the fingers lift
  const gapPx = () => (screen.size === "pc" ? 12 : 8);
  const widthAt = (n: number, w: number) => (w - gapPx() * (n - 1)) / n;
  function pinchMove(k: number, x: number, y: number) {
    if (view !== "grid" || !cardsEl) return;
    const W = cardsEl.clientWidth;
    if (!pinch0) {
      pinch0 = { w: widthAt(across, W), across };
      pinching = true;
      console.log(`[pinch] start across=${across}`);
    }
    pinchLog++;
    const target = pinch0.w * k;
    const max = screen.size === "phone" ? 4 : 7;
    // The count whose cards are nearest that size; the current one wins near the middle (4 %), so it
    // does not flicker between two.
    let best = across;
    let bestErr = Math.abs(Math.log(widthAt(across, W) / target)) - 0.04;
    for (let n = 2; n <= max; n++) {
      const err = Math.abs(Math.log(widthAt(n, W) / target));
      if (err < bestErr) [best, bestErr] = [n, err];
    }
    if (best !== across) {
      const before = across;
      const box = cardsEl.getBoundingClientRect();
      const under = document.elementFromPoint(box.left + x, box.top + y)?.closest<HTMLElement>("[data-card]");
      const top = under?.getBoundingClientRect().top;
      setAcross(best);
      console.log(`[pinch] step ${before} -> ${best} (k=${k.toFixed(2)})`);
      if (under && top != null)
        tick().then(() => {
          scrollBox(cardsEl).scrollTop += under.getBoundingClientRect().top - top;
        });
    }
    zoom = Math.min(1.35, Math.max(0.75, target / widthAt(best, W)));
    origin = [x, y];
  }
  function pinchEnd(k: number) {
    console.log(`[pinch] end k=${k.toFixed(2)} across=${across} moves=${pinchLog}`);
    pinch0 = null;
    pinching = false;
    pinchLog = 0;
    zoom = 1;
  }
  let collapsed = $state<Record<string, boolean>>(remember("collapsedGroups", {}));
  $effect(() => keep("collapsedGroups", collapsed));
  let search = $state("");
  let searchEl: HTMLInputElement | undefined = $state();
  let open = $state<string | null>(null);
  let showFilters = $state(false);
  let showGroup = $state(false);
  let showMore = $state(false);
  // "+ Add cards" without a CSV.
  let adding = $state(false);
  let scanning = $state(false);

  // Long press (right click on the PC): the whole card, big, with quick actions.
  let peek = $state<CollectionEntry | null>(null);
  let peekMsg = $state("");
  async function quick(f: () => Promise<unknown>, done: string) {
    try {
      await f();
      peekMsg = done;
    } catch (e) {
      peekMsg = String(e);
    }
  }

  // ---------- Filters ----------
  let f = $state<Filters>({ ...NO_FILTERS, ...remember("filters", {}) });
  $effect(() => keep("filters", $state.snapshot(f)));
  const allSets = $derived(
    [...new Map(entries.flatMap((e) => e.sets.map(([c, n]) => [c, n] as [string, string]))).entries()].sort((a, b) => a[1].localeCompare(b[1])),
  );
  const allBoxes = $derived([...new Set(entries.flatMap((e) => e.boxes))].sort());
  const allDecks = $derived([...new Set(entries.flatMap((e) => e.in_decks.map(([d]) => d)))].sort());
  const MODE = tc.colourModes;
  // The filters in use, as chips (× clears one).
  const chips = $derived.by(() => {
    const out: { key: string; label: string; colors?: string[]; clear: () => void }[] = [];
    if (f.colors.length) out.push({ key: "c", label: MODE[f.colorMode], colors: f.colors, clear: () => (f.colors = []) });
    if (f.type) out.push({ key: "t", label: tc.typeNames[f.type] ?? f.type, clear: () => (f.type = "") });
    const mv = manaLabel(f);
    if (mv) out.push({ key: "mv", label: mv, clear: () => ((f.cmcMin = null), (f.cmcMax = null)) });
    if (f.rarities.length) out.push({ key: "r", label: f.rarities.map((r) => tc.rarities[r] ?? capitalise(r)).join(", "), clear: () => (f.rarities = []) });
    if (f.set) out.push({ key: "s", label: allSets.find(([c]) => c === f.set)?.[1] ?? f.set.toUpperCase(), clear: () => (f.set = "") });
    if (f.place) out.push({ key: "p", label: f.place.replace(/^(box|deck):/, ""), clear: () => (f.place = "") });
    if (f.foil) out.push({ key: "foil", label: tc.foilOnly, clear: () => (f.foil = false) });
    if (f.proxies) out.push({ key: "px", label: tc.withProxies, clear: () => (f.proxies = false) });
    return out;
  });

  function passes(e: CollectionEntry): boolean {
    if (f.colors.length) {
      const cs = e.colors ? e.colors.split("") : ["C"];
      const want = f.colors;
      if (f.colorMode === "any" && !cs.some((c) => want.includes(c))) return false;
      if (f.colorMode === "all" && !want.every((c) => cs.includes(c))) return false;
      if (f.colorMode === "within" && !cs.every((c) => c === "C" || want.includes(c))) return false;
    }
    if (f.type && !new RegExp(`\\b${f.type}\\b`, "i").test(e.type_line)) return false;
    if (f.cmcMin != null && e.cmc < f.cmcMin) return false;
    if (f.cmcMax != null && e.cmc > f.cmcMax) return false;
    if (f.rarities.length && !f.rarities.includes(rarityGroup(e.rarity))) return false;
    if (f.set && !e.sets.some(([c]) => c === f.set)) return false;
    if (f.place.startsWith("box:") && !e.boxes.includes(f.place.slice(4))) return false;
    if (f.place.startsWith("deck:") && !e.in_decks.some(([d]) => d === f.place.slice(5))) return false;
    if (f.foil && !e.foil) return false;
    if (f.proxies && !e.proxies) return false;
    return true;
  }

  async function load() {
    entries = await collectionEntries(includeDecks);
    loaded = true;
  }

  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const visible = $derived.by(() => {
    const q = fold(search.trim());
    return entries.filter((e) => (!q || fold(e.name).includes(q) || fold(cn(e.name, e.oracle_id)).includes(q) || (f.text && fold(e.oracle_text).includes(q))) && passes(e));
  });
  const groups = $derived(buildGroups(visible, groupBy, split));
  const ck = (key: string) => `${groupBy}:${key}`;
  // Every card on screen in order (folded groups left out), each with its place: arrows, swipes and the
  // card details go through them. A card can be there more than once (split multicolour, several sets).
  // In a design's own drawing: the cards of the colour it shows, in its order.
  let drawn = $state.raw<string[] | null>(null);
  const flat = $derived.by(() => {
    if (!mine) return groups.flatMap((g) => (collapsed[ck(g.key)] ? [] : g.dividers.flatMap((d) => d.cards)));
    const by = new Map(visible.map((e) => [e.oracle_id, e]));
    const list = drawn?.flatMap((o) => by.get(o) ?? []) ?? [];
    return list.length ? list : (piles[0]?.cards ?? []);
  });
  const starts = $derived.by(() => {
    const m = new Map<string, number>();
    let n = 0;
    for (const g of groups) {
      if (collapsed[ck(g.key)]) continue;
      for (const d of g.dividers) {
        m.set(`${g.key}|${d.key}`, n);
        n += d.cards.length;
      }
    }
    return m;
  });

  const total = $derived(entries.reduce((n, e) => n + e.qty, 0));
  const value = $derived(entries.reduce((n, e) => n + (e.price_eur ?? 0) * e.qty, 0));
  const shown = $derived(visible.reduce((n, e) => n + e.qty, 0));
  const filtering = $derived(!!search.trim() || chips.length > 0);
  const bar = $derived.by(() => {
    const per: Record<string, number> = {};
    for (const e of entries) per[barKey(e.colors)] = (per[barKey(e.colors)] ?? 0) + e.qty;
    return ["W", "U", "B", "R", "G", "M", "C"].filter((k) => per[k]).map((k) => [k, per[k]] as const);
  });
  // A design of its own shows the collection by colour, its way (lib/own); the groups are one tap away.
  let asList = $state<boolean>(remember("own.cards", false));
  $effect(() => keep("own.cards", asList));
  const ownable = $derived(screen.size === "short" ? null : own.set);
  const mine = $derived(asList ? null : ownable);
  let openList = $state<string[] | null>(null);
  const piles = $derived.by((): ColourPile[] => {
    if (!mine) return [];
    // The same groups as the list: guilds and shards apart, by type, then rarity.
    const all = buildGroups(visible, "colour", split);
    return ["W", "U", "B", "R", "G", "M", "C"].flatMap((key) => {
      const parts = all.filter((g) => inPile(key, g.key));
      return parts.length ? [{ key, name: t.colours[key], colour: BAR[key], on: key === "B" ? "#ffffff" : "#000000", n: parts.reduce((n, p) => n + p.count, 0), parts, cards: parts.flatMap((p) => p.dividers.flatMap((d) => d.cards)) }] : [];
    });
  });
  const euros0 = (n: number) => Math.round(n).toLocaleString(locale) + " €";

  function toggle(key: string) {
    collapsed[ck(key)] = !collapsed[ck(key)];
  }
  function setAll(v: boolean) {
    const c = { ...collapsed };
    for (const g of groups) c[ck(g.key)] = v;
    collapsed = c;
    showMore = false;
  }

  // ---------- The card beside the grid ----------
  let focusId = $state<string | null>(null);
  let focusHint = $state(-1);
  const focusAt = $derived(
    focusId == null ? -1 : flat[focusHint]?.oracle_id === focusId ? focusHint : flat.findIndex((e) => e.oracle_id === focusId),
  );
  // Nothing chosen yet: the first card.
  const paneAt = $derived(focusAt >= 0 ? focusAt : flat.length ? 0 : -1);
  const paneEntry = $derived(paneAt >= 0 ? flat[paneAt] : null);
  const canStep = (dir: 1 | -1) => paneAt + dir >= 0 && paneAt + dir < flat.length;
  let cardsEl: HTMLElement | undefined = $state();
  let ownEl: HTMLElement | undefined = $state();
  async function focusTo(i: number) {
    if (i < 0 || i >= flat.length) return;
    focusHint = i;
    focusId = flat[i].oracle_id;
    await tick();
    (mine ? ownEl : cardsEl)?.querySelector(`[data-i="${i}"]`)?.scrollIntoView({ block: "nearest" });
  }
  const step = (dir: 1 | -1) => focusTo(paneAt + dir);
  function tap(i: number) {
    if (panes) focusTo(i);
    else open = flat[i].oracle_id;
  }
  function openOwn(o: string, list: string[]) {
    if (!panes) return void ((openList = list), (own.card = null), (open = o));
    drawn = list;
    focusTo(Math.max(0, flat.findIndex((e) => e.oracle_id === o)));
  }
  $effect(() => {
    if (mine && panes && active()) own.card = focusAt >= 0 ? focusId : null;
    return () => void (own.card = null);
  });
  // ↑ / ↓ in the grid: the card in the next row nearest to this one's column.
  function vertical(dir: 1 | -1) {
    if (view === "list") return step(dir);
    const tiles = [...((mine ? ownEl : cardsEl)?.querySelectorAll<HTMLElement>("[data-i]") ?? [])];
    const cur = tiles.find((t) => Number(t.dataset.i) === paneAt)?.getBoundingClientRect();
    if (!cur) return step(dir);
    const cx = cur.left + cur.width / 2;
    const rows = tiles
      .map((t) => ({ i: Number(t.dataset.i), r: t.getBoundingClientRect() }))
      .filter(({ r }) => (dir > 0 ? r.top > cur.top + cur.height / 2 : r.top < cur.top - cur.height / 2));
    if (!rows.length) return;
    const rowTop = dir > 0 ? Math.min(...rows.map((x) => x.r.top)) : Math.max(...rows.map((x) => x.r.top));
    const row = rows.filter((x) => Math.abs(x.r.top - rowTop) < 4);
    row.sort((a, b) => Math.abs(a.r.left + a.r.width / 2 - cx) - Math.abs(b.r.left + b.r.width / 2 - cx));
    focusTo(row[0].i);
  }

  // PC filters panel: a click outside it only closes it. (A fixed veil behind the panel did this,
  // but inside a tab's page it stayed at the top of the list and missed once the list was scrolled.)
  $effect(() => {
    if (!pc || !showFilters) return;
    const outside = (e: MouseEvent) => {
      const t = e.target as Element | null;
      if (!t?.isConnected || t.closest(".fpanel, .filters-btn, [role=dialog], .overlay")) return;
      e.preventDefault();
      e.stopPropagation();
      showFilters = false;
    };
    document.addEventListener("click", outside, true);
    return () => document.removeEventListener("click", outside, true);
  });
  function keys(e: KeyboardEvent) {
    if (!active()) return;
    const t = e.target instanceof Element ? e.target : null;
    const typing = !!t?.closest("input, textarea, select, [contenteditable]");
    const dialog = !!document.querySelector("[role=dialog], .overlay");
    if (e.key === "Escape") {
      if (showFilters && pc) return void (showFilters = false);
      if (typing && t === searchEl) return searchEl?.blur();
      if (!dialog && focusId) focusId = null;
      return;
    }
    if (dialog || typing) return;
    if ((e.ctrlKey || e.metaKey) && ["+", "=", "-"].includes(e.key)) {
      e.preventDefault();
      return setAcross(across + (e.key === "-" ? 1 : -1));
    }
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key === "/") return void (e.preventDefault(), searchEl?.focus());
    if (e.key === "f" || e.key === "F") return void (e.preventDefault(), (showFilters = !showFilters));
    if (!panes || !flat.length) return;
    const moves: Record<string, () => void> = {
      ArrowLeft: () => step(-1),
      ArrowRight: () => (focusAt < 0 ? focusTo(0) : step(1)),
      ArrowUp: () => vertical(-1),
      ArrowDown: () => (focusAt < 0 ? focusTo(0) : vertical(1)),
      Enter: () => paneEntry && (open = paneEntry.oracle_id),
    };
    if (moves[e.key]) {
      e.preventDefault();
      moves[e.key]();
    }
  }
  // Ctrl + wheel over the cards: the size.
  function ctrlWheel(node: HTMLElement) {
    const on = (e: WheelEvent) => {
      if (!e.ctrlKey || view !== "grid") return;
      e.preventDefault();
      setAcross(across + (e.deltaY > 0 ? 1 : -1));
    };
    node.addEventListener("wheel", on, { passive: false });
    return { destroy: () => node.removeEventListener("wheel", on) };
  }

  // ---------- Colour rail and jumps ----------
  const multiKey = $derived(groups.find((g) => g.kind === "colour" && /^[WUBRG]{2,}$/.test(g.key))?.key);
  const rail = $derived(
    groupBy !== "colour"
      ? []
      : (
          [
            ["W", "W"],
            ["U", "U"],
            ["B", "B"],
            ["R", "R"],
            ["G", "G"],
            ["M", multiKey],
            ["C", "colorless"],
            ["L", "lands"],
          ] as [string, string | undefined][]
        ).filter(([, k]) => k && groups.some((g) => g.key === k)) as [string, string][],
  );
  let current = $state("");
  async function jump(key: string | undefined) {
    if (!key) return;
    if (collapsed[ck(key)]) collapsed[ck(key)] = false;
    current = key;
    await tick();
    cardsEl?.querySelector(`[data-group="${CSS.escape(key)}"]`)?.scrollIntoView({ block: "start" });
  }
  const barGroup = (k: string) => (k === "M" ? multiKey : k === "C" ? "colorless" : k);
  // Slide the thumb along the rail: jump to the colour under it.
  function railMove(e: TouchEvent) {
    const p = e.touches[0];
    const k = (document.elementFromPoint(p.clientX, p.clientY) as HTMLElement | null)?.closest<HTMLElement>("[data-rail]")?.dataset.rail;
    if (k && k !== current) jump(k);
  }
  // The colour in view, lit on the rail.
  $effect(() => {
    if (!cardsEl || !rail.length) return;
    const box = scrollBox(cardsEl);
    const target = box === document.documentElement ? window : box;
    let raf = 0;
    const onScroll = () => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() => {
        const top = box === document.documentElement ? 0 : box.getBoundingClientRect().top;
        let k = "";
        for (const s of cardsEl?.querySelectorAll<HTMLElement>("[data-group]") ?? []) {
          if (s.getBoundingClientRect().top - top < 140) k = s.dataset.group ?? "";
        }
        current = k || (groups[0]?.key ?? "");
      });
    };
    onScroll();
    target.addEventListener("scroll", onScroll, { passive: true });
    return () => target.removeEventListener("scroll", onScroll);
  });

  onMount(load);
  // Undo changed the data: show it again.
  onMount(() => onDataChanged(load));
  const GROUPS: [GroupBy, string, string][] = (["colour", "type", "set", "box"] as GroupBy[]).map((k) => [k, ...tc.groups[k]]);
  const GROUP_LABEL = (k: GroupBy) => tc.groups[k][0];

  // Material's floating button.
  $effect(() => {
    fabs.collection =
      !open && !adding && !scanning && !(showFilters && !pc) && !showGroup && !showMore && !peek
        ? { label: tc.addCards, icon: Plus, items: [{ label: t.scan.title, icon: ScanLine, run: () => (scanning = true) }, { label: tc.addCards, icon: Plus, run: () => (adding = true) }] }
        : null;
    return () => (fabs.collection = null);
  });
</script>

<svelte:window onkeydown={keys} />

{#snippet sourceSwitch()}
  <div class="seg source" role="group" aria-label={tc.whichCards}>
    <button class:on={!includeDecks} onclick={() => ((includeDecks = false), keep("includeDecks", false), load())}>{tc.boxes}</button>
    <button class:on={includeDecks} onclick={() => ((includeDecks = true), keep("includeDecks", true), load())}>{tc.boxesDecks}</button>
  </div>
{/snippet}

{#snippet colourBar(small = false)}
  <span class="cbar" class:small role="group" aria-label={t.home.byColour}>
    {#each bar as [k, n] (k)}
      <button data-k={k} data-n={n} style:--share={Math.sqrt(n / Math.max(...bar.map(([, m]) => m)))} style:flex-grow={n} style:background={BAR[k]} title="{t.colours[k]}: {n}" aria-label="{t.colours[k]}: {n}" onclick={() => (groupBy === "colour" ? jump(barGroup(k)) : null)}></button>
    {/each}
  </span>
{/snippet}

<div class="coll {screen.size}" class:drawn={!!mine} class:panes class:glow={prefs.rarityGlow}>
  <div class="main">
    {#if !panes}
      <header class="title">
        <h1>{tc.title}</h1>
        {#if ownable}<button class="round" class:on={!asList} aria-pressed={!asList} onclick={() => (asList = !asList)} aria-label={asList ? t.own.asDrawn : t.own.asList}>{#if asList}<Shapes size={18} />{:else}<Rows size={18} />{/if}</button>{/if}
        {#if !mine}<button class="round" onclick={() => (view = view === "grid" ? "list" : "grid")} aria-label={view === "grid" ? tc.showList : tc.showGrid}>
          {#if view === "grid"}<LayoutGrid size={18} />{:else}<ListIcon size={18} />{/if}
        </button>{/if}
        <button class="round" onclick={() => (adding = true)} aria-label={tc.addCards}><Plus size={18} /></button>
        <button class="round" onclick={() => (showMore = true)} aria-label={tc.more}><Ellipsis size={18} /></button>
      </header>
    {/if}
    {#if !pc && screen.size !== "short" && loaded && total && !mine}
      <div class="summary glass">
        <span><b>{total.toLocaleString(locale)}</b> {tc.cards}</span>
        {@render colourBar()}
        <span class="muted">{euros0(value)}</span>
      </div>
    {/if}

    <div class="searchrow">
      <label class="search glass">
        <Search size={18} />
        <input bind:this={searchEl} placeholder={tc.searchPh} bind:value={search} enterkeyhint="search" />
        {#if search}<button class="clear" onclick={() => (search = "")} aria-label={tc.clearSearch}><X size={16} /></button>{/if}
        {#if pc && !screen.finger}<kbd>/</kbd>{/if}
        {#if !panes}
          <button class="round small" onclick={() => (showFilters = true)} aria-label={tc.filters}>
            <SlidersHorizontal size={16} />{#if chips.length}<span class="dot">{chips.length}</span>{/if}
          </button>
        {/if}
      </label>
      {#if pc}
        <button class="filters-btn" class:open={showFilters} onclick={() => (showFilters = !showFilters)} aria-expanded={showFilters}>
          <SlidersHorizontal size={17} /> {t.sugList.filters} {#if chips.length}<span class="dot inline">{chips.length}</span>{/if}{#if !screen.finger}<kbd>F</kbd>{/if}
        </button>
      {:else if panes}
        <button class="round" onclick={() => (showFilters = true)} aria-label={tc.filters}>
          <SlidersHorizontal size={17} />{#if chips.length}<span class="dot">{chips.length}</span>{/if}
        </button>
      {/if}
      {#if panes}
        {#if pc}
          {@render sourceSwitch()}
          <button class="pill" onclick={() => (showGroup = true)}><ArrowUpDown size={14} /> {GROUP_LABEL(groupBy)} ▾</button>
          {#if view === "grid" && !mine && !screen.finger}
            <span class="size">
              <button onclick={() => setAcross(across + 1)} aria-label={tc.smaller}><Minus size={14} /></button>
              {tc.across(across)}
              <button onclick={() => setAcross(across - 1)} aria-label={tc.bigger}><Plus size={14} /></button>
            </span>
          {/if}
        {/if}
        <div class="seg view" role="group" aria-label={tc.view}>
          {#if ownable}<button class:on={!!mine} onclick={() => (asList = false)} aria-label={t.own.asDrawn} title={t.own.asDrawn}><Shapes size={16} /></button>{/if}
          <button class:on={!mine && view === "grid"} onclick={() => ((view = "grid"), (asList = true))} aria-label={tc.grid}><LayoutGrid size={16} /></button>
          <button class:on={!mine && view === "list"} onclick={() => ((view = "list"), (asList = true))} aria-label={tc.list}><ListIcon size={16} /></button>
        </div>
        <button class="round" onclick={() => (adding = true)} aria-label={tc.addCards}><Plus size={17} /></button>
        <button class="round" onclick={() => (showMore = true)} aria-label={tc.more}><Ellipsis size={17} /></button>
      {/if}
    </div>

    <div class="chips">
      {#if !pc}
        {@render sourceSwitch()}
        <button class="pill" onclick={() => (showGroup = true)}><ArrowUpDown size={14} /> {GROUP_LABEL(groupBy)} ▾</button>
      {/if}
      {#each chips as c (c.key)}
        <button class="pill soft" onclick={c.clear} aria-label={tc.removeFilter(c.label)}>
          {#if c.colors}{#each c.colors as k (k)}<i class="ms ms-{k.toLowerCase()} ms-cost ms-shadow"></i>{/each}{/if}
          {c.label} <X size={12} />
        </button>
      {/each}
      {#if pc && loaded}
        <span class="totals">
          <span>{#if filtering}{tc.shown(shown.toLocaleString(locale))} · {/if}<b>{total.toLocaleString(locale)}</b> {tc.cards} · {euros0(value)}</span>
          {@render colourBar(true)}
        </span>
      {:else if filtering && loaded}
        <span class="muted shown">{tc.shown(shown.toLocaleString(locale))}</span>
      {/if}
    </div>

    {#if pc && showFilters}
      <div class="fpanel glass">
        <div class="fhead">
          <strong>{tc.filters}</strong>
          <button class="link" onclick={() => (f = { ...NO_FILTERS })}>{tc.clearAll}</button>
          <button class="round small" onclick={() => (showFilters = false)} aria-label={t.common.close}><X size={15} /></button>
        </div>
        <CollectionFilters bind:f sets={allSets} boxes={allBoxes} decks={allDecks} panel />
        <p class="fkeys">{tc.filtersKeys} <span><kbd>F</kbd> {tc.filtersKeysOpen} · <kbd>{t.common.key.esc}</kbd> {tc.filtersKeysClose}</span></p>
      </div>
    {/if}

    {#if loaded && entries.length === 0}
      <p class="hint">{tc.noCards}</p>
    {:else if loaded && !groups.length}
      <p class="hint">{tc.noMatch} <button class="link" onclick={() => ((search = ""), (f = { ...NO_FILTERS }))}>{tc.clearSearchFilters}</button></p>
    {/if}

    {#if mine && piles.length}
      <div class="owned" bind:this={ownEl}><mine.Collection {piles} open={openOwn} hold={(e) => ((peek = e), (peekMsg = ""))} /></div>
    {/if}
    <div class="list-wrap" class:gone={!!mine}>
      <div
        class="cards"
        bind:this={cardsEl}
        style:--cols={across}
        style:transform={zoom !== 1 ? `scale(${zoom})` : undefined}
        style:transform-origin="{origin[0]}px {origin[1]}px"
        class:settle={!pinching}
        use:ctrlWheel
        use:pinch={{ onmove: pinchMove, onend: pinchEnd }}
      >
        {#each mine ? [] : groups as g (g.key)}
          {@const shut = collapsed[ck(g.key)]}
          <section class="group" data-group={g.key} style={manaStyle(theme.design, g.key, theme.dark)}>
            <button class="ghead glass" onclick={() => toggle(g.key)} aria-expanded={!shut}>
              <span class="gsym">
                {#each g.symbols as s (s)}
                  {#if s === "box"}<Package size={18} />{:else if s === "deck"}<Layers size={18} />{:else}<i class="ms ms-{s} ms-cost ms-shadow"></i>{/if}
                {/each}
              </span>
              <span class="gname">{g.label} <small>{g.detail ? `${g.detail} · ` : ""}{g.count.toLocaleString(locale)}</small></span>
              {#if g.value >= 1}<small class="muted">{euros0(g.value)}</small>{/if}
              <span class="chev" class:shut><ChevronDown size={18} /></span>
            </button>
            {#if !shut}
              {#each g.dividers as d (d.key)}
                {@const s0 = starts.get(`${g.key}|${d.key}`) ?? 0}
                <div class="divider"><b>{d.label}</b><span>{d.count.toLocaleString(locale)}</span><i></i></div>
                {#if view === "grid"}
                  <div class="grid">
                    {#each d.cards as c, j (c.oracle_id)}
                      <button
                        class="tile r-{rarityGroup(c.rarity)}"
                        data-card
                        class:sel={panes && focusAt === s0 + j}
                        data-i={s0 + j}
                        use:press={() => ((peek = c), (peekMsg = ""))}
                        onclick={() => tap(s0 + j)}
                      >
                        <img src={cardImage(c.scryfall_id)} alt={cn(c.name, c.oracle_id)} loading="lazy" use:sharpen={(size) => cardImage(c.scryfall_id, size)} />
                        <span class="badges">
                          {#if c.qty > 1}<span class="b">×{c.qty}</span>{/if}
                          {#if c.foil}<span class="b foil" title={tc.foil}><Sparkles size={11} /></span>{/if}
                          {#if c.in_decks.length}<span class="b" title={tc.inDecks(c.in_decks.map(([n]) => n).join(", "))}><Layers size={11} />{c.in_decks.length}</span>{/if}
                        </span>
                      </button>
                    {/each}
                  </div>
                {:else}
                  <ul class="rows glass">
                    {#each d.cards as c, j (c.oracle_id)}
                      <li>
                        <button
                          class:sel={panes && focusAt === s0 + j}
                          data-i={s0 + j}
                          use:press={() => ((peek = c), (peekMsg = ""))}
                          onclick={() => tap(s0 + j)}
                        >
                          <img src={cardImage(c.scryfall_id, "art_crop")} alt="" loading="lazy" />
                          <span class="t">
                            <span class="n">{cn(c.name, c.oracle_id)}{#if c.qty > 1}<span class="muted qty">×{c.qty}</span>{/if}{#if c.foil}<span class="qty"><Sparkles size={12} /></span>{/if}</span>
                            <small><span class="gem {rarityGroup(c.rarity)}"></span>{[...c.boxes, ...c.in_decks.map(([n]) => `in ${n}`)].join(" · ")}</small>
                          </span>
                          <ManaCost cost={c.mana_cost} />
                          <span class="price">{c.price_eur != null ? c.price_eur.toFixed(2) + " €" : ""}</span>
                        </button>
                      </li>
                    {/each}
                  </ul>
                {/if}
              {/each}
            {/if}
          </section>
        {/each}
      </div>
      {#if rail.length > 1}
        <nav class="rail" aria-label={tc.jumpColour} ontouchmove={railMove}>
          {#each rail as [sym, key] (sym)}
            <button data-rail={key} class:on={current === key || (sym === "M" && /^[WUBRG]{2,}$/.test(current))} onclick={() => jump(key)} aria-label={sym === "M" ? tc.multicolour : sym === "L" ? tc.lands : (t.colours[sym] ?? sym)}>
              {#if sym === "M"}<span class="multi"></span>{:else if sym === "L"}<i class="ms ms-land ms-cost ms-shadow"></i>{:else}<i class="ms ms-{sym.toLowerCase()} ms-cost ms-shadow"></i>{/if}
            </button>
          {/each}
        </nav>
      {/if}
    </div>
  </div>

  {#if panes}
    <aside class="side" data-noswipe>
      {#if paneEntry}
        <CollectionCardPane
          entry={paneEntry}
          {layout}
          closable={focusAt >= 0}
          onclose={() => (focusId = null)}
          ondetails={(o) => (open = o)}
          can={canStep}
          {step}
          neighbours={[flat[paneAt - 1], flat[paneAt + 1]].filter((x): x is CollectionEntry => !!x)}
          keys={pc && !screen.finger}
        />
      {/if}
    </aside>
  {/if}
</div>

{#if open}
  <CardDetailView page="collection" oracleId={open} list={openList ?? flat.map((e) => e.oracle_id)} onshow={(o) => mine && !panes && (own.card = o)} onclose={() => ((open = null), (openList = null))} />
{/if}

{#if showFilters && !pc}
  <Sheet label={tc.filters} onclose={() => (showFilters = false)} width={560}>
    <div class="sheet-head">
      <strong>{tc.filters}</strong>
      <button class="link" onclick={() => (f = { ...NO_FILTERS })}>{tc.clearAll}</button>
    </div>
    <CollectionFilters bind:f sets={allSets} boxes={allBoxes} decks={allDecks} />
    <div class="sheet-foot">
      <button class="primary" onclick={() => (showFilters = false)}>{tc.showN(shown)}</button>
    </div>
  </Sheet>
{/if}

{#if showGroup}
  <Sheet label={tc.groupBy} onclose={() => (showGroup = false)}>
    <div class="sheet-head"><strong>{tc.groupBy}</strong></div>
    <div class="options">
      {#each GROUPS as [k, label, sub] (k)}
        <label class="option" class:on={groupBy === k}>
          <input type="radio" name="groupby" value={k} bind:group={groupBy} />
          <span><strong>{label}</strong><small>{sub}</small></span>
        </label>
      {/each}
    </div>
    {#if groupBy === "colour"}
      <h4 class="sub">{tc.multicolourCards}</h4>
      <div class="seg wide">
        <button class:on={!split} onclick={() => (split = false)}>{tc.onlyTheirGroup}</button>
        <button class:on={split} onclick={() => (split = true)}>{tc.alsoEachColour}</button>
      </div>
      <p class="example">
        {tc.exampleSplit}
        {#if split}<b>{tc.exampleWhite}</b>, <b>{tc.exampleBlack}</b> {tc.exampleAnd} <b>Orzhov</b>{:else}<b>Orzhov</b> {tc.exampleOnly}{/if}.
      </p>
    {/if}
  </Sheet>
{/if}

{#if scanning}{#await import("$lib/ScanView.svelte") then { default: ScanView }}<ScanView onclose={() => (scanning = false)} ondone={() => ((scanning = false), load())} />{/await}{/if}
{#if adding}
  <CollectionAddSheet onclose={() => (adding = false)} onscan={() => ((adding = false), (scanning = true))} ondone={() => ((adding = false), load())} />
{/if}

{#if showMore}
  <Sheet label={tc.more} onclose={() => (showMore = false)}>
    <div class="more">
      <button class="pill" onclick={() => setAll(true)}>{tc.foldAll}</button>
      <button class="pill" onclick={() => setAll(false)}>{tc.unfoldAll}</button>
    </div>
  </Sheet>
{/if}

{#if peek}
  {@const c = peek}
  <Sheet label={cn(c.name, c.oracle_id)} onclose={() => (peek = null)}>
    <img class="peek-card" src={cardImage(c.scryfall_id, "normal")} alt={cn(c.name, c.oracle_id)} />
    <p class="peek-where muted">
      {tc.owned(c.qty)}{c.boxes.length ? ` · ${tc.inPlaces(c.boxes.join(", "))}` : ""}{c.in_decks.length ? ` · ${tc.inPlaces(c.in_decks.map(([d]) => d).join(", "))}` : ""}
    </p>
    <div class="peek-acts">
      <button onclick={() => ((open = c.oracle_id), (peek = null))}><Info size={18} /> {tc.details}</button>
      <button onclick={() => quick(() => addToWishlist(c.oracle_id), tc.addedWishlist(cn(c.name, c.oracle_id)))}><Heart size={18} /> {tc.wishlist}</button>
      <button onclick={() => quick(() => addToProxies("card", c.scryfall_id, 1, null, proxyLang()), tc.addedProxies(cn(c.name, c.oracle_id)))}><Printer size={18} /> {tc.proxyList}</button>
    </div>
    {#if peekMsg}<p class="peek-msg" role="status">{peekMsg}</p>{/if}
  </Sheet>
{/if}

<style>
  /* ---------- Layout ---------- */
  .coll.panes {
    display: grid;
    grid-template-columns: minmax(0, 1.45fr) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .coll.short {
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    gap: 10px;
  }
  .coll.pc {
    grid-template-columns: minmax(0, 2fr) minmax(380px, 1fr);
    gap: 20px;
    margin-right: -20px;
  }
  .main {
    min-width: 0;
    position: relative;
  }
  /* Sticks where it starts, so it stays in place while the cards scroll. */
  .side {
    position: sticky;
    top: var(--content-top, 0px);
    height: calc(var(--page-h, calc(100dvh - var(--top-h, 0px))) - var(--bottom-h, 0px) - 40px - env(safe-area-inset-bottom));
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: none;
    border-radius: calc(22px * var(--rp));
    background: var(--glass-strong);
    border: 1px solid var(--edge);
  }
  .pc .side {
    border-radius: 0;
    background: none;
    border: none;
  }
  :global(section.page:has(.coll.panes)) {
    overscroll-behavior-y: none;
  }

  /* A narrow PC window: the buttons go under the search field rather than squeeze it. */
  @media (max-width: 1199px) {
    .pc .searchrow {
      flex-wrap: wrap;
    }
    .pc .searchrow .search {
      min-width: 180px;
    }
  }
  /* ---------- Top ---------- */
  .title {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 4px 0 12px;
  }
  .title h1 {
    flex: 1;
    margin: 0;
    font-size: 28px;
    font-weight: 400;
  }
  .summary {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 16px;
    border-radius: var(--r-pill);
    font-size: 14px;
    margin-bottom: 10px;
  }
  .summary b,
  .totals b {
    font-weight: 600;
  }
  .cbar {
    flex: 1;
    display: flex;
    gap: 4px;
    min-width: 60px;
  }
  .cbar button {
    height: 9px;
    min-width: 8px;
    padding: 0;
    border: none;
    border-radius: calc(5px * var(--rs));
  }
  .cbar.small {
    width: 150px;
    flex: none;
  }
  .searchrow {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .search {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 46px;
    padding: 0 6px 0 16px;
    border-radius: var(--r-pill);
    color: var(--muted);
    background: var(--glass-strong);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: none;
    background: none;
    outline: none;
    color: var(--text);
    font: inherit;
    font-size: 15px;
    padding: 0;
  }
  .search .clear {
    border: none;
    background: none;
    color: var(--muted);
    padding: 4px;
    display: grid;
  }
  .search kbd {
    margin-right: 10px;
  }
  .round {
    position: relative;
  }
  .round.small {
    width: 36px;
    height: 36px;
  }
  .dot {
    position: absolute;
    right: -3px;
    top: -3px;
    min-width: 17px;
    height: 17px;
    padding: 0 4px;
    border-radius: calc(9px * var(--rs));
    font-size: 11px;
    font-weight: 700;
    display: grid;
    place-items: center;
    background: var(--fill);
    color: var(--on-accent, #fff);
  }
  .dot.inline {
    position: static;
  }
  .filters-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 46px;
    padding: 0 16px;
    border-radius: var(--r-pill);
    font-size: 15px;
    font-weight: 600;
    background: color-mix(in srgb, var(--a1) 20%, transparent);
    border: 1px solid color-mix(in srgb, var(--a1) 60%, transparent);
    color: var(--soft-text, var(--a1));
    flex: none;
  }
  .filters-btn.open {
    background: color-mix(in srgb, var(--a1) 32%, transparent);
  }
  kbd {
    font-family: inherit;
    font-size: 11px;
    padding: 1px 6px;
    border-radius: calc(6px * var(--rs));
    border: 1px solid var(--edge);
    background: var(--glass-strong);
    color: var(--text);
    font-weight: 400;
  }
  .seg.wide button {
    flex: 1;
    justify-content: center;
    padding: 8px;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex: none;
    white-space: nowrap;
  }
  .pill .ms {
    font-size: 13px;
  }
  .size {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px;
    border-radius: var(--r-pill);
    border: 1px solid var(--edge);
    background: var(--glass-strong);
    font-size: 13px;
    white-space: nowrap;
    flex: none;
  }
  .size button {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: none;
    background: none;
    color: var(--text);
    display: grid;
    place-items: center;
    padding: 0;
  }
  .chips {
    display: flex;
    gap: 8px;
    align-items: center;
    margin: 10px 0 0;
    overflow-x: auto;
    scrollbar-width: none;
    padding-bottom: 2px;
  }
  .totals {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 12px;
    font-size: 13px;
    color: var(--muted);
    white-space: nowrap;
  }
  .shown {
    font-size: 13px;
    white-space: nowrap;
  }
  .hint {
    color: var(--muted);
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--muted);
    text-decoration: underline;
    font: inherit;
    font-size: 14px;
  }

  /* PC filters: a panel under the button. */
  .fpanel {
    position: absolute;
    z-index: 31;
    top: 54px;
    left: 0;
    width: min(640px, 100%);
    padding: 16px 20px;
    border-radius: calc(22px * var(--rp));
    /* Solid: glass over the cards was hard to read. */
    background: var(--bg2);
    box-shadow: 0 20px 60px rgba(0, 0, 0, 0.45);
  }
  .fhead,
  .sheet-head {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .fhead strong,
  .sheet-head strong {
    flex: 1;
    font-size: 19px;
    font-weight: 500;
  }
  .fkeys {
    display: flex;
    justify-content: space-between;
    margin: 16px 0 0;
    font-size: 12px;
    color: var(--muted);
  }
  .sheet-foot {
    position: sticky;
    bottom: 0;
    margin: 16px -4px 0;
    padding: 10px 4px 4px;
    background: var(--bg);
  }
  .sheet-foot .primary {
    width: 100%;
    height: 48px;
    font-size: 16px;
  }

  /* ---------- Groups ---------- */
  .list-wrap {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 8px;
    margin-top: 12px;
  }
  /* The browser may only scroll the cards up and down: a two-finger pinch is the app's (like the card
     details' picture), not the WebView's own zoom, which kept the grid from changing size on Android. */
  .cards {
    touch-action: pan-y;
  }
  .cards.settle {
    transition: transform 220ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .group {
    scroll-margin-top: 12px;
    margin-bottom: 8px;
  }
  .ghead {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    border-radius: calc(18px * var(--rp));
    font: inherit;
    font-size: 17px;
    color: var(--text);
    text-align: left;
    background: var(--glass-strong);
  }
  .gsym {
    display: inline-flex;
    gap: 2px;
    font-size: 18px;
    color: var(--a1);
  }
  .gname {
    flex: 1;
    min-width: 0;
  }
  .gname small,
  .ghead small {
    color: var(--muted);
    font-size: 13px;
  }
  .chev {
    display: flex;
    color: var(--muted);
    transition: transform 0.15s;
  }
  .chev.shut {
    transform: rotate(-90deg);
  }
  .divider {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin: 14px 4px 8px;
    font-size: 14px;
    color: var(--muted);
  }
  .divider b {
    color: var(--text);
    font-weight: 600;
    font-size: 15px;
  }
  .divider i {
    flex: 1;
    height: 1px;
    background: var(--edge);
    align-self: center;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(var(--cols, 3), minmax(0, 1fr));
    gap: 8px;
  }
  .pc .grid {
    gap: 12px;
  }
  .tile {
    position: relative;
    padding: 0;
    border: none;
    background: none;
    border-radius: 4.75% / 3.5%;
    transition: transform 150ms;
  }
  .tile img {
    display: block;
    width: 100%;
    aspect-ratio: 488 / 680;
    border-radius: 4.75% / 3.5%;
    background: var(--surface);
    box-shadow: 0 6px 14px rgba(0, 0, 0, 0.22);
  }
  .tile.sel {
    transform: scale(1.04);
    z-index: 1;
  }
  .tile.sel img {
    box-shadow:
      0 0 0 3px var(--a1),
      0 0 22px var(--glow);
  }
  /* Rarity glow (Settings › Look; off by default). */
  .glow .tile.r-mythic:not(.sel) img {
    box-shadow:
      0 0 0 1.5px #f06a2c,
      0 0 14px 2px rgba(240, 106, 44, 0.7);
  }
  .glow .tile.r-rare:not(.sel) img {
    box-shadow:
      0 0 0 1.5px #e0b64a,
      0 0 14px 2px rgba(224, 182, 74, 0.6);
  }
  .glow .tile.r-uncommon:not(.sel) img {
    box-shadow:
      0 0 0 1.5px var(--uncommon, #b9c6d4),
      0 0 12px 1px color-mix(in srgb, var(--uncommon, #b9c6d4) 55%, transparent);
  }
  :global([data-theme="light"]) .glow {
    --uncommon: #7d8a99;
  }
  .badges {
    position: absolute;
    left: 5px;
    bottom: 5px;
    display: flex;
    gap: 4px;
  }
  .b {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 2px 7px;
    border-radius: var(--r-pill);
    font-size: 11px;
    font-weight: 700;
    background: rgba(10, 12, 30, 0.82);
    color: #fff;
  }
  .b.foil {
    background: linear-gradient(135deg, #ff9ad5, #9ad0ff 50%, #c3ffa8);
    color: #222;
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0 12px;
    border-radius: calc(18px * var(--rp));
    background: var(--glass-strong);
  }
  .rows li + li {
    border-top: 1px solid var(--edge);
  }
  .rows button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 7px 4px;
    border: none;
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    border-radius: calc(12px * var(--rs));
  }
  .rows button.sel {
    outline: 2px solid var(--a1);
    background: color-mix(in srgb, var(--a1) 10%, transparent);
  }
  .rows img {
    width: 62px;
    height: 44px;
    object-fit: cover;
    border-radius: calc(9px * var(--rs));
    flex: none;
    background: var(--surface);
  }
  .rows .t {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .rows .n {
    font-size: 15px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rows .qty {
    margin-left: 6px;
  }
  .rows small {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rows .price {
    width: 58px;
    text-align: right;
    font-size: 13px;
    color: var(--muted);
    flex: none;
  }
  .gem {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    margin-right: 5px;
  }
  .gem.mythic {
    background: #f06a2c;
  }
  .gem.rare {
    background: #e0b64a;
  }
  .gem.uncommon {
    background: #b9c6d4;
  }
  .gem.common {
    background: #555;
  }

  /* ---------- Colour rail ---------- */
  .rail {
    position: sticky;
    top: 30vh;
    align-self: start;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 6px 3px;
    border-radius: var(--r-pill);
    background: var(--glass-strong);
    border: 1px solid var(--edge);
    touch-action: none;
  }
  .rail button {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    padding: 0;
    border: none;
    background: none;
    border-radius: 50%;
    font-size: 15px;
  }
  .rail button.on {
    outline: 2px solid var(--a1);
  }
  .multi {
    width: 15px;
    height: 15px;
    border-radius: 50%;
    background: conic-gradient(#f1e6b8, #3d8fd6, #6b5a75, #d9534a, #3f9e5e, #f1e6b8);
  }

  /* ---------- Sheets ---------- */
  .options {
    display: flex;
    flex-direction: column;
    margin-top: 8px;
  }
  .option {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 2px;
    border-bottom: 1px solid var(--edge);
  }
  .option input {
    accent-color: var(--a1);
    width: 20px;
    height: 20px;
    order: 2;
  }
  .option span {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .option strong {
    font-weight: 500;
  }
  .option small {
    color: var(--muted);
    font-size: 12px;
  }
  .sub {
    margin: 18px 0 8px;
    font-weight: 500;
    font-size: 15px;
  }
  .example {
    font-size: 14px;
    color: var(--muted);
  }
  .example b {
    color: var(--text);
    font-weight: 600;
  }
  .more {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    justify-content: center;
    padding: 8px 0;
  }
  .peek-card {
    display: block;
    width: min(300px, 78vw);
    aspect-ratio: 488 / 680;
    margin: 6px auto 0;
    border-radius: 4.75% / 3.5%;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
    animation: peek-in 220ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes peek-in {
    from {
      transform: scale(0.85);
      opacity: 0.4;
    }
  }
  .peek-where {
    text-align: center;
    margin: 10px 0;
    font-size: 13px;
  }
  .peek-acts {
    display: flex;
    gap: 8px;
    justify-content: center;
    flex-wrap: wrap;
  }
  .peek-acts button {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 9px 14px;
    border-radius: var(--r-pill);
  }
  .peek-msg {
    text-align: center;
    font-size: 14px;
  }
</style>
