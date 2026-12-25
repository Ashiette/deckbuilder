<script lang="ts">
  import { prefs, stillMotion } from "$lib/prefs.svelte";
  // App shell (phase 13): Home, Collection, Decks, Build, Lists, with Settings (and Import) behind the gear.
  // Icon bar at the bottom on the phone, at the top on the PC. Tab changes slide (lib/transition.ts).
  import Search, { type Hit } from "$lib/Search.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import SearchIcon from "@lucide/svelte/icons/search";
  import UndoToast from "$lib/UndoToast.svelte";
  import { BACK, backable } from "$lib/back";
  import { onMount } from "svelte";
  import { startFrench } from "$lib/cardnames.svelte";
  import { watchImages } from "$lib/images";
  import { mouseGestures } from "$lib/mouse";
  import { scaleWindow, screen } from "$lib/size.svelte";
  import House from "@lucide/svelte/icons/house";
  import LibraryBig from "@lucide/svelte/icons/library-big";
  import Layers from "@lucide/svelte/icons/layers";
  import Hammer from "@lucide/svelte/icons/hammer";
  import ListChecks from "@lucide/svelte/icons/list-checks";
  import Settings from "@lucide/svelte/icons/settings";
  import "@fontsource-variable/mulish";
  import "mana-font/css/mana.min.css";
  import "@fontsource-variable/geologica";
  import "@fontsource-variable/kumbh-sans";
  import "@fontsource-variable/hanken-grotesk";
  import "@fontsource-variable/figtree";
  import "@fontsource-variable/unbounded";
  import "@fontsource-variable/roboto-flex";
  import "../app.css";
  import "$lib/designs/strata.css";
  import "$lib/designs/phases.css";
  import "$lib/designs/confluence.css";
  import "$lib/designs/material.css";
  import "@fontsource/gasoek-one";
  import "@fontsource/zen-dots";
  import "@fontsource-variable/jost";
  import "@fontsource/bebas-neue";
  import "@fontsource/protest-revolution";
  import "@fontsource-variable/oxanium";
  import "@fontsource-variable/red-hat-display";
  import "@fontsource-variable/jetbrains-mono";
  import "@fontsource-variable/instrument-sans";
  import "@fontsource-variable/manrope";
  import "@fontsource-variable/tektur";
  import "@fontsource-variable/exo-2";
  import "$lib/designs/kit.css";
  import "$lib/designs/construct.css";
  import "$lib/designs/porcelain.css";
  import "$lib/designs/recon.css";
  import "$lib/designs/signal.css";
  import "$lib/designs/charge.css";
  import "$lib/designs/katana.css";
  import "$lib/designs/orbit.css";
  import "$lib/designs/apogee.css";
  import "$lib/designs/meridian.css";
  import "$lib/designs/survey.css";
  import "$lib/designs/motion.css";
  import { fabs } from "$lib/fab.svelte";
  import { clearLiveGame, keep, liveGame, remember, saveLiveGame, syncSettings } from "$lib/api";
  import { sync } from "$lib/sync.svelte";
  import { startTheme, theme } from "$lib/theme.svelte";
  import { isOwn } from "$lib/designs";
  import { own, type OwnSet } from "$lib/own/own.svelte";
  import "$lib/own/own.css";
  import { enter } from "$lib/enter";
  import { pager, slide, swipeBack } from "$lib/pager";
  import TabScope from "$lib/TabScope.svelte";
  import { dataState, offerLocalUndo } from "$lib/undo.svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { tick, untrack } from "svelte";
  import HomeView from "$lib/HomeView.svelte";
  import CollectionView from "$lib/CollectionView.svelte";
  import DecksView from "$lib/DecksView.svelte";
  import ListsView from "$lib/ListsView.svelte";
  import BuildView from "$lib/BuildView.svelte";
  import { buildWith } from "$lib/buildwith.svelte";
  import { recon } from "$lib/recon.svelte";
  import ResumeGame from "$lib/ResumeGame.svelte";
  import { modeName, outcome, restart, type Table } from "$lib/table";
  import { t } from "$lib/i18n";

  startTheme();
  // A design of its own brings its screens (lib/own): loaded when it is chosen.
  $effect(() => void own.use(isOwn(theme.design) ? theme.design : null));
  const mine = $derived(screen.size === "phone" ? own.set : null);

  const TABS = [
    { id: "home", label: t.nav.home, icon: House },
    { id: "collection", label: t.nav.collection, icon: LibraryBig },
    { id: "decks", label: t.nav.decks, icon: Layers },
    { id: "build", label: t.nav.build, icon: Hammer },
    { id: "lists", label: t.nav.lists, icon: ListChecks },
  ] as const;
  type Tab = (typeof TABS)[number]["id"] | "settings";
  const order = (t: Tab) => (t === "settings" ? TABS.length : TABS.findIndex((x) => x.id === t));

  // Remembered, so the app comes back to the same tab after a restart. Import now lives in Settings.
  // Settings › Open on: Home every time, or the tab left last time.
  const saved = prefs.openOn === "home" ? "home" : remember<string>("tab", "home");
  let tab = $state<Tab>(saved === "import" ? "settings" : order(saved as Tab) >= 0 ? (saved as Tab) : "home");
  let settingsPage = $state<"main" | "import">(saved === "import" ? "import" : "main");
  $effect(() => keep("tab", tab));
  // Tabs stay open once visited (round 37): each is a page that keeps its scroll and state. The
  // neighbours of the current tab are opened shortly after, so a swipe has something to show.
  const PAGES = [...TABS.map((t) => t.id), "settings"] as const;
  const mounted = new SvelteSet<Tab>([untrack(() => tab)]);
  let pagesEl: HTMLElement | undefined = $state();
  /** The bottom bar: a swipe on it changes the tab (in Settings too: back among the tabs). */
  let barEl: HTMLElement | undefined = $state();
  $effect(() => {
    const t = tab;
    mounted.add(t);
    const timer = setTimeout(() => {
      const i = order(t);
      for (const j of [i - 1, i + 1]) if (j >= 0 && j < TABS.length) mounted.add(TABS[j].id);
    }, 500);
    return () => clearTimeout(timer);
  });
  // A change made in one tab: the others reload what they show when one of them comes back.
  let reloadedAt = dataState.stamp;
  function commit(to: Tab) {
    tab = to;
    if (dataState.stamp !== reloadedAt) {
      reloadedAt = dataState.stamp;
      window.dispatchEvent(new Event("datachanged"));
    }
  }

  // Android's back gesture: anything open closes first (decks, sheets…), then another tab goes back to
  // Home, and only Home lets Android close the app.
  $effect(() => {
    if (tab !== "home") return backable(() => go("home"), BACK.tab);
  });

  function go(next: Tab | "import") {
    if (next === "import") {
      settingsPage = "import";
      next = "settings";
    } else if (next === "settings") settingsPage = "main";
    whole = false;
    if (next === tab || sliding) return;
    const to = next;
    at = order(to); // the bar moves at once
    if (!pagesEl || tab === "settings" || to === "settings") {
      commit(to);
      tick().then(() => enter(document.querySelector(".page.on")));
      return;
    }
    const from = order(tab);
    mounted.add(to);
    sliding = true;
    const move = screen.size === "phone" || screen.size === "middle" ? own.set?.change : undefined; // a PC's tabs change faster (motion.css)
    if (move && !stillMotion()) return void tick().then(() => turnPage(move, from, order(to), () => commit(to)));
    tick().then(() =>
      slide(pagesEl!, from, order(to), () => {
        sliding = false;
        commit(to);
      }),
    );
  }
  let sliding = false;
  /** Where the pages are, with a fraction while a finger moves them (for a bar that follows). */
  let at = $state(untrack(() => order(tab)));
  let moving = $state(false);
  $effect(() => void (at = order(tab)));
  /** A design's own way from a page to another: the new one over the old one, until the movement ends. */
  async function turnPage(move: NonNullable<OwnSet["change"]>, from: number, to: number, done: () => void) {
    const page = (i: number) => pagesEl!.querySelector<HTMLElement>(`:scope > [data-page="${i}"]`)!;
    const a = page(from), b = page(to);
    b.classList.add("peek");
    b.style.zIndex = "2";
    b.style.background = getComputedStyle(document.body).background;
    enter(b);
    try {
      await move(a, b, from, to);
    } finally {
      for (const p of [a, b]) p.getAnimations().forEach((x) => x.cancel());
      b.classList.remove("peek");
      b.style.zIndex = b.style.background = "";
      sliding = false;
      done();
    }
  }
  /** Construct: every page at once, on one sheet. */
  let whole = $state(false);
  $effect(() => {
    if (whole) return backable(() => void (whole = false), BACK.tab + 1);
  });
  function showWhole() {
    if (!whole) for (const p of PAGES) mounted.add(p);
    whole = !whole;
  }
  $effect(() => enter(document.querySelector(".page.on"))); // the app has just started
  // "Build a deck" on a card: over to the Build tab, which starts the deck (BuildView).
  $effect(() => {
    if (buildWith.oracle) untrack(() => go("build"));
  });
  const step = (d: number) => {
    const i = order(tab) + d;
    if (tab !== "settings" && i >= 0 && i < TABS.length) go(TABS[i].id);
  };

  // Phone or PC layout: the bar's place follows the window width.
  // Phone, phone sideways ("short"), middle or PC (lib/size.svelte.ts). Middle and PC: the top bar.
  const wide = $derived(screen.wide);
  const short = $derived(screen.size === "short");
  let topHeight = $state(80);
  // The pages' real height (between the PC's top bar and the bottom of the window), for panes that fill it.
  // Measured rather than 100dvh: Linux's WebKitGTK made 100dvh taller than the window on a big screen, and
  // the Collection's card pane was cut off at the bottom.
  let pagesHeight = $state(0);
  let notice = $state("");

  // Search everywhere: a result opens where it lives (a deck in Decks, a box as Collection's filter,
  // an opponent in Lists, a card's details over the current screen).
  let searching = $state(false);
  let searchCard = $state<string | null>(null);
  let jumpVersion = $state(0); // remounts the tab so it reads what was just remembered
  function openHit(h: Hit) {
    searching = false;
    if (h.kind === "card") searchCard = h.id;
    else if (h.kind === "deck") (keep("openDeck", h.id), jumpVersion++, go("decks"));
    else if (h.kind === "box") (keep("filters", { ...remember<object>("filters", {}), place: `box:${h.name}` }), jumpVersion++, go("collection"));
    else (keep("listsTab", "opponents"), jumpVersion++, go("lists"));
  }

  // Play a game: the set-up, the table, the game still going (saved after every change), and
  // Log a game filled in from a game that ended.
  let play = $state<"setup" | "table" | null>(null);
  // "Play a game with …" from an opponent's page: that profile gets the first other seat.
  let playWith = $state<string | null>(null);
  // "Play a game" from Recon: with its deck, on a table that wears Recon's look (kept if the app closes).
  let tableSkin = $state<"recon" | null>(remember("tableSkin", null));
  $effect(() => keep("tableSkin", tableSkin));
  $effect(() => {
    if (recon.play === null) return;
    untrack(() => {
      if (!live) tableSkin = "recon";
      play = live ? "table" : "setup";
    });
  });
  const leaveSetup = () => ((playWith = null), (play = null), (recon.play = null), (tableSkin = null));
  let live = $state<{ table: Table; savedAt: number } | null>(null);
  let resumeAsk = $state(false);
  let logFrom = $state<ReturnType<typeof prefill> | null>(null);
  // After a game from the table is logged: "Rematch" (same players, decks and mode) for a while.
  let rematch = $state<Table | null>(null);
  let rematchTimer: ReturnType<typeof setTimeout> | undefined;
  let homeVersion = $state(0);

  function prefill(t: Table) {
    const o = outcome(t);
    const me = t.seats.findIndex((s) => s.me);
    return {
      id: null,
      deck_id: t.seats[me]?.deckId ?? null,
      result: o.result,
      players: t.seats.length,
      opponents: t.seats
        .map((s, i) => ({
          profile: s.profile,
          name: s.name,
          commanders: s.commanders.map((c) => ({ ...c, color_identity: "" })),
          winner: o.winners.includes(i),
          i,
        }))
        .filter((x) => x.i !== me)
        .map(({ i: _i, ...x }) => x),
      played_at: Math.round(t.startedAt / 1000),
      turns: t.turn,
      note: t.mode && t.mode !== "ffa" ? modeName(t.mode) : "",
    };
  }
  async function startGame(t: Table) {
    await saveLiveGame(JSON.stringify(t)).catch((e) => (notice = String(e)));
    live = { table: t, savedAt: Date.now() / 1000 };
    play = "table";
  }
  function endGame(t: Table) {
    live = { table: t, savedAt: Date.now() / 1000 };
    play = null;
    resumeAsk = false;
    logFrom = prefill(t);
  }
  // The game was ended: logged or not ("Discard"), it is no longer in progress. Discarding offers an
  // Undo, which keeps the game in progress (as it was before ending it).
  async function gameLogged(saved: boolean) {
    logFrom = null;
    const ended = live;
    await clearLiveGame().catch(() => {});
    live = null;
    if (saved && ended) {
      rematch = ended.table;
      clearTimeout(rematchTimer);
      rematchTimer = setTimeout(() => (rematch = null), 20000);
    }
    if (!saved && ended) {
      offerLocalUndo(t.app.gameNotLogged, () => {
        saveLiveGame(JSON.stringify(ended.table))
          .then(() => ((live = ended), (homeVersion++)))
          .catch((e) => (notice = String(e)));
      });
    }
    homeVersion++;
  }
  async function throwAway() {
    await clearLiveGame().catch(() => {});
    live = null;
    resumeAsk = false;
    homeVersion++;
  }
  let error = $state("");
  // Card pictures fade in the first time they load (lib/images.ts, app.css).
  onMount(watchImages);
  onMount(startFrench);
  // Settings › Interface size and Animations, on the whole page.
  $effect(() => {
    const own = prefs.uiScale;
    document.documentElement.classList.toggle("still", prefs.motion === "off");
    let timer: ReturnType<typeof setTimeout> | undefined;
    const fit = () => scaleWindow(own).then((done) => document.documentElement.style.setProperty("zoom", done || own === 1 ? "" : String(own)));
    const later = () => (clearTimeout(timer), (timer = setTimeout(fit, 120)));
    void fit();
    window.addEventListener("resize", later);
    return () => (clearTimeout(timer), window.removeEventListener("resize", later));
  });
  onMount(mouseGestures);
  // The window left for another one: what moves by itself waits (app.css, own/tools.ts).
  onMount(() => {
    const away = () => document.documentElement.classList.toggle("away", !document.hasFocus() && matchMedia("(pointer: fine)").matches);
    window.addEventListener("focus", away);
    window.addEventListener("blur", away);
    return () => (window.removeEventListener("focus", away), window.removeEventListener("blur", away));
  });
  // The app has started: app.html stops showing start-up errors on screen.
  onMount(() => void ((window as unknown as { __appStarted: boolean }).__appStarted = true));
  onMount(() => {
    (async () => {
      // A game still going when the app was closed (or killed): offer it back.
      try {
        const g = await liveGame();
        if (g) {
          live = { table: JSON.parse(g.state), savedAt: g.updated_at };
          resumeAsk = true;
        }
      } catch {
        /* an unreadable saved game is left alone */
      }
      try {
        // Sync runs once a server is set in Settings (sync.enabled).
        const st = await syncSettings();
        sync.enabled = !!(st.url && st.has_token);
        sync.conflicts = st.conflicts;
        sync.run(null, true);
        document.addEventListener("visibilitychange", () => {
          if (document.visibilityState === "visible") sync.run(null, true);
        });
      } catch (e) {
        error = String(e);
      }
    })();
  });

  // First sync needs a choice: show where it is asked.
  $effect(() => {
    if (sync.needsChoice !== null) go("settings");
  });

  // Material: the page's main action, floating over it.
  let fabOpen = $state(false);
  const fab = $derived(theme.design === "material" ? fabs[tab] : null);
  $effect(() => {
    void tab;
    fabOpen = false;
  });
  $effect(() => {
    if (fabOpen) return backable(() => void (fabOpen = false));
  });
</script>

{#snippet tabs()}
  {#each TABS as t (t.id)}
    <button class="tab" class:on={tab === t.id} onclick={() => go(t.id)} aria-label={t.label}>
      <span class="ic"><t.icon size={20} /></span>
      <span class="label">{t.label}</span>
    </button>
  {/each}
{/snippet}

{#snippet appbar(title = "")}
  <header class="top" class:glass={wide}>
    <button class="brand" onclick={() => go("home")}>
      <img class="logo" src="/logo.png" alt="" />
      <span class="name">
        <!-- Today's look shows the app's name; the other designs the page's, so every page has its title. -->
        <strong>{theme.design === "khonsu" || wide ? "Khonsu" : title}</strong>
        {#if sync.enabled && sync.label}
          <small class:bad={!!sync.error}>{sync.label}{#if sync.conflicts} · {t.sync.toCheck(sync.conflicts)}{/if}</small>
        {/if}
      </span>
    </button>
    {#if wide}<nav class="tabs">{@render tabs()}</nav>{/if}
    <button class="round" onclick={() => (searching = true)} aria-label={t.nav.search} title={t.nav.searchKey}>
      <SearchIcon size={20} />
    </button>
    <button class="round" class:on={tab === "settings"} onclick={() => go("settings")} aria-label={t.nav.settings}>
      <Settings size={20} />
    </button>
  </header>
{/snippet}

<!-- The bars' heights, for screens that fill what is left between them (a deck's side pane). -->
<div
  class="app"
  class:wide
  class:short
  class:middle={screen.size === "middle"}
  class:mine={!!mine}
  style:--top-h={wide ? `${topHeight}px` : "0px"}
  style:--page-h={pagesHeight ? `${pagesHeight}px` : undefined}
  style:--bottom-h={short ? "64px" : wide ? "0px" : mine ? `${mine.navHeight}px` : "90px"}
>
  <!-- PC: one top bar that stays; phone: each page has its own app bar (a deck's header replaces it). -->
  {#if wide}<div class="pc-top" bind:clientHeight={topHeight}>{@render appbar()}</div>{/if}

  {#if error}<p class="error">{t.app.noBackend(error)}</p>{/if}
  {#if notice}<button class="notice glass" onclick={() => (notice = "")}>{notice}</button>{/if}

  <div
    class="pages"
    class:whole
    bind:this={pagesEl}
    bind:clientHeight={pagesHeight}
    style:top={wide ? `${topHeight}px` : undefined}
    use:pager={{ index: order(tab), count: TABS.length, onchange: (i) => commit(TABS[i].id), enabled: tab !== "settings", handle: barEl, onmove: (p) => ((at = p), (moving = Math.abs(p - Math.round(p)) > 0.001)) }}
  >
    <!-- Received sync data or a restored backup: the screens start again from fresh data. -->
    {#key sync.dataVersion}
      {#each PAGES as id, i (id)}
        <section class="page {id}" class:on={tab === id} data-page={i} style:--p={i} style:--row={i < 3 ? 0 : 1}>
          {#if mounted.has(id)}
            <TabScope active={tab === id}>
              {#if !wide && !short}{@render appbar(TABS.find((x) => x.id === id)?.label ?? t.nav.settings)}{/if}
              <div class="content">
                {#if id === "home"}
                  {#key homeVersion}
                    <HomeView
                      {go}
                      {wide}
                      live={!!live}
                      onplay={() => (play = live ? "table" : "setup")}
                      opendeck={(id, sub) => {
                        keep("openDeck", id);
                        if (sub) keep("deckSub", sub);
                        jumpVersion++;
                        go("decks");
                      }}
                    />
                  {/key}
                {:else if id === "collection"}
                  {#key jumpVersion}<CollectionView />{/key}
                {:else if id === "decks"}
                  {#key jumpVersion}<DecksView {wide} {go} />{/key}
                {:else if id === "build"}
                  <BuildView
                    opendeck={(id) => {
                      keep("openDeck", id);
                      jumpVersion++;
                      go("decks");
                    }}
                  />
                {:else if id === "lists"}
                  {#key jumpVersion}<ListsView onplay={(uid) => ((playWith = uid), (play = live ? "table" : "setup"))} />{/key}
                {:else}
                  <!-- Settings, Play a game and Log a game load the first time they open (a lighter start). -->
                  {#await import("$lib/SettingsView.svelte") then { default: SettingsView }}<SettingsView bind:page={settingsPage} onback={() => go("home")} />{/await}
                {/if}
              </div>
            </TabScope>
          {/if}
        </section>
      {/each}
    {/key}
  </div>

  {#if whole}
    <div class="sheet-map">
      {#each PAGES as id, i (id)}<button style:left="{2 + (i % 3) * 33}vw" style:top="{9 + (i < 3 ? 0 : 38)}vh" onclick={() => (id === tab ? (whole = false) : go(id))}><span>{TABS.find((x) => x.id === id)?.label ?? t.nav.settings}</span></button>{/each}
    </div>
  {/if}

  {#if fab}
    {#if fabOpen}
      <button class="fab-shade" onclick={() => (fabOpen = false)} aria-label={t.common.close}></button>
      <div class="fab-menu">
        {#each fab.items as item (item.label)}
          <button onclick={() => ((fabOpen = false), item.run())}><item.icon size={22} /> {item.label}</button>
        {/each}
      </div>
    {/if}
    <button class="fab" class:open={fabOpen} aria-expanded={fab.items.length > 1 ? fabOpen : undefined} onclick={() => (fab.items.length > 1 ? (fabOpen = !fabOpen) : fab.items[0].run())}>
      <fab.icon size={24} /> <span>{fab.label}</span>
    </button>
  {/if}

  {#if short}
    <!-- Phone sideways: the bottom bar in one row, search and settings at its ends (no app bar). -->
    <nav class="bar glass" bind:this={barEl}>
      <button class="round" onclick={() => (searching = true)} aria-label={t.misc.search}><SearchIcon size={20} /></button>
      <span class="row-tabs">{@render tabs()}</span>
      <button class="round" class:on={tab === "settings"} onclick={() => go("settings")} aria-label={t.nav.settings}><Settings size={20} /></button>
    </nav>
  {:else if mine}
    <nav class="ownbar" bind:this={barEl}><mine.Nav tabs={TABS} {at} dragging={moving} go={(id) => go(id as Tab)} {whole} sheet={showWhole} /></nav>
  {:else if !wide}
    <nav class="bar glass" bind:this={barEl}>{@render tabs()}</nav>
  {/if}
</div>

<svelte:window
  oncontextmenu={(e) => {
    // The web view's own menu (Back, Reload) has no place in an app; it stays for text.
    const text = (e.target as Element | null)?.closest?.("input, textarea, [contenteditable]") || String(getSelection() ?? "");
    if (import.meta.env.PROD && !text) e.preventDefault();
  }}
  onkeydown={(e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      searching = true;
    }
    if (e.key === "F11" && !screen.touch) {
      e.preventDefault();
      import("@tauri-apps/api/window").then(async ({ getCurrentWindow: w }) => w().setFullscreen(!(await w().isFullscreen()))).catch(() => {});
    }
  }}
/>
{#if searching}<Search onclose={() => (searching = false)} onopen={openHit} />{/if}
{#if searchCard}<CardDetailView page="search" oracleId={searchCard} onclose={() => (searchCard = null)} />{/if}

{#if recon.deck !== null}
  {#await import("$lib/ReconView.svelte") then { default: ReconView }}
    {#key recon.deck}
      <ReconView
        deckId={recon.deck}
        onclose={() => (recon.deck = null)}
        onplay={(d) => ((recon.deck = null), (recon.play = d))}
        onchange={() => window.dispatchEvent(new CustomEvent("datachanged"))}
      />
    {/key}
  {/await}
{/if}

{#if play === "setup"}
  <div class="play-setup" use:swipeBack={leaveSetup}>
    {#await import("$lib/PlaySetup.svelte") then { default: PlaySetup }}<PlaySetup opponent={playWith} deck={recon.play} onstart={(t) => ((playWith = null), (recon.play = null), startGame(t))} oncancel={leaveSetup} />{/await}
  </div>
{:else if play === "table" && live}
  {#await import("$lib/PlayTable.svelte") then { default: PlayTable }}
    <PlayTable
      table={live.table}
      skin={tableSkin}
      onleave={(t) => ((live = { table: t, savedAt: Date.now() / 1000 }), (play = null), (recon.play = null), homeVersion++)}
      onend={endGame}
    />
  {/await}
{/if}
{#if resumeAsk && live && !play}
  <ResumeGame
    table={live.table}
    savedAt={live.savedAt}
    oncontinue={() => ((resumeAsk = false), (play = "table"))}
    onend={() => endGame(live!.table)}
    ondiscard={throwAway}
    onlater={() => (resumeAsk = false)}
  />
{/if}
{#if rematch && !play && !logFrom}
  <div class="rematch glass" role="status">
    <span>{t.app.gameLogged}</span>
    <button class="primary" onclick={() => { const game = rematch!; rematch = null; startGame(restart(game)); }}>{t.app.rematch}</button>
    <button class="round" onclick={() => (rematch = null)} aria-label={t.common.close}>×</button>
  </div>
{/if}
{#if logFrom}{#await import("$lib/LogGame.svelte") then { default: LogGame }}<LogGame initial={logFrom} onclose={gameLogged} />{/await}{/if}

<UndoToast />

<style>
  .app {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
  }
  .top {
    position: sticky;
    top: 0;
    z-index: 20;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: calc(10px + env(safe-area-inset-top)) 16px 10px;
    /* Solid behind the title, fading only in its last few pixels. */
    background: linear-gradient(180deg, var(--bg) 82%, transparent);
  }
  /* A deck's own header takes the app bar's place on the phone (DeckView.svelte). */
  :global(body.in-deck) .app:not(.wide) .page.decks .top {
    display: none;
  }
  /* Build, step 2 on the phone: the commander's art header replaces the app bar, as a deck's does. */
  .app:not(.wide) .page.build:has(:global(.bhero:not(.card))) .top {
    display: none;
  }
  .wide .top {
    margin: 14px 20px 0;
    padding: 10px 14px;
    border-radius: calc(20px * var(--rp));
    top: 14px;
    /* Opaque: the glass colour over a solid base. On a tablet, what showed through the see-through
       bar differed from the middle of the window on (lighter or darker right half). */
    background: linear-gradient(var(--glass), var(--glass)), var(--bg2);
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    background: none;
    border: none;
    padding: 0;
    text-align: left;
    min-width: 0;
  }
  .wide .brand {
    width: 240px;
  }
  .logo {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    box-shadow: 0 0 14px var(--glow);
    flex: none;
  }
  .name {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name strong {
    font-size: 17px;
  }
  .name small {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name small.bad {
    color: var(--danger);
  }
  .top > .round {
    margin-left: auto;
  }
  .top > .round.on {
    color: var(--a1);
    border-color: var(--a1);
  }
  /* The tabs' pages, one above the other; only the current one shows (and its neighbour during a swipe). */
  .pages {
    position: fixed;
    inset: 0;
    overflow: hidden;
  }
  .page {
    position: absolute;
    inset: 0;
    overflow-x: hidden;
    overflow-y: auto;
    overscroll-behavior-y: contain;
    visibility: hidden;
    will-change: transform;
  }
  .page.on,
  .page:global(.peek) {
    visibility: visible;
  }
  .content {
    padding: 6px 14px calc(100px + env(safe-area-inset-bottom));
  }
  .mine .content {
    padding-bottom: calc(var(--bottom-h) + 18px + env(safe-area-inset-bottom));
  }
  /* The whole sheet: every page at a third of its size, three across. */
  .whole .page {
    visibility: visible;
    overflow: hidden;
    transform-origin: 0 0;
    transform: translate(calc(2% + (var(--p) - 3 * var(--row)) * 33%), calc(9% + var(--row) * 38%)) scale(0.3);
    outline: 3px solid var(--line-strong);
    transition: transform 0.5s cubic-bezier(0.75, 0, 0.1, 1);
  }
  .whole .page.on {
    outline-color: var(--text);
  }
  .sheet-map button {
    position: fixed;
    z-index: 3;
    width: 30vw;
    height: 34vh;
    padding: 0;
    background: none;
    border: none;
  }
  .sheet-map span {
    position: absolute;
    left: 0;
    right: 0;
    top: 31vh;
  }
  /* Choosing several items: room for the selection bar under the last row. */
  :global(body.picking) .content {
    padding-bottom: calc(240px + env(safe-area-inset-bottom));
  }
  /* Wide: room for Android's navigation bar and a tablet's rounded corners. */
  /* --content-top: where the page's content starts (a deck's side pane stays at that height). */
  .wide .content {
    --content-top: 18px;
    padding: 18px calc(20px + env(safe-area-inset-right)) calc(32px + env(safe-area-inset-bottom)) calc(20px + env(safe-area-inset-left));
  }
  .pc-top {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    z-index: 20;
  }
  .error {
    color: var(--danger);
    padding: 0 16px;
  }
  .play-setup {
    position: fixed;
    inset: 0;
    z-index: 45;
    overflow-y: auto;
    background: radial-gradient(120% 60% at 50% 0%, var(--bg2), var(--bg) 70%) fixed, var(--bg);
  }
  .rematch {
    position: fixed;
    z-index: 30;
    left: 50%;
    bottom: calc(96px + env(safe-area-inset-bottom));
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 8px 8px 16px;
    border-radius: var(--r-pill);
    white-space: nowrap;
  }
  .rematch .round {
    width: 34px;
    height: 34px;
    font-size: 20px;
  }
  .notice {
    position: fixed;
    z-index: 30;
    left: 50%;
    top: 90px;
    transform: translateX(-50%);
    padding: 10px 16px;
    border-radius: calc(14px * var(--rp));
  }

  /* Phone: icon bar at the bottom. */
  .bar {
    position: fixed;
    left: 12px;
    right: 12px;
    bottom: calc(12px + env(safe-area-inset-bottom));
    z-index: 20;
    height: 66px;
    display: flex;
    justify-content: space-around;
    align-items: center;
    border-radius: calc(24px * var(--rp));
    /* Almost opaque: content scrolling underneath must not show through the labels. */
    background: color-mix(in srgb, var(--bg2) 72%, var(--bg));
    opacity: 0.97;
    box-shadow: 0 -6px 24px rgba(0, 0, 0, 0.35);
    padding: 0 6px;
  }
  .tab {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    background: none;
    border: none;
    padding: 4px 0;
    font-size: 11px;
    color: var(--muted);
    /* Each tab is its own small layer, painted in one piece. On a tablet the bar's layer is painted
       as two tiles split at the middle of the window, and the right tile drew the glow of a tab
       crossing that line about twice as strong (the Collection tab, the only one on the line). */
    will-change: transform;
  }
  .tab .ic {
    width: 42px;
    height: 32px;
    border-radius: calc(12px * var(--rs));
    display: grid;
    place-items: center;
    transition: background 0.2s;
  }
  .tab.on {
    color: var(--text);
  }
  .tab.on .ic {
    background: var(--fill);
    color: var(--on-accent);
    box-shadow: 0 0 16px var(--glow);
  }

  /* Middle (tablet): the PC's top bar, narrower: the logo without the name, tighter tabs. */
  .middle .brand {
    width: auto;
  }
  .middle .brand .name {
    display: none;
  }
  .middle .tabs {
    gap: 2px;
  }
  .middle .tab {
    padding: 8px 12px;
    font-size: 14px;
  }
  .middle .content {
    padding: 16px 16px 24px;
  }

  /* Phone sideways: one low row, icon and label side by side, search and settings at the ends. */
  .short .bar {
    height: 52px;
    bottom: calc(8px + env(safe-area-inset-bottom));
    left: calc(10px + env(safe-area-inset-left));
    right: calc(10px + env(safe-area-inset-right));
    justify-content: space-between;
    padding: 0 8px;
    gap: 8px;
  }
  .row-tabs {
    flex: 1;
    display: flex;
    justify-content: center;
    gap: 4px;
  }
  .short .tab {
    flex: none;
    flex-direction: row;
    gap: 8px;
    padding: 6px 14px;
    border-radius: var(--r-pill);
    font-size: 14px;
  }
  .short .tab .ic {
    width: auto;
    height: auto;
    background: none !important;
    box-shadow: none !important;
    color: inherit;
  }
  .short .tab.on {
    background: var(--fill);
    color: var(--on-accent);
    box-shadow: 0 0 14px var(--glow);
  }
  .short .bar .round {
    width: 40px;
    height: 40px;
  }
  .short .bar .round.on {
    color: var(--a1);
    border-color: var(--a1);
  }
  .short .content {
    --content-top: calc(10px + env(safe-area-inset-top));
    padding: calc(10px + env(safe-area-inset-top)) calc(16px + env(safe-area-inset-right)) calc(76px + env(safe-area-inset-bottom))
      calc(16px + env(safe-area-inset-left));
  }

  /* PC: the same tabs in the top bar, icon and label side by side. */
  .tabs {
    flex: 1;
    display: flex;
    justify-content: center;
    gap: 6px;
  }
  .wide .tab {
    flex: none;
    flex-direction: row;
    gap: 8px;
    padding: 8px 16px;
    border-radius: var(--r-pill);
    font-size: 15px;
  }
  .wide .tab .ic {
    width: auto;
    height: auto;
    background: none !important;
    box-shadow: none !important;
    color: inherit;
  }
  .wide .tab.on {
    background: var(--fill);
    color: var(--on-accent);
    box-shadow: 0 0 14px var(--glow);
  }
</style>
