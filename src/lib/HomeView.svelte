<script lang="ts">
  // Home (round 6 final, round 20 for the PC, Play a game from round 35): collection bar, most played
  // decks (the front one colours the app and is the backdrop), recently played, quick actions,
  // your games, Pending.
  import { cn } from "$lib/cardnames.svelte";
  import { onDataChanged } from "$lib/undo.svelte";
  import { onMount } from "svelte";
  import Swords from "@lucide/svelte/icons/swords";
  import Hammer from "@lucide/svelte/icons/hammer";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import Heart from "@lucide/svelte/icons/heart";
  import ScanLine from "@lucide/svelte/icons/scan-line";
  import Play from "@lucide/svelte/icons/play";
  import Trophy from "@lucide/svelte/icons/trophy";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import { stillMotion } from "$lib/prefs.svelte";
  import { cardImage, games, home, keep, type Game, openUrl, refreshWishPrices, remember, type HomeData, type HomeDeck } from "$lib/api";
  import TrendingDown from "@lucide/svelte/icons/trending-down";
  import { euros as euros2 } from "$lib/euros";
  import { BAR } from "$lib/grouping";
  import { locale, t } from "$lib/i18n";
  import { fabs } from "$lib/fab.svelte";
  import { showCommander, refreshMostPlayed } from "$lib/theme.svelte";
  import { sync } from "$lib/sync.svelte";
  import Hex from "$lib/Hex.svelte";
  import { deckStyle, theme } from "$lib/theme.svelte";
  import { readiness } from "$lib/moon";
  import Pips from "$lib/Pips.svelte";
  import { RESULT_LABEL, relativeDay } from "$lib/when";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import { pullRefresh, THRESHOLD } from "$lib/pull";
  import { press } from "$lib/press";
  import DeckMenu from "$lib/DeckMenu.svelte";
  import { screen } from "$lib/size.svelte";
  import { own } from "$lib/own/own.svelte";
  import DeckRows from "$lib/own/DeckRows.svelte";
  import { resultsByDeck } from "$lib/own/tools";

  type Tab = "collection" | "decks" | "build" | "lists" | "import" | "settings";
  let {
    go,
    onplay,
    opendeck,
    wide = false,
    live = false,
  }: {
    go: (tab: Tab) => void;
    onplay: () => void;
    /** Opens a deck in the Decks tab (on its sub-tab `sub`, else where it was). */
    opendeck: (id: number, sub?: string) => void;
    wide?: boolean;
    live?: boolean;
  } = $props();
  // Long press on a deck (right click on the PC): its menu.
  let held = $state<HomeDeck | null>(null);
  // Tablet ("middle") and phone sideways ("short") arrange the same parts differently (round 37).
  const middle = $derived(screen.size === "middle");
  const short = $derived(screen.size === "short");

  let data = $state<HomeData | null>(null);
  let error = $state("");
  let logging = $state(false);
  let scanning = $state(false);
  let front = $state(0);
  // Game history opens inside Home (remembered, like the open deck).
  let history = $state<boolean>(remember("homeHistory", false));
  $effect(() => keep("homeHistory", history));
  // "Recently played": the deck whose latest game is shown (null: the whole history).
  let latestOf = $state<number | null>(null);

  // A design of its own draws the decks and "Play a game" itself (lib/own); it also shows each deck's games.
  const mine = $derived(screen.size === "short" ? null : own.set);
  const show = (id: number) => void (front = Math.max(0, panels.findIndex((d) => d.id === id)));
  let played = $state.raw<Game[]>([]);
  $effect(() => {
    void data;
    if (mine) games().then((g) => (played = g)).catch(() => {});
  });
  const results = $derived(resultsByDeck(played));

  async function load() {
    try {
      data = await home();
    } catch (e) {
      error = String(e);
    }
  }
  onMount(load);
  // Pull down at the top: sync (once a server is set), the wishlist's prices again, Home again.
  let pulled = $state(0);
  let refreshing = $state(false);
  let pullNote = $state("");
  async function refresh() {
    refreshing = true;
    pullNote = "";
    try {
      await sync.run();
      const n = await refreshWishPrices(true).catch(() => 0);
      await load();
      pullNote = sync.error && sync.enabled ? t.home.syncFailed : n ? t.home.pricesUpdated : t.home.upToDate;
    } finally {
      refreshing = false;
      setTimeout(() => (pullNote = ""), 1800);
    }
  }
  // Once a day: the wishlist's prices, quietly (no network, no notice: nothing happens).
  onMount(() => {
    refreshWishPrices()
      .then((n) => {
        if (n) load();
      })
      .catch(() => {});
  });

  const byId = (id: number) => data?.decks.find((d) => d.id === id);
  // Every real deck (planned ones left out): the most played first, then the others by name.
  const panels = $derived.by(() => {
    if (!data) return [];
    const played = data.most_played.map(byId).filter((d): d is HomeDeck => !!d && !d.planned);
    const rest = data.decks.filter((d) => !d.planned && !played.includes(d));
    return [...played, ...rest];
  });
  // Tablet sideways and PC: three at a time, ‹ › move by three.
  const page = (dir: number) => toPanel(Math.max(0, Math.min(panels.length - 1, front + 3 * dir)));
  // Dots like a photo carousel: at most 7, sliding with the deck in front; the ones at the edges of
  // the window shrink when more decks lie beyond them.
  const DOTS = 7;
  const dotStart = $derived(Math.max(0, Math.min(panels.length - DOTS, front - Math.floor(DOTS / 2))));
  const dotSize = (i: number) => {
    const n = panels.length;
    if (n <= DOTS) return "";
    const fromStart = i - dotStart, fromEnd = dotStart + DOTS - 1 - i;
    const edge = (k: number, more: boolean) => (!more ? "" : k === 0 ? "tiny" : k === 1 ? "small" : "");
    return edge(fromStart, dotStart > 0) || edge(fromEnd, dotStart + DOTS < n);
  };
  const recent = $derived(
    (data?.recently_played ?? [])
      .map(byId)
      .filter((d): d is HomeDeck => !!d)
      .slice(0, wide ? 6 : 3),
  );
  const frontDeck = $derived(panels[front] ?? panels[0] ?? null);

  // The panel in front colours the app while Home is on screen.
  $effect(() => {
    const d = frontDeck;
    showCommander(d?.commanders[0]?.scryfall_id ?? null, d?.accent ?? null);
    return () => showCommander(null);
  });

  let strip: HTMLElement | undefined = $state();
  function onScroll() {
    if (!strip) return;
    const first = strip.firstElementChild as HTMLElement | null;
    if (!first) return;
    const step = ((first.nextElementSibling as HTMLElement | null)?.offsetLeft ?? first.offsetLeft + first.offsetWidth) - first.offsetLeft;
    front = Math.max(0, Math.min(panels.length - 1, Math.round(strip.scrollLeft / step)));
  }
  // Scrolls only the strip (scrollIntoView could move the page too).
  function toPanel(i: number) {
    const el = strip?.children[i] as HTMLElement | undefined;
    if (!strip || !el) return;
    const pad = parseFloat(getComputedStyle(strip).scrollPaddingLeft) || 0;
    const left = strip.scrollLeft + el.getBoundingClientRect().left - strip.getBoundingClientRect().left - pad;
    strip.scrollTo({ left, behavior: stillMotion() ? "auto" : "smooth" });
  }

  function openDeck(id: number) {
    opendeck(id);
  }


  const winRate = (d: HomeDeck) => (d.record.games ? Math.round((100 * d.record.wins) / d.record.games) : null);
  const euros = (n: number) => n.toLocaleString(locale, { maximumFractionDigits: 0 }) + " €";
  const count = (n: number) => n.toLocaleString(locale);


  // "Last 20 games": a running score (win +1, loss −1), drawn as a smooth line.
  const spark = $derived.by(() => {
    const last = data?.games.last ?? [];
    if (last.length < 2) return null;
    let v = 0;
    const pts = [0, ...last.map((r) => (v += r === "win" ? 1 : r === "loss" ? -1 : 0))];
    const lo = Math.min(...pts),
      hi = Math.max(...pts);
    const W = 300,
      H = 70,
      pad = 8;
    const xy = pts.map((p, i) => [pad + (i * (W - 2 * pad)) / (pts.length - 1), hi === lo ? H / 2 : pad + ((hi - p) * (H - 2 * pad)) / (hi - lo)]);
    let d = `M${xy[0][0]},${xy[0][1]}`;
    for (let i = 1; i < xy.length; i++) {
      const [x0, y0] = xy[i - 1],
        [x1, y1] = xy[i];
      const mx = (x0 + x1) / 2;
      d += ` C${mx},${y0} ${mx},${y1} ${x1},${y1}`;
    }
    return { d, end: xy[xy.length - 1], W, H };
  });
  const streak = $derived.by(() => {
    const s = data?.games.streak;
    if (!s || s[1] < 2) return null;
    return { text: t.home.streak(s[1], s[0]), kind: s[0] };
  });
  const pending = $derived.by(() => {
    if (!data) return [];
    const items: { label: string; sub: string; act: () => void }[] = [];
    if (data.proxies_to_print) items.push({ label: t.home.proxiesToPrint, sub: t.home.ticked(data.proxies_to_print), act: () => (keep("listsTab", "proxies"), go("lists")) });
    if (data.shared_to_sort) items.push({ label: t.home.sharedCards, sub: t.home.toSortOut(data.shared_to_sort), act: () => go("import") });
    if (sync.conflicts) items.push({ label: t.home.sync, sub: t.home.conflicts(sync.conflicts), act: () => go("settings") });
    if (data.nemesis) items.push({ label: t.home.nemesis, sub: t.home.nemesisWins(data.nemesis.name, data.nemesis.their_wins), act: () => (keep("listsTab", "opponents"), go("lists")) });
    return items;
  });

  async function logged(saved: boolean) {
    logging = false;
    if (saved) {
      await load();
      refreshMostPlayed();
    }
  }
  // Undo changed the data: show it again.
  onMount(() => onDataChanged(load));

  // Material's floating button.
  $effect(() => {
    fabs.home = data && !history && !logging && !scanning ? { label: live ? t.home.continueGame : t.home.playGame, icon: Play, items: [{ label: "", icon: Play, run: onplay }] } : null;
    return () => (fabs.home = null);
  });
</script>

{#if history}
  {#await import("$lib/GameHistory.svelte") then { default: GameHistory }}<GameHistory {wide} {latestOf} onback={() => ((history = false), (latestOf = null), load())} />{/await}
{:else}
{#if frontDeck?.commanders[0] && !mine}
  <div class="backdrop" aria-hidden="true">
    <img src={cardImage(frontDeck.commanders[0].scryfall_id, "art_crop")} alt="" />
  </div>
{/if}

<div class="pull" class:spin={refreshing} class:back={pulled === 0} style:--d="{pulled}px" style:--k={Math.min(1, pulled / THRESHOLD)} aria-hidden={!refreshing}>
  <span class="pull-dot"><RefreshCw size={20} /></span>
</div>
{#if pullNote}<p class="pull-note" role="status">{pullNote}</p>{/if}
<!-- A design's own Home (lib/own): above everything on the phone, in the wide column elsewhere. -->
{#snippet ownHome()}
  {#if mine && frontDeck}
      <mine.Home
        decks={panels}
        sel={frontDeck.id}
        select={show}
        open={openDeck}
        hold={(d) => (held = d)}
        play={onplay}
        {live}
        scan={() => (scanning = true)}
        log={() => (logging = true)}
        history={() => ((latestOf = frontDeck.id), (history = true))}
        {results}
      />
  {/if}
{/snippet}
<div class="home" class:wide class:middle class:short class:pulling={pulled > 0} class:back={pulled === 0} style:--d="{pulled}px" use:pullRefresh={{ onpull: (d) => (pulled = d), onrefresh: refresh }}>
  {#if error}<p class="error">{error}</p>{/if}
  {#if data}
    {#if !wide}{@render ownHome()}{/if}
    <div class="main-col">
      {#if wide && mine && frontDeck}
        <section class="a-own">
          {@render ownHome()}
          {#if !mine.pool && panels.length > 1}<div class="own picks"><DeckRows compact decks={panels} on={frontDeck.id} open={show} hold={(d) => (held = d)} /></div>{/if}
        </section>
      {/if}
      {#if !mine || wide}
      <section class="collection a-coll">
        <button class="title-row" onclick={() => go("collection")}>
          <h2>{t.home.collection}</h2>
          <span class="muted">{t.home.cardsAndValue(count(data.collection.cards), euros(data.collection.value))}</span>
        </button>
        <div class="bar" role="img" aria-label={t.home.byColour}>
          {#each data.collection.colors.filter(([, n]) => n > 0) as [c, n] (c)}
            <span style:flex-grow={n} style:background={BAR[c]} title="{t.colours[c]}: {n}"></span>
          {/each}
        </div>
      </section>
      {/if}

      {#if panels.length && mine}{:else if panels.length}
        <section class="a-most">
          <div class="most-head">
            <h3 class="label">{data.most_played.length ? t.home.decksMostPlayed : t.home.yourDecks}</h3>
            {#if (wide || short) && panels.length > 3}
              <span class="pager">
                <button class="round small" onclick={() => page(-1)} aria-label={t.home.previousDecks}><ChevronLeft size={16} /></button>
                <button class="round small" onclick={() => page(1)} aria-label={t.home.nextDecks}><ChevronRight size={16} /></button>
              </span>
            {/if}
          </div>
          <div class="panels" bind:this={strip} onscroll={onScroll}>
            {#each panels as d, i (d.id)}
              <button class="panel glass" style={deckStyle(d.commanders[0]?.scryfall_id, d.accent, readiness(d))} class:front={i === front} use:press={() => (held = d)} onclick={() => openDeck(d.id)}>
                {#if d.commanders[0]}<img src={cardImage(d.commanders[0].scryfall_id, "art_crop")} alt="" />{/if}
                <span class="panel-top">
                  {#if winRate(d) !== null}<span class="pill rate">{t.home.winsPct(winRate(d) ?? 0)}</span>{/if}
                  <Hex n={d.bracket} size={30} />
                </span>
                <span class="panel-name">
                  <strong>{d.name}</strong>
                  <small>{d.record.games ? t.common.games(d.record.games) : t.common.cards(d.cards)}</small>
                </span>
              </button>
            {/each}
          </div>
          {#if panels.length > 1 && !wide && !short}
            <div class="dots">
              {#each panels.slice(dotStart, dotStart + DOTS) as d, k (d.id)}
                {@const i = dotStart + k}
                <button class="{dotSize(i)}" class:on={i === front} onclick={() => toPanel(i)} aria-label={t.home.show(d.name)}></button>
              {/each}
            </div>
          {/if}
        </section>
      {:else}
        <p class="glass empty">{t.home.noDecks} <button class="link" onclick={() => go("import")}>{t.home.importDeck}</button> {t.home.or} <button class="link" onclick={() => go("build")}>{t.home.buildOne}</button>.</p>
      {/if}

      {#if recent.length}
        <section class="a-recent">
          <div class="sec">
            <h2>{t.home.recentlyPlayed}</h2>
            <button class="link muted" onclick={() => ((latestOf = null), (history = true))}>{t.home.allGames}</button>
          </div>
          <div class="rows">
            {#each recent as d (d.id)}
              <button class="row glass" style={deckStyle(d.commanders[0]?.scryfall_id, d.accent, readiness(d))} use:press={() => (held = d)} onclick={() => ((latestOf = d.id), (history = true))}>
                {#if d.commanders[0]}<img src={cardImage(d.commanders[0].scryfall_id, "art_crop")} alt="" loading="lazy" />{/if}
                <span class="row-text">
                  <strong>{d.name}</strong>
                  <small class="muted">
                    {relativeDay(d.record.last_played ?? 0)} ·
                    <span class={d.record.last_result}>{RESULT_LABEL[d.record.last_result ?? "draw"]}</span> · {t.home.players(d.record.last_players ?? 0)}
                  </small>
                </span>
                <span class="row-hex"><Hex n={d.bracket} size={46} /></span>
              </button>
            {/each}
          </div>
        </section>
      {/if}
    </div>

    <div class="side-col">
      <section class="games glass a-games">
        <div class="sec in">
          <h2>{t.home.yourGames}</h2>
          <button class="pill" onclick={() => ((latestOf = null), (history = true))}><Trophy size={14} /> {t.home.gamesLink(data.games.games)}</button>
        </div>
        {#if data.games.games}
          <div class="figures">
            <span><small class="muted">{t.home.winRate}</small><b>{Math.round((100 * data.games.wins) / data.games.games)}%</b></span>
            <span><small class="muted">{t.home.thisMonth}</small><b>{data.games.this_month}</b></span>
            <span><small class="muted">{t.home.decks}</small><b>{data.games.decks}</b></span>
          </div>
          {#if spark}
            <div class="spark-head">
              <small class="muted">{t.home.lastGames(data.games.last.length)}</small>
              {#if streak}<small class={streak.kind}>{streak.kind === "win" ? "↑" : streak.kind === "loss" ? "↓" : ""} {streak.text}</small>{/if}
            </div>
            <svg viewBox="0 0 {spark.W} {spark.H}" class="spark" aria-label={t.home.sparkLabel}>
              <path d={spark.d} />
              <line x1={spark.end[0]} x2={spark.end[0]} y1={spark.end[1]} y2={spark.H} />
              <circle cx={spark.end[0]} cy={spark.end[1]} r="5" />
            </svg>
          {/if}
        {:else}
          <p class="muted">{t.home.noGames}</p>
        {/if}
      </section>

      <section class="actions-sec a-actions">
        <h2 class="sec-title">{t.home.quickActions}</h2>
        {#if !mine || !frontDeck}<button class="play primary" onclick={onplay}><Play size={20} /> {live ? t.home.continueGame : t.home.playGame}</button>{/if}
        <div class="actions">
          <button class="action glass across" onclick={() => (scanning = true)}>
            <span class="ic"><ScanLine size={40} /></span>
            <strong>{t.scan.title}</strong>
            <small class="muted">{t.scan.scanInto}</small>
          </button>
          <button class="action glass" onclick={() => (logging = true)}>
            <span class="ic"><Swords size={40} /></span>
            <strong>{t.home.logGame}</strong>
            <small class="muted">{t.home.logged(data.games.games)}</small>
          </button>
          <button class="action glass" onclick={() => go("build")}>
            <span class="ic"><Hammer size={40} /></span>
            <strong>{short ? t.home.newDeck : t.home.buildNewDeck}</strong>
            <small class="muted">{t.home.commanders(data.owned_commanders)}</small>
          </button>
          <button class="action glass" onclick={() => go("decks")}>
            {#if data.missing_preview.length}
              <span class="fan">
                {#each data.missing_preview as id, i (id)}<img src={cardImage(id, "small")} alt="" style:--i={i - (data.missing_preview.length - 1) / 2} loading="lazy" />{/each}
              </span>
            {:else}
              <span class="ic"><CircleCheck size={40} /></span>
            {/if}
            <strong>{short ? t.home.missingShort : t.home.cardsMissing}</strong>
            <small class="muted">{data.missing_cards ? t.home.missingIn(data.missing_cards, data.missing_decks) : t.common.none}</small>
          </button>
          <button class="action glass" onclick={() => (keep("listsTab", "wishlist"), go("lists"))}>
            {#if data.wishlist_preview.length}
              <span class="fan">
                {#each data.wishlist_preview as id, i (id)}<img src={cardImage(id, "small")} alt="" style:--i={i - (data.wishlist_preview.length - 1) / 2} loading="lazy" />{/each}
              </span>
            {:else}
              <span class="ic"><Heart size={40} /></span>
            {/if}
            <strong>{t.home.wishlist}</strong>
            <small class="muted">{data.wishlist_cards ? `${data.wishlist_cards}${data.wishlist_value ? ` · ${t.home.about(euros(data.wishlist_value))}` : ""}` : t.home.empty}</small>
          </button>
        </div>
      </section>

      {#if data.price_drops.length}
        <section class="pending-sec a-drops">
          <h2 class="sec-title">{t.home.priceDrops} <small class="muted">{t.home.wishlistNote}</small></h2>
          <div class="drops">
            {#each data.price_drops.slice(0, 4) as d (d.oracle_id)}
              <button class="drop glass" onclick={() => openUrl(d.cardmarket_url).catch((e) => (error = String(e)))}>
                <img src={cardImage(d.scryfall_id, "art_crop")} alt="" loading="lazy" />
                <span class="drop-txt">
                  <strong>{cn(d.name, d.oracle_id)}</strong>
                  <small class="muted">{t.home.usually(euros2(d.price), euros2(d.average))}</small>
                </span>
                <span class="drop-pct"><TrendingDown size={15} /> {d.percent} %</span>
              </button>
            {/each}
            {#if data.price_drops.length > 4}
              <button class="more" onclick={() => (keep("listsTab", "wishlist"), go("lists"))}>{t.home.moreOnWishlist(data.price_drops.length - 4)}</button>
            {/if}
          </div>
        </section>
      {/if}

      {#if pending.length}
        <section class="pending-sec a-pending">
          <h2 class="sec-title">{t.home.pending}</h2>
          <div class="pending">
            {#each pending as p (p.label)}
              <button class="glass" onclick={p.act}><strong>{p.label}</strong><small class="muted">{p.sub}</small></button>
            {/each}
          </div>
        </section>
      {/if}
    </div>
  {/if}
</div>

{/if}

{#if scanning}{#await import("$lib/ScanView.svelte") then { default: ScanView }}<ScanView onclose={() => (scanning = false)} ondone={(m) => ((scanning = false), (pullNote = m), load())} />{/await}{/if}
{#if logging}{#await import("$lib/LogGame.svelte") then { default: LogGame }}<LogGame onclose={logged} />{/await}{/if}
{#if held}
  <DeckMenu deck={held} onopen={(sub) => (opendeck(held!.id, sub), (held = null))} onclose={() => (held = null)} onlogged={load} />
{/if}

<style>
  /* Pull to refresh: a round button coming down from under the bar, turning with the pull, then spinning. */
  .pull {
    position: fixed;
    z-index: 5;
    left: 50%;
    top: calc(env(safe-area-inset-top) + 58px);
    transform: translate(-50%, calc(var(--d) - 48px));
    opacity: var(--k);
    pointer-events: none;
  }
  .pull.back {
    transition:
      transform 260ms cubic-bezier(0.2, 0.8, 0.2, 1),
      opacity 200ms;
  }
  .pull-dot {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    background: var(--bg2);
    border: 1px solid var(--edge);
    color: var(--a1);
    box-shadow: var(--shadow);
    transform: rotate(calc(var(--k) * 270deg));
  }
  .pull.spin .pull-dot {
    animation: turn 800ms linear infinite;
  }
  @keyframes turn {
    to {
      transform: rotate(360deg);
    }
  }
  .pull-note {
    position: fixed;
    z-index: 5;
    left: 50%;
    top: calc(env(safe-area-inset-top) + 66px);
    transform: translateX(-50%);
    margin: 0;
    padding: 6px 14px;
    border-radius: var(--r-pill);
    background: var(--bg2);
    border: 1px solid var(--edge);
    font-size: 13px;
    animation: rise-note 200ms ease;
  }
  @keyframes rise-note {
    from {
      opacity: 0;
      transform: translate(-50%, -8px);
    }
  }
  .home.pulling {
    transform: translateY(calc(var(--d) * 0.6));
  }
  .home.back {
    transition: transform 260ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .drops {
    display: grid;
    gap: 8px;
  }
  .drop {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px 6px 6px;
    border-radius: calc(14px * var(--rp));
    text-align: left;
    color: var(--text);
    cursor: pointer;
  }
  .drop img {
    width: 56px;
    height: 40px;
    border-radius: calc(10px * var(--rs));
    object-fit: cover;
    flex: none;
  }
  .drop-txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .drop-txt strong {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .drop-txt small {
    font-size: 12px;
  }
  .drop-pct {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--good);
    font-weight: 700;
    white-space: nowrap;
  }
  .more {
    background: none;
    border: none;
    color: var(--a1);
    text-align: left;
    padding: 2px 0;
    cursor: pointer;
  }
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: -1;
    overflow: hidden;
  }
  .backdrop img {
    width: 100%;
    height: 70vh;
    object-fit: cover;
    filter: blur(2px);
    opacity: 0.55;
  }
  /* The PC app on Linux: no live blur (redone on every change there). */
  :global(html.webkitgtk) .backdrop img {
    filter: none;
  }
  .backdrop::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, var(--scrim1) 0%, var(--scrim2) 45%, var(--bg) 70%);
  }
  .home {
    max-width: 760px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .home.wide {
    max-width: 1320px;
    display: grid;
    grid-template-columns: minmax(0, 1.7fr) minmax(320px, 1fr);
    gap: 24px;
    align-items: start;
  }
  /* Tablet and phone sideways (round 37): one grid of the same parts, the columns melted into it. */
  .home.middle,
  .home.short {
    display: grid;
    gap: 0 16px;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    align-items: start;
  }
  .home.middle .main-col,
  .home.middle .side-col,
  .home.short:not(.wide) .main-col,
  .home.short:not(.wide) .side-col {
    display: contents;
  }
  .a-own {
    grid-area: own;
    --own-x: 0px;
    min-width: 0;
  }
  .picks {
    margin-top: 12px;
  }
  .home.middle:has(.a-own) {
    grid-template-areas: "own own" "coll coll" "actions actions" "recent recent" "games pending" "drops drops";
  }
  .a-coll {
    grid-area: coll;
  }
  .a-most {
    grid-area: most;
  }
  .a-recent {
    grid-area: recent;
  }
  .a-games {
    grid-area: games;
  }
  .a-actions {
    grid-area: actions;
  }
  .a-drops {
    grid-area: drops;
  }
  .a-pending {
    grid-area: pending;
  }
  /* Tablet: collection, most played 3 across, quick actions in a row, recently played 2 across, then
     Your games and Pending side by side. */
  .home.middle {
    grid-template-areas: "coll coll" "most most" "actions actions" "recent recent" "games pending" "drops drops";
  }
  .home.middle .actions,
  .home.short .actions {
    grid-template-columns: repeat(5, 1fr);
  }
  .home.middle .across,
  .home.short .across {
    grid-column: auto;
  }
  .home.middle .action,
  .home.short .action {
    min-height: 120px;
  }
  .home.middle .rows {
    grid-template-columns: repeat(2, 1fr);
  }
  .home.middle .pending {
    flex-direction: column;
  }
  /* Phone sideways: most played beside recently played, quick actions under it, the rest further down. */
  .home.short {
    max-width: none;
    grid-template-areas: "most recent" "most actions" "games pending" "drops drops" "coll coll";
  }
  .home.short .panels {
    margin: 0;
    padding: 0;
    scroll-padding-inline: 0;
  }
  .home.short .panel {
    flex: 0 0 calc((100% - 24px) / 3);
    width: auto;
    max-width: none;
    aspect-ratio: 0.55;
  }
  .home.short .rows {
    grid-template-columns: 1fr;
    gap: 8px;
  }
  .home.short .a-recent .rows .row:nth-child(n + 4) {
    display: none;
  }
  .home.short .pending {
    flex-direction: column;
  }
  .home.short .a-most,
  .home.short .a-recent {
    margin-bottom: 10px;
  }
  .home.short .a-actions .sec-title,
  .home.short .a-most .label {
    display: none;
  }
  .home.short .play {
    padding: 10px;
    margin-bottom: 8px;
  }
  .home.short .action {
    min-height: 96px;
    padding: 10px 6px;
  }
  .home.short .fan {
    min-height: 50px;
  }
  .home.short .fan img {
    width: 36px;
  }
  section {
    margin-bottom: 18px;
  }
  h2 {
    font-size: 20px;
    margin: 0;
  }
  .title-row {
    width: 100%;
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    background: none;
    border: none;
    padding: 0 2px;
  }
  .title-row span {
    font-size: 14px;
  }
  .bar {
    display: flex;
    gap: 5px;
    margin-top: 10px;
    height: 9px;
  }
  .bar span {
    border-radius: calc(5px * var(--rs));
    min-width: 8px;
  }
  .label {
    font-size: 14px;
    font-weight: 400;
    color: var(--muted);
    margin: 0 4px 8px;
  }
  .panels {
    display: flex;
    gap: 12px;
    overflow-x: auto;
    scroll-snap-type: x mandatory;
    scrollbar-width: none;
    margin: 0 -14px;
    padding: 0 14px;
    scroll-padding-inline: 14px;
  }
  .wide .panels {
    margin: 0;
    padding: 0;
    scroll-padding-inline: 0;
  }
  .panel {
    position: relative;
    flex: none;
    width: 62vw;
    max-width: 280px;
    aspect-ratio: 0.8;
    padding: 0;
    overflow: hidden;
    scroll-snap-align: start;
    text-align: center;
    border-radius: calc(22px * var(--rp));
  }
  .wide .panel {
    flex: 0 0 calc((100% - 24px) / 3);
    width: auto;
    max-width: none;
    aspect-ratio: 0.95;
  }
  .panel img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .panel::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, transparent 40%, rgba(5, 8, 20, 0.85) 92%);
  }
  .panel-top {
    position: absolute;
    z-index: 1;
    top: 12px;
    left: 12px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }
  .rate {
    background: var(--fill);
    color: var(--on-accent);
    border: none;
  }
  .panel-name {
    position: absolute;
    z-index: 1;
    left: 0;
    right: 0;
    bottom: 18px;
    display: flex;
    flex-direction: column;
    color: #fff;
  }
  .panel-name strong {
    font-size: 24px;
    font-weight: 600;
  }
  .panel-name small {
    opacity: 0.75;
    font-size: 14px;
  }
  .most-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .pager {
    display: flex;
    gap: 6px;
  }
  .pager .round {
    width: 32px;
    height: 32px;
  }
  .dots {
    display: flex;
    justify-content: center;
    gap: 6px;
    margin-top: 10px;
  }
  .dots button {
    width: 7px;
    height: 7px;
    padding: 0;
    border: none;
    border-radius: 4px;
    background: var(--faint);
  }
  .dots button {
    transition:
      width 0.2s,
      transform 0.2s;
  }
  .dots button.small {
    transform: scale(0.7);
  }
  .dots button.tiny {
    transform: scale(0.45);
  }
  .dots button.on {
    width: 22px;
    background: var(--a1);
  }
  .sec {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin: 4px 2px 10px;
  }
  .sec.in {
    margin: 0 0 12px;
    align-items: center;
  }
  .sec-title {
    margin: 4px 2px 10px;
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--a1);
    text-decoration: underline;
  }
  .link.muted {
    color: var(--muted);
    text-decoration: none;
  }
  .rows {
    display: grid;
    gap: 10px;
  }
  /* Three across, fewer in a narrow window: the name and the bracket need their room. */
  .wide .rows {
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
  }
  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0;
    height: 68px;
    overflow: hidden;
    border-radius: calc(16px * var(--rp));
    text-align: left;
  }
  .wide .row {
    height: 84px;
  }
  .row img {
    width: 84px;
    height: 100%;
    object-fit: cover;
    -webkit-mask-image: linear-gradient(90deg, #000 70%, transparent);
    mask-image: linear-gradient(90deg, #000 70%, transparent);
  }
  .row-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .row-text strong {
    font-size: 17px;
    font-weight: 600;
  }
  .row-text small {
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .row-hex {
    align-self: stretch;
    display: grid;
    place-items: center;
    width: 64px;
  }
  .win {
    color: var(--win);
  }
  .loss {
    color: var(--danger);
  }
  .games {
    padding: 18px;
  }
  /* Phone: Quick actions come before Your games (round 6); the PC keeps Your games on top (round 20). */
  .home:not(.wide) .side-col {
    display: flex;
    flex-direction: column;
  }
  .home:not(.wide) .games {
    order: 2;
  }
  .home:not(.wide) .actions-sec {
    order: 1;
  }
  .home:not(.wide) .pending-sec {
    order: 3;
  }
  .figures {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    border: 1px solid var(--edge);
    border-radius: calc(16px * var(--rp));
    padding: 10px 16px;
    background: var(--glass-strong);
  }
  .figures span {
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .figures b {
    font-size: 22px;
    font-weight: 600;
  }
  .spark-head {
    display: flex;
    justify-content: space-between;
    margin: 14px 2px 0;
  }
  .spark {
    width: 100%;
    height: 80px;
    overflow: visible;
  }
  .spark path {
    fill: none;
    stroke: var(--a1);
    stroke-width: 3;
    stroke-linecap: round;
  }
  .spark line {
    stroke: var(--muted);
    stroke-dasharray: 3 3;
  }
  .spark circle {
    fill: #fff;
    stroke: var(--a1);
    stroke-width: 2;
  }
  .play {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 15px 0;
    border-radius: calc(18px * var(--rp));
    font-size: 17px;
    font-weight: 600;
    margin-bottom: 12px;
  }
  .actions {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .action {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 16px 8px 14px;
    border-radius: calc(20px * var(--rp));
    min-height: 150px;
    justify-content: flex-end;
  }
  /* Five actions in two columns: this one takes a whole row. */
  .across {
    grid-column: 1 / -1;
  }
  .action strong {
    font-weight: 600;
    font-size: 15px;
    margin-top: 10px;
  }
  .action small {
    font-size: 12px;
  }
  .ic {
    color: var(--a1);
    filter: drop-shadow(0 0 10px var(--glow));
    flex: 1;
    display: grid;
    place-items: center;
  }
  .fan {
    position: relative;
    flex: 1;
    width: 100%;
    min-height: 74px;
  }
  .fan img {
    position: absolute;
    left: 50%;
    bottom: 0;
    width: 50px;
    border-radius: 4px;
    box-shadow: 0 4px 10px rgba(0, 0, 0, 0.45);
    transform: translateX(calc(-50% + var(--i) * 30px)) rotate(calc(var(--i) * 9deg));
    transform-origin: bottom center;
  }
  .pending {
    display: flex;
    gap: 10px;
    overflow-x: auto;
  }
  .wide .pending {
    flex-direction: column;
  }
  .pending button {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    padding: 12px 16px;
    border-radius: calc(16px * var(--rp));
    min-width: 150px;
  }
  .empty {
    padding: 16px;
  }
  .error {
    color: var(--danger);
  }
</style>
