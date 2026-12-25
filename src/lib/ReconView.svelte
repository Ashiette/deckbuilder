<script lang="ts">
  // Recon: an instrument for building a deck (round 45, `shots/mockups/round45/recon.html`). One radar with
  // every card on it and five lenses; each line and figure lights the cards it speaks of; a change can be
  // tried (cards out, cards in), and everything is calculated again before it is kept or dropped. What it
  // calculates is in lib/recon.ts. Always dark, whatever design the app wears.
  import { onMount, tick, untrack } from "svelte";
  import X from "@lucide/svelte/icons/x";
  import Swords from "@lucide/svelte/icons/swords";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Layers from "@lucide/svelte/icons/layers";
  import Chart from "@lucide/svelte/icons/chart-column";
  import Target from "@lucide/svelte/icons/target";
  import Droplet from "@lucide/svelte/icons/droplet";
  import Arrows from "@lucide/svelte/icons/arrow-left-right";
  import { addToWishlist, bringHere, cardFacts, cardImage, deckList, deckStats, deckSuggestions, deckView, keep, keepTrial, places, remember, type CardFacts, type DeckView, type HomeDeck, type Place, type SlotView, type Suggestion } from "$lib/api";
  import { BACK, backable } from "$lib/back";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import { cn } from "$lib/cardnames.svelte";
  import { euros } from "$lib/euros";
  import { locale, t } from "$lib/i18n";
  import ManaCost from "$lib/ManaCost.svelte";
  import { readiness } from "$lib/moon";
  import { stillMotion } from "$lib/prefs.svelte";
  import { portal } from "$lib/portal";
  import * as R from "$lib/recon";
  import ReconRadar from "$lib/ReconRadar.svelte";
  import { swaps } from "$lib/swaps";
  import { onDataChanged } from "$lib/undo.svelte";

  let { deckId, onclose, onplay, onchange }: { deckId: number; onclose: () => void; onplay: (deck: number) => void; /** The deck's list or its cards changed. */ onchange: () => void } = $props();
  const tr = t.recon;
  const LENS_ICON = { cards: Layers, curve: Chart, roles: Target, mana: Droplet, swaps: Arrows };

  // svelte-ignore state_referenced_locally
  let id = $state(deckId);
  let deck = $state.raw<DeckView | null>(null);
  let cards = $state.raw<R.Card[]>([]);
  let pool = $state.raw<{ card: R.Card; s: Suggestion }[]>([]);
  let edhrec = $state<"reading" | "read" | "failed">("reading");
  let rolesKnown = $state(true);
  /** What the deck's other cards ask of its bracket (combos, extra turns…). */
  let floor = $state(1);
  let error = $state("");
  let trial = $state.raw<R.Trial>(R.NO_TRIAL);
  let lens = $state<R.LensId>("cards");
  /** What is lit: a figure or finding ("f-…") or a sector ("s-…"). */
  let litKey = $state("");
  let reading = $state.raw<{ card: R.Card; point: string | null } | null>(null);
  let turn = $state(4);
  let hand = $state.raw<R.Card[] | null>(null);
  let choosing = $state(false);
  let decks = $state.raw<HomeDeck[]>([]);
  let keeping = $state(false);
  let busy = $state(false);
  let boxes = $state.raw<Place[]>([]);
  let box = $state<number | null>(remember("removeToBox", null));
  let wished = $state<string[]>([]);
  let detail = $state<string | null>(null);
  let panelEl: HTMLElement | undefined = $state();
  let litEl: HTMLElement | undefined = $state();

  // ---------- Reading the deck ----------
  const NO_FACTS: CardFacts = { oracle_id: "", pips: [0, 0, 0, 0, 0], land_mana: "", roles: [], game_changer: false, price_eur: null };
  function fromSlot(s: SlotView, f: CardFacts, played: number | null): R.Card {
    const at = s.elsewhere.find((e) => e.kind === "box") ?? s.elsewhere[0];
    return {
      oracle: s.oracle_id, name: s.name, art: s.scryfall_id, kind: R.cardKind(s.type_line), commander: s.board === "commander", basic: s.type_line.startsWith("Basic "),
      cmc: s.cmc, cost: s.mana_cost, pips: f.pips, mana: f.land_mana, roles: f.roles, gc: f.game_changer, price: f.price_eur, played,
      qty: s.qty, here: s.here, proxies: s.proxies, status: s.status, place: at?.name ?? null,
    };
  }
  function fromSuggestion(s: Suggestion, f: CardFacts): R.Card {
    return {
      oracle: s.oracle_id!, name: s.name, art: s.scryfall_id ?? "", kind: R.cardKind(s.type_line), commander: false, basic: s.type_line.startsWith("Basic "),
      cmc: s.cmc, cost: null, pips: f.pips, mana: f.land_mana, roles: f.roles, gc: f.game_changer, price: f.price_eur ?? s.price_eur, played: s.inclusion,
      qty: 0, here: 0, proxies: 0, status: s.in_boxes > 0 ? "in_box" : s.owned > 0 ? "other_deck" : "missing", place: s.in_boxes > 0 ? null : (s.in_decks[0] ?? null),
    };
  }
  // The answers that arrive for a deck already left are dropped.
  let asked = 0;
  async function load() {
    const mine = ++asked, of = id;
    try {
      const [d, stats] = await Promise.all([deckView(of), deckStats(of, 0)]);
      const slots = d.slots.filter((s) => s.board !== "maybe");
      let facts = new Map((await cardFacts(of, slots.map((s) => s.oracle_id))).map((f) => [f.oracle_id, f]));
      if (mine !== asked) return;
      const made = (played: Map<string, number>) => slots.map((s) => fromSlot(s, facts.get(s.oracle_id) ?? NO_FACTS, played.get(s.oracle_id) ?? null));
      deck = d;
      floor = stats.bracket.minimum > R.gcBracket(stats.bracket.game_changers.length) ? stats.bracket.minimum : 1;
      // Kept from the last reading, so that a card gathered does not lose its share of decks for a moment.
      const before = new Map(cards.filter((c) => c.played !== null).map((c) => [c.oracle, c.played!]));
      cards = made(before);
      error = "";
      try {
        const s = await deckSuggestions(of);
        const outside = s.cards.filter((c) => c.oracle_id && c.scryfall_id && !c.in_deck);
        const extra = new Map((await cardFacts(of, outside.map((c) => c.oracle_id!))).map((f) => [f.oracle_id, f]));
        if (mine !== asked) return;
        rolesKnown = s.roles_known;
        pool = outside.map((c) => ({ s: c, card: fromSuggestion(c, extra.get(c.oracle_id!) ?? NO_FACTS) }));
        edhrec = "read";
        cards = made(new Map(s.cards.filter((c) => c.oracle_id).map((c) => [c.oracle_id!, c.inclusion])));
      } catch {
        if (mine === asked) edhrec = "failed";
      }
    } catch (e) {
      if (mine === asked) error = String(e);
    }
  }
  onMount(load);
  onMount(() => onDataChanged(load));

  // ---------- Figures ----------
  const identity = $derived(deck?.color_identity ?? "");
  const known = $derived(edhrec === "read");
  const commander = $derived(cards.find((c) => c.commander) ?? null);
  const base = $derived(R.figures(R.points(cards), identity, known));
  const F = $derived(R.isTrying(trial) ? R.figures(R.points(cards, trial), identity, known) : base);
  const baseOdds = $derived(lens === "curve" || lens === "mana" ? R.deal(base.points, commander) : null);
  const odds = $derived(baseOdds && (F === base ? baseOdds : R.deal(F.points, commander)));
  const target = $derived(deck?.target ?? null);
  const bracket = $derived(R.bracketOf(F.gc.length, floor, target));
  const baseBracket = $derived(R.bracketOf(base.gc.length, floor, target));
  const chart = $derived(R.chart(lens, F));
  const found = $derived(R.findings(F, target, rolesKnown));
  const tried = $derived(new Set(trial.in.map((x) => x.card.oracle)));
  const outN = $derived(Object.values(trial.out).reduce((a, b) => a + b, 0));
  const inN = $derived(trial.in.reduce((n, x) => n + x.qty, 0));
  const pairs = $derived.by(() => {
    if (!deck) return [];
    const byId = new Map([...cards, ...pool.map((p) => p.card)].map((c) => [c.oracle, c]));
    return swaps(
      deck.slots.filter((s) => s.board === "main" && !trial.out[s.oracle_id]),
      pool.filter((p) => !tried.has(p.card.oracle)).map((p) => p.s),
      12,
    ).flatMap((w) => (byId.has(w.out.oracle_id) && byId.has(w.in.oracle_id) ? [{ out: byId.get(w.out.oracle_id)!, in: byId.get(w.in.oracle_id)! }] : []));
  });
  const notOwned = $derived(pool.filter((p) => !p.s.owned && !tried.has(p.card.oracle)).sort((a, b) => b.s.inclusion - a.s.inclusion).slice(0, 8));

  const colourName = (c: string) => t.colours[c] ?? c;
  const labels = $derived(
    chart.sectors.map(({ key, points }) => {
      const name = lens === "curve" ? tr.manaValue(key) : lens === "roles" ? tr.roles[key] : lens === "mana" ? (key === "M" ? (F.colours.length === 2 ? tr.both : tr.several) : colourName(key)) : tr.kinds[key];
      return `${name} ${points.length}`;
    }),
  );

  // ---------- Lighting cards ----------
  const setOf = (key: string): R.Point[] => {
    if (key.startsWith("s-")) return chart.sectors.find((s) => s.key === key.slice(2))?.points ?? [];
    const k = key.slice(2);
    if (k === "gc") return F.gc;
    if (k === "away") return F.away;
    if (k === "rare") return F.rare;
    if (k === "avg") return F.points.filter((p) => !R.isLand(p.card) && p.card.cmc >= 6);
    return F.role[k as R.Role] ?? [];
  };
  const litPoints = $derived(litKey ? setOf(litKey) : []);
  const lit = $derived(litKey ? new Set(litPoints.map((p) => p.id)) : null);
  /** The lit cards, each once with its number of copies. */
  const litCards = $derived.by(() => {
    const m = new Map<string, { point: R.Point; n: number }>();
    for (const p of litPoints) {
      const k = `${p.card.oracle}/${p.status}`;
      const e = m.get(k);
      if (e) e.n++;
      else m.set(k, { point: p, n: 1 });
    }
    return [...m.values()];
  });
  async function light(key: string) {
    reading = null;
    litKey = litKey === key ? "" : key;
    if (!litKey) return;
    await tick();
    if (litEl && panelEl && !columns) panelEl.scrollTo({ top: litEl.offsetTop - 60, behavior: stillMotion() ? "auto" : "smooth" });
  }
  const findingKey = (f: R.Finding) => "f-" + (f.key === "short" ? f.role : f.key === "lands" ? "land" : f.key === "wipes" ? "wipe" : f.key);
  function findingText(f: R.Finding): [string, string, boolean] {
    if (f.key === "gc") return [tr.gc(f.n), tr.gcSub(f.bracket, f.allowed), true];
    if (f.key === "size") return [tr.size(f.n), tr.sizeSub, true];
    if (f.key === "away") return [tr.notHere(f.n), [f.missing ? tr.toBuy(f.missing, euros(f.cost)) : "", f.box ? tr.inBox(f.box) : "", f.other ? tr.inDecks(f.other) : ""].filter(Boolean).join(", "), true];
    if (f.key === "short") return [tr.short(tr.roles[f.role], f.want - f.n), tr.usually(f.n, f.want), true];
    if (f.key === "lands") return [tr.nLands(f.n), tr.landsAsk(f.want), f.far];
    if (f.key === "wipes") return [tr.wipes(f.n), tr.wipesSub, false];
    return [tr.rare(f.n), tr.rareSub, false];
  }

  function changeLens(l: R.LensId) {
    if (l === lens) return;
    lens = l;
    litKey = "";
    reading = null;
    panelEl?.scrollTo({ top: 0 });
  }

  // ---------- A card, and changes being tried ----------
  const read = (card: R.Card, point: string | null = null) => {
    reading = { card, point: point ?? F.points.find((p) => p.card.oracle === card.oracle && R.away(p))?.id ?? F.points.find((p) => p.card.oracle === card.oracle)?.id ?? null };
  };
  const statusOf = (c: R.Card, point: string | null): R.Status => F.points.find((p) => p.id === point)?.status ?? c.status;
  function statusText(c: R.Card, s: R.Status) {
    if (s === "in_box") return c.place ? `${tr.status.in_box}: ${c.place}` : tr.status.in_box;
    if (s === "other_deck") return c.place ? `${tr.status.other_deck}: ${c.place}` : tr.status.other_deck;
    return tr.status[s];
  }
  function change(next: R.Trial) {
    trial = next;
    reading = null;
    keeping = false;
    if (litKey.startsWith("s-")) litKey = "";
  }
  async function act(what: () => Promise<unknown>) {
    busy = true;
    error = "";
    try {
      await what();
      onchange();
      await load();
      return true;
    } catch (e) {
      error = String(e);
      return false;
    } finally {
      busy = false;
    }
  }
  const gather = (c: R.Card) => {
    const from = deck?.slots.find((s) => s.oracle_id === c.oracle)?.elsewhere.find((e) => e.kind === "box");
    if (from) act(() => bringHere(id, c.oracle, from.location_id)).then((ok) => ok && (reading = null));
  };
  const wish = (c: R.Card) => act(() => addToWishlist(c.oracle, 1, id)).then((ok) => ok && (wished = [...wished, c.oracle]));

  /** Real copies leave the deck with this change: a box is needed for them. */
  const needsBox = $derived(cards.some((c) => !c.basic && c.here > 0 && (trial.out[c.oracle] ?? 0) > 0));
  async function askKeep() {
    boxes = (await places().catch(() => [])).filter((p) => p.kind === "box");
    if (!boxes.some((b) => b.id === box)) box = boxes[0]?.id ?? null;
    reading = null;
    keeping = true;
  }
  async function keepIt() {
    const to = needsBox ? box : null;
    if (to !== null) keep("removeToBox", to);
    const done = await act(() => keepTrial(id, Object.entries(trial.out), trial.in.map((x) => [x.card.oracle, x.qty]), to));
    if (done) change(R.NO_TRIAL);
  }

  // ---------- Another deck ----------
  async function choose() {
    choosing = true;
    decks = await deckList().catch(() => []);
  }
  function openDeck(d: number) {
    choosing = false;
    if (d === id) return;
    id = d;
    litKey = "";
    hand = null;
    pool = [];
    cards = [];
    edhrec = "reading";
    change(R.NO_TRIAL);
    load();
  }

  // Back: what is open inside first, then Recon itself. In step with the app's other full screens.
  $effect(() => untrack(() => backable(() => onclose(), BACK.overlay)));
  $effect(() => (reading ? backable(() => void (reading = null), BACK.overlay) : undefined));
  $effect(() => (choosing ? backable(() => void (choosing = false), BACK.overlay) : undefined));
  $effect(() => (keeping ? backable(() => void (keeping = false), BACK.overlay) : undefined));

  // Findings, radar and lens side by side when there is room; radar and lens on a phone held sideways.
  let width = $state(0);
  let height = $state(0);
  const columns = $derived(width >= 1000 && height >= 560);
  const beside = $derived(!columns && width >= 600 && height < 560);

  // The turn, dragged along its ruler (or by the arrow keys).
  let ruler: HTMLElement | undefined = $state();
  function setTurn(e: PointerEvent) {
    if (!ruler || (e.type === "pointermove" && !e.buttons)) return;
    const b = ruler.getBoundingClientRect();
    turn = Math.max(1, Math.min(R.TURNS, Math.ceil(((e.clientX - b.left) / b.width) * R.TURNS)));
  }
  const dec = (n: number) => n.toLocaleString(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  const short = (name: string) => name.split(",")[0];
  const cname = (c: R.Card) => cn(c.name, c.oracle);
  const basicsList = (n: (c: R.ColourUse) => number) => F.colours.filter((c) => c.basic).map((c) => `${n(c)} ${cname(c.basic!)}`).join(", ");
</script>

{#snippet diff(now: number, was: number, good: boolean | null, text: (n: number) => string = String)}
  {#if Math.abs(now - was) >= 0.005}<i class="diff" class:up={good !== null && now > was === good} class:dn={good !== null && now > was !== good}>{now > was ? "+" : "−"}{text(Math.abs(now - was))}</i>{/if}
{/snippet}

{#snippet findingsList()}
  {#each found as f (findingKey(f))}
    {@const [title, sub, bad] = findingText(f)}
    <button class="fi" class:on={litKey === findingKey(f)} disabled={f.key === "size"} onclick={() => light(findingKey(f))}>
      <span class="grow"><b class:miss={bad}>{title}</b><small>{sub}</small></span>
      {#if f.key !== "size"}<ChevronRight size={17} />{/if}
    </button>
  {:else}
    <p class="soft">{tr.nothing}</p>
  {/each}
{/snippet}

{#snippet litList()}
  <div bind:this={litEl}>
    {#if litCards.length}
      <div class="line head"><h2 class="grow">{tr.lit}</h2><button class="ch bare" onclick={() => light(litKey)}>{tr.clear}</button></div>
      {#each litCards as { point: p, n } (p.id)}
        <button class="li" onclick={() => read(p.card, p.id)}>
          <img src={cardImage(p.card.art, "art_crop")} alt="" loading="lazy" />
          <span class="grow cut">{n > 1 ? `${n} ` : ""}{cname(p.card)}</span>
          {#if lens === "swaps"}<small>{p.card.played === null ? tr.notPlayed : `${Math.round(p.card.played)}%`}</small>
          {:else if R.away(p)}<small class={p.status}>{p.status === "missing" ? tr.status.missing : (p.card.place ?? tr.status[p.status])}</small>
          {:else if !R.isLand(p.card)}<ManaCost cost={p.card.cost} />{/if}
        </button>
      {/each}
    {/if}
  </div>
{/snippet}

{#snippet deckRing(share: number)}
  <!-- How many of its cards are in the deck: forty ticks. -->
  <svg width="54" height="54" viewBox="0 0 60 60" fill="none" aria-hidden="true">
    {#each { length: 40 } as _, i (i)}
      {@const a = (i / 40) * 2 * Math.PI - Math.PI / 2}
      {@const on = i < share * 40 - 1e-9}
      <path d="M{30 + Math.cos(a) * 22} {30 + Math.sin(a) * 22}L{30 + Math.cos(a) * 28} {30 + Math.sin(a) * 28}" stroke={on ? "#fff" : "#ff5a6b"} stroke-width={on ? 1.6 : 2.4} />
    {/each}
    <text x="30" y="35" text-anchor="middle" fill="#fff" font-size="14" font-weight="600">{Math.round(share * 100)}</text>
  </svg>
{/snippet}

<div class="recon" class:columns class:beside use:portal role="dialog" aria-modal="true" aria-label="{tr.open}: {deck?.name ?? ''}" bind:clientWidth={width} bind:clientHeight={height} data-noswipe data-theme="dark">
  <header>
    <button class="sq" onclick={onclose} aria-label={tr.leave}><X size={19} /></button>
    <button class="grow deckname" onclick={choose}><h1 class="cut">{deck?.name ?? "…"}</h1><small>{tr.changeDeck}</small></button>
    <button class="sq" onclick={() => onplay(id)} aria-label={tr.playGame} title={tr.playGame}><Swords size={19} /></button>
  </header>

  <div class="strip">
    <button class:on={litKey === "f-avg"} onclick={() => light("f-avg")}><b>{dec(F.avg)}</b>{@render diff(F.avg, base.avg, false, dec)}<small>{tr.average}</small></button>
    <button class:on={litKey === "f-land"} onclick={() => light("f-land")}><b>{F.lands}</b>{@render diff(F.lands, base.lands, null)}<small>{tr.lands}</small></button>
    <button class:on={litKey === "f-gc"} onclick={() => light("f-gc")}><b>{bracket}</b>{@render diff(bracket, baseBracket, null)}<small>{tr.bracket}</small></button>
    <button class:on={litKey === "f-away"} onclick={() => light("f-away")}><b>{F.here}</b>{@render diff(F.here, base.here, true)}<small>{tr.here}</small></button>
  </div>

  <div class="rad">
    <ReconRadar
      {chart}
      {lens}
      {labels}
      {lit}
      litSector={litKey.startsWith("s-") ? chart.sectors.findIndex((s) => s.key === litKey.slice(2)) : -1}
      {tried}
      hot={reading?.point ?? null}
      label={tr.radar}
      onpoint={(p) => read(p.card, p.id)}
      onsector={(i) => light("s-" + chart.sectors[i].key)}
      onnothing={() => (reading = null)}
    />
    <p class="cap">{tr.caption[lens]}</p>
  </div>

  {#if columns}<aside class="find"><h2>{tr.findings}</h2>{@render findingsList()}</aside>{/if}

  <div class="pan" bind:this={panelEl} class:room={R.isTrying(trial)}>
    {#if error}<p class="miss" role="alert">{error}</p>{/if}
    {#key lens}
      <div class="wipe">
        {#if lens === "cards"}
          {#if columns}
            <h1>{tr.lens.cards}</h1>
            {#if !litKey}<p class="soft">{tr.choose}</p>{/if}
          {:else}
            <h1>{tr.findings}</h1>
            {@render findingsList()}
          {/if}
        {:else if lens === "curve" && odds && baseOdds}
          <h1>{tr.averageTitle(dec(F.avg))}</h1>
          <div class="line top"><h2 class="grow">{tr.onTurn(turn)}</h2><small>{tr.dragTurn}</small></div>
          <div
            class="ruler"
            bind:this={ruler}
            role="slider"
            tabindex="0"
            aria-label={tr.dragTurn}
            aria-valuemin="1"
            aria-valuemax={R.TURNS}
            aria-valuenow={turn}
            data-nodrag
            onpointerdown={(e) => (e.currentTarget.setPointerCapture(e.pointerId), setTurn(e))}
            onpointermove={setTurn}
            onkeydown={(e) => {
              const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
              if (d) (e.preventDefault(), (turn = Math.max(1, Math.min(R.TURNS, turn + d))));
            }}
          >
            {#each { length: R.TURNS } as _, i (i)}<i style:left="{(i + 0.5) * 10}%" style:height="{i % 2 ? 12 : 20}px"></i>{/each}
            <b style:left="{(turn - 0.5) * 10}%"></b>
          </div>
          {#each [...(commander ? [[tr.canCast(short(cname(commander))), odds.cast, baseOdds.cast, true] as const] : []), [tr.drops(turn), odds.drop, baseOdds.drop, true] as const, [tr.stuck, odds.stuck, baseOdds.stuck, false] as const] as [text, now, was, good] (text)}
            <div class="odd"><span class="grow">{text}</span>{@render diff(now[turn], was[turn], good)}<b>{now[turn]}%</b></div>
          {/each}
          <small class="note">{tr.oddsNote}</small>
          <div class="line top"><h2 class="grow">{tr.opening}</h2><small>{tr.hands(R.HANDS.toLocaleString(locale))}</small></div>
          <div class="bars">
            {#each odds.hand as v, i (i)}<span><span>{v ? `${v}%` : ""}</span><i class:good={i >= 2 && i <= 4} style:height="{v * 2}px"></i><small>{i}</small></span>{/each}
          </div>
          <div class="line top"><h2 class="grow">{tr.tryHand}</h2><button class="ch" onclick={() => (hand = R.sevenOf(F.points))}>{tr.dealSeven}</button></div>
          {#if hand}
            {@const lands = hand.filter(R.isLand).length}
            {#key hand}
              <div class="dealt">{#each hand as c, i (i)}<button style:--i={i} onclick={() => read(c)} aria-label={cname(c)}><img src={cardImage(c.art, "small")} alt="" /></button>{/each}</div>
            {/key}
            <small class="note">{tr.handSays(lands, hand.filter((c) => !R.isLand(c) && c.cmc <= 3).length)} {lands < 2 || lands > 5 ? tr.mulligan : tr.keepHand}</small>
          {/if}
        {:else if lens === "roles"}
          {@const need = R.ROLES.map(([k]) => [k, R.wanted(F, k) - F.role[k].length] as const).filter(([, n]) => n > 0)}
          <h1>{#if !rolesKnown}{tr.rolesUnknown}{:else if need.length}<span class="miss">{tr.missingRoles(need.map(([k, n]) => tr.roleN(n, tr.roles[k])).join(", "))}</span>{:else}{tr.allRoles}{/if}</h1>
          {#each R.ROLES as [k] (k)}
            {@const n = F.role[k].length}
            {@const want = R.wanted(F, k)}
            {@const max = Math.max(want * 1.6, n, 4)}
            <button class="ro" class:on={litKey === "f-" + k} onclick={() => light("f-" + k)}>
              <span class="line"><b class="grow">{tr.roles[k]}</b><strong>{n}</strong>{@render diff(n, base.role[k].length, null)}<small>{k === "land" ? tr.forCurve(want) : tr.usual(want)}</small></span>
              <span class="gauge"><i style:width="{(100 * n) / max}%"></i><u style:left="{(100 * want) / max}%"></u></span>
            </button>
          {/each}
        {:else if lens === "mana"}
          {@const off = [...F.colours].sort((a, b) => b.pipShare - b.landShare - (a.pipShare - a.landShare))[0]}
          {@const trade = F.colours.some((c) => c.basic && c.advised !== c.basics)}
          <h1>{!off || !F.colours.some((c) => c.pips) ? tr.noColours : off.pipShare - off.landShare < 0.06 ? tr.match : tr.more(colourName(off.colour))}</h1>
          {#each F.colours as c (c.colour)}
            <div class="col">
              <div class="line"><i class="ms ms-{c.colour.toLowerCase()} ms-cost"></i><h2 class="grow">{colourName(c.colour)}</h2></div>
              <div class="share"><small>{tr.asked}</small><span class="gauge dimmer"><i style:width="{c.pipShare * 100}%"></i></span><span>{c.pips} <small>{Math.round(c.pipShare * 100)}%</small></span></div>
              <div class="share"><small>{tr.fromLands}</small><span class="gauge"><i style:width="{c.landShare * 100}%"></i></span><span>{c.lands} <small>{Math.round(c.landShare * 100)}%</small></span></div>
            </div>
          {/each}
          {#if F.colours.some((c) => c.basic)}
            <div class="line top tall">
              <span class="grow"><h2>{basicsList((c) => c.basics)}</h2><small>{trade ? tr.basicsBy(basicsList((c) => c.advised)) : tr.basicsRight}</small></span>
              {#if trade}<button class="ch" onclick={() => change(R.tradeBasics(trial, F))}>{tr.tryIt}</button>{/if}
            </div>
          {/if}
          {#if commander && odds && baseOdds}
            {@const on = Math.max(1, Math.min(R.TURNS, Math.ceil(commander.cmc)))}
            <div class="line top tall"><span class="grow"><h2>{tr.castOn(short(cname(commander)), on)}</h2><small>{tr.castSub}</small></span>{@render diff(odds.cast[on], baseOdds.cast[on], true)}<strong>{odds.cast[on]}%</strong></div>
          {/if}
        {:else if lens === "swaps"}
          <h1>{edhrec === "reading" ? tr.readingEdhrec : edhrec === "failed" ? tr.noEdhrec : pairs.length ? tr.swaps(pairs.length) : tr.noSwaps}</h1>
          {#each pairs as p (p.in.oracle)}
            <div class="sw">
              <button onclick={() => read(p.out)}><img class="grey" src={cardImage(p.out.art, "art_crop")} alt="" loading="lazy" /><span>{tr.out}: {short(cname(p.out))}</span><small class:miss={p.out.status === "missing"}>{p.out.status === "missing" ? tr.status.missing : p.out.played === null ? tr.notPlayed : tr.ofDecks(Math.round(p.out.played))}</small></button>
              <button onclick={() => read(p.in)}><img src={cardImage(p.in.art, "art_crop")} alt="" loading="lazy" /><span>{tr.in}: {short(cname(p.in))}</span><small>{tr.ofDecks(Math.round(p.in.played ?? 0))}</small></button>
              <button class="ch" onclick={() => change(R.putIn(R.takeOut(trial, p.out), p.in))}>{tr.try}</button>
            </div>
          {/each}
          {#if notOwned.length}
            <div class="line top"><h2>{tr.notOwned}</h2></div>
            {#each notOwned as { card: c } (c.oracle)}
              <button class="li" onclick={() => read(c)}><img src={cardImage(c.art, "art_crop")} alt="" loading="lazy" /><span class="grow cut">{cname(c)}</span><small>{Math.round(c.played ?? 0)}%</small><span class="price">{c.price === null ? "" : euros(c.price)}</span></button>
            {/each}
          {/if}
        {/if}
      </div>
    {/key}
    {@render litList()}
  </div>

  {#if R.isTrying(trial)}
    <div class="tray">
      <span class="grow"><b>{tr.tryingN}</b> {[outN ? tr.nOut(outN) : "", inN ? tr.nIn(inN) : ""].filter(Boolean).join(", ")}</span>
      <button class="ch" disabled={busy} onclick={() => change(R.NO_TRIAL)}>{tr.drop}</button>
      <button class="ch full" disabled={busy} onclick={askKeep}>{tr.keep}</button>
    </div>
  {/if}

  {#if reading}
    {@const c = reading.card}
    {@const isIn = tried.has(c.oracle)}
    {@const listed = c.qty > 0}
    {@const s = statusOf(c, reading.point)}
    <div class="read">
      <div class="what">
        <img src={cardImage(c.art, "art_crop")} alt="" />
        <span class="grow">
          <h2>{cname(c)}</h2>
          <small>{[tr.kind[c.kind], ...R.rolesOf(c).filter((r) => r !== "land").map((r) => tr.roles[r]), c.gc ? tr.gameChanger : ""].filter(Boolean).join(", ")} <ManaCost cost={c.cost} /></small>
          <small class={isIn ? "here" : s}>{isIn ? tr.trying : statusText(c, s)}{c.price !== null && s === "missing" ? `, ${euros(c.price)}` : ""}</small>
          {#if known && !R.isLand(c) && !c.commander}<small>{c.played === null ? tr.notPicked : tr.ofDecks(Math.round(c.played))}</small>{/if}
        </span>
        <button class="sq bare" onclick={() => (reading = null)} aria-label={t.common.close}><X size={18} /></button>
      </div>
      <div class="acts">
        {#if listed && !isIn && s === "in_box"}<button class="btn" disabled={busy} onclick={() => gather(c)}>{tr.gather}</button>{/if}
        {#if s === "missing"}<button class="btn" disabled={busy || wished.includes(c.oracle)} onclick={() => wish(c)}>{wished.includes(c.oracle) ? tr.wished : tr.wish}</button>{/if}
        {#if !c.commander}
          {#if isIn}<button class="btn o" onclick={() => change(R.takeOut(trial, c))}>{tr.takeBack}</button>
          {:else if listed && (trial.out[c.oracle] ?? 0) < c.qty}<button class="btn o" onclick={() => change(R.takeOut(trial, c))}>{tr.without}</button>
          {:else}<button class="btn o" onclick={() => change(R.putIn(trial, c))}>{tr.with}</button>{/if}
        {/if}
        <button class="btn o" onclick={() => (detail = c.oracle)}>{tr.details}</button>
      </div>
    </div>
  {/if}

  {#if keeping}
    <div class="read">
      <h2>{tr.keepTitle}</h2>
      {#if inN}<p class="soft">{tr.keepText}</p>{/if}
      {#if needsBox}
        {#if boxes.length}
          <label class="line"><span class="grow">{tr.goTo}</span><select bind:value={box}>{#each boxes as b (b.id)}<option value={b.id}>{b.name}</option>{/each}</select></label>
        {:else}<p class="miss">{tr.noBox}</p>{/if}
      {/if}
      <div class="acts"><button class="btn" disabled={busy || (needsBox && box === null)} onclick={keepIt}>{tr.keep}</button><button class="btn o" onclick={() => (keeping = false)}>{t.common.cancel}</button></div>
    </div>
  {/if}

  <nav>
    {#each R.LENSES as l (l)}
      {@const Icon = LENS_ICON[l]}
      <button class:on={lens === l} aria-pressed={lens === l} onclick={() => changeLens(l)}><Icon size={21} />{tr.lens[l]}</button>
    {/each}
  </nav>

  {#if choosing}
    <div class="which">
      <div class="line"><h1 class="grow">{tr.which}</h1><button class="sq" onclick={() => (choosing = false)} aria-label={t.common.close}><X size={19} /></button></div>
      {#each decks as d (d.id)}
        {@const off = d.missing + d.in_box + d.other_deck}
        <button class="li deck" class:on={d.id === id} onclick={() => openDeck(d.id)}>
          {#if d.commanders[0]}<img src={cardImage(d.commanders[0].scryfall_id, "art_crop")} alt="" loading="lazy" />{/if}
          <span class="grow"><b>{d.name}</b><small class:miss={off > 0}>{d.planned ? tr.planned : off ? tr.notHere(off) : tr.allHere}</small></span>
          {@render deckRing(Math.max(0, readiness(d)))}
        </button>
      {/each}
    </div>
  {/if}
</div>

{#if detail}<CardDetailView page="decks" oracleId={detail} onclose={() => (detail = null)} onchange={() => (onchange(), load())} />{/if}

<style>
  .recon {
    --red: #ff5a6b;
    --fill: #cf2338;
    --ln: #ff5a6b52;
    --dim: #ffffff2b;
    --soft: #bfb3b5;
    --miss: #ff7a87;
    position: fixed;
    inset: 0;
    z-index: 46; /* over the tab bar, under the app's sheets and card details */
    display: grid;
    grid-template: "head" auto "strip" auto "rad" minmax(190px, 34%) "pan" minmax(0, 1fr) "nav" auto / minmax(0, 1fr);
    padding-top: env(safe-area-inset-top);
    background: radial-gradient(90% 55% at 50% 30%, #221114, #0c0708 75%);
    color: #f4ecec;
    font: 400 14px/1.4 "JetBrains Mono Variable", "JetBrains Mono", monospace;
    letter-spacing: -0.02em;
    overflow: hidden;
    animation: open 420ms linear;
  }
  @keyframes open {
    from {
      clip-path: inset(0 0 100% 0);
    }
    to {
      clip-path: inset(0);
    }
  }
  .recon :is(button, select) {
    font: inherit;
    letter-spacing: inherit;
    color: inherit;
    background: none;
    border: none;
    border-radius: 0;
    padding: 0;
    text-align: left;
    min-height: 0;
    box-shadow: none;
  }
  .recon :focus-visible {
    outline: 2px solid var(--red);
    outline-offset: 2px;
  }
  h1,
  h2,
  p {
    margin: 0;
  }
  h1 {
    font-size: 23px;
    font-weight: 600;
    letter-spacing: -0.045em;
    line-height: 1.15;
  }
  h2 {
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.03em;
  }
  small {
    font-size: 12.5px;
    color: var(--soft);
  }
  b,
  strong {
    font-weight: 600;
  }
  .soft {
    color: var(--soft);
  }
  .miss,
  .missing,
  small.missing {
    color: var(--miss);
  }
  small.miss {
    color: var(--miss);
  }
  small.in_box {
    color: #94cdf7;
  }
  small.other_deck {
    color: #ecce86;
  }
  small.here {
    color: #8fe0bd;
  }
  small.proxy {
    color: #d3bdf5;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .cut {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .line.top {
    border-top: 1px solid var(--dim);
    margin-top: 12px;
    padding-top: 10px;
    min-height: 44px;
  }
  .line.tall {
    padding: 11px 0;
    margin-top: 0;
  }
  .line strong {
    font-size: 18px;
  }
  header {
    grid-area: head;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 20px 8px;
  }
  .deckname h1 {
    font-size: 17px;
  }
  .deckname small {
    display: block;
  }
  .recon .sq {
    display: grid;
    place-items: center;
    flex: none;
    width: 48px;
    height: 48px;
    border: 1px solid var(--dim);
  }
  .recon .bare {
    border: none;
  }
  .strip {
    grid-area: strip;
    display: grid;
    grid-template-columns: 1.36fr 1fr 0.9fr 1fr;
    border: solid var(--dim);
    border-width: 1px 0;
  }
  .strip button {
    padding: 7px 4px 7px 13px;
    border-left: 1px solid var(--dim);
  }
  .strip button:first-child {
    border-left: none;
    padding-left: 20px;
  }
  .strip b {
    font-size: 19px;
    letter-spacing: -0.05em;
  }
  .strip small {
    display: block;
    font-size: 12px;
    letter-spacing: -0.05em;
  }
  .strip .on,
  .fi.on,
  .ro.on,
  .li.on {
    background: #ff5a6b1f;
  }
  .diff {
    font-style: normal;
    font-size: 12.5px;
    margin-left: 5px;
    animation: come 400ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .up {
    color: #8fe0bd;
  }
  .dn {
    color: var(--miss);
  }
  @keyframes come {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }
  .rad {
    grid-area: rad;
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    min-height: 0;
  }
  .cap {
    padding: 0 16px 6px;
    text-align: center;
    font-size: 12.5px;
    color: var(--soft);
  }
  .pan,
  .find {
    overflow-y: auto;
    overscroll-behavior: contain;
    min-height: 0;
    padding: 4px 20px 24px;
  }
  .pan {
    grid-area: pan;
  }
  .pan h1 {
    padding: 4px 0 10px;
  }
  .pan.room {
    padding-bottom: 90px;
  }
  .wipe {
    animation: wipe 420ms linear;
  }
  @keyframes wipe {
    from {
      clip-path: inset(0 -20px 100% -20px);
    }
    to {
      clip-path: inset(0 -20px 0 -20px);
    }
  }
  .recon :is(.fi, .li, .ro) {
    display: flex;
    align-items: center;
    gap: 12px;
    width: calc(100% + 40px);
    margin: 0 -20px;
    padding: 7px 20px;
    border-top: 1px solid var(--dim);
  }
  .fi {
    min-height: 54px;
    color: var(--soft);
  }
  .fi b {
    font-size: 15px;
    color: #f4ecec;
  }
  .fi b.miss {
    color: var(--miss);
  }
  .fi small {
    display: block;
  }
  .fi:disabled {
    opacity: 1;
  }
  .li {
    min-height: 52px;
  }
  .li img {
    width: 60px;
    height: 42px;
    object-fit: cover;
  }
  .li.deck {
    min-height: 76px;
  }
  .li.deck img {
    width: 78px;
    height: 54px;
  }
  .li.deck b {
    font-size: 15px;
  }
  .li.deck small {
    display: block;
  }
  .li svg {
    flex: none;
  }
  .price {
    width: 66px;
    text-align: right;
  }
  .recon .ro {
    display: block;
    padding-block: 9px 11px;
  }
  .gauge {
    display: block;
    position: relative;
    flex: 1;
    height: 12px;
    background: repeating-linear-gradient(90deg, #ffffff33 0 2px, transparent 2px 6px);
  }
  .ro .gauge {
    margin-top: 8px;
  }
  .gauge i {
    position: absolute;
    inset: 0 auto 0 0;
    background: repeating-linear-gradient(90deg, #fff 0 2px, transparent 2px 6px);
    transition: width 0.5s cubic-bezier(0.2, 0.9, 0.2, 1);
  }
  .gauge.dimmer i {
    opacity: 0.7;
  }
  .gauge u {
    position: absolute;
    top: -4px;
    bottom: -4px;
    width: 2px;
    background: var(--red);
    transition: left 0.5s;
  }
  .col {
    border-top: 1px solid var(--dim);
    padding: 12px 0;
  }
  .share {
    display: flex;
    align-items: center;
    gap: 9px;
    margin-top: 9px;
  }
  .share > small {
    width: 96px;
  }
  .share > span:last-child {
    width: 72px;
    text-align: right;
  }
  .recon .ch {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 44px;
    padding: 0 13px;
    border: 1px solid var(--ln);
    font-weight: 600;
    font-size: 13px;
    white-space: nowrap;
    text-align: center;
  }
  .recon .ch.bare {
    border: none;
  }
  .recon .ch.full,
  .recon .btn {
    background: var(--fill);
    border-color: var(--fill);
    color: #fff;
  }
  .recon .btn {
    flex: 1 1 130px;
    min-height: 48px;
    padding: 0 12px;
    font-weight: 600;
    text-align: center;
    border: 1px solid var(--fill);
  }
  .recon .btn.o {
    background: none;
    border-color: var(--ln);
    color: #f4ecec;
  }
  .recon :is(.btn, .ch):disabled {
    opacity: 0.55;
  }
  .ruler {
    position: relative;
    height: 48px;
    touch-action: none;
    cursor: ew-resize;
  }
  .ruler i {
    position: absolute;
    bottom: 14px;
    width: 1px;
    background: #ffffff80;
  }
  .ruler b {
    position: absolute;
    bottom: 8px;
    width: 3px;
    height: 34px;
    margin-left: -1px;
    background: var(--red);
    transition: left 0.12s;
  }
  .odd {
    display: flex;
    align-items: center;
    min-height: 34px;
  }
  .odd b {
    width: 58px;
    text-align: right;
    font-size: 18px;
  }
  .note {
    display: block;
    margin: 4px 0;
  }
  .bars {
    display: flex;
    align-items: flex-end;
    gap: 5px;
    min-height: 112px;
    margin: 4px 0 6px;
  }
  .bars > span {
    flex: 1;
    text-align: center;
    font-size: 12.5px;
  }
  .bars i {
    display: block;
    min-height: 1px;
    margin: 3px 0;
    border: 1px solid #ffffff90;
    transition: height 0.5s;
  }
  .bars i.good {
    background: #fff;
  }
  .dealt {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 4px;
    margin: 8px 0;
  }
  .dealt button {
    animation: dealt 300ms cubic-bezier(0.2, 0.8, 0.2, 1) backwards calc(var(--i) * 45ms);
  }
  .dealt img {
    display: block;
    width: 100%;
    aspect-ratio: 63 / 88;
    object-fit: contain;
  }
  @keyframes dealt {
    from {
      opacity: 0;
      transform: translateY(40px);
    }
  }
  .sw {
    display: grid;
    grid-template-columns: 1fr 1fr auto;
    gap: 10px;
    align-items: start;
    border-top: 1px solid var(--dim);
    padding: 11px 0;
  }
  .sw > button:not(.ch) {
    min-width: 0;
    font-size: 13px;
    letter-spacing: -0.04em;
    line-height: 1.25;
  }
  .sw img {
    display: block;
    width: 100%;
    height: 56px;
    object-fit: cover;
    margin-bottom: 6px;
  }
  .sw .grey {
    filter: grayscale(0.7);
  }
  .sw small {
    display: block;
  }
  .sw .ch {
    min-height: 56px;
  }
  .tray,
  .read {
    position: absolute;
    left: 0;
    right: 0;
    bottom: calc(68px + env(safe-area-inset-bottom));
    border-top: 1px solid var(--red);
    animation: up 360ms cubic-bezier(0.2, 0.9, 0.2, 1);
  }
  .tray {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 12px 9px 20px;
    background: #1d0f12;
  }
  .read {
    z-index: 2;
    display: grid;
    gap: 12px;
    padding: 14px 20px 16px;
    background: #160c0e;
  }
  @keyframes up {
    from {
      transform: translateY(60%);
      opacity: 0;
    }
  }
  .what {
    display: flex;
    align-items: flex-start;
    gap: 14px;
  }
  .what img {
    width: 118px;
    height: 88px;
    object-fit: cover;
  }
  .what small {
    display: block;
    margin-top: 3px;
  }
  .what .sq {
    margin: -8px;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 9px;
  }
  .recon select {
    min-height: 44px;
    max-width: 55%;
    padding: 0 10px;
    border: 1px solid var(--ln);
    background: #0c0708;
  }
  nav {
    grid-area: nav;
    z-index: 3;
    display: flex;
    min-height: 68px;
    padding-bottom: env(safe-area-inset-bottom);
    border-top: 1px solid var(--dim);
    background: #0c0708;
  }
  .recon nav button {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 5px;
    font-size: 12px;
    color: var(--soft);
    letter-spacing: -0.04em;
  }
  .recon nav button.on {
    color: #fff;
  }
  .recon nav button.on :global(svg) {
    color: var(--red);
  }
  .which {
    position: absolute;
    inset: 0;
    z-index: 5;
    overflow-y: auto;
    padding: calc(14px + env(safe-area-inset-top)) 20px 30px;
    background: #0c0708;
    animation: open 380ms linear;
  }
  .which .li {
    max-width: 640px;
  }

  /* A phone held sideways: the radar beside what is said of it. */
  .beside {
    grid-template: "head strip" auto "rad pan" minmax(0, 1fr) "nav nav" auto / 1fr 1fr;
  }
  .beside :is(.tray, .read) {
    left: 50%;
    bottom: 52px;
    max-height: calc(100% - 60px);
    overflow-y: auto;
  }
  .beside nav {
    min-height: 52px;
  }
  .beside nav button {
    flex-direction: row;
  }

  /* PC and tablet sideways: findings, radar and lens side by side. */
  .columns {
    grid-template: "head strip pan" auto "find rad pan" minmax(0, 1fr) "find nav pan" auto / 330px minmax(0, 1fr) 340px;
  }
  .columns .strip {
    border-top: none;
  }
  .columns .strip button {
    padding-block: 12px;
  }
  .columns .find {
    grid-area: find;
    border: solid var(--dim);
    border-width: 1px 1px 0 0;
    padding-top: 14px;
  }
  .columns .find h2 {
    padding-bottom: 10px;
  }
  .columns .pan {
    border-left: 1px solid var(--dim);
    padding-top: 20px;
  }
  .columns :is(.tray, .read) {
    left: 330px;
    right: 340px;
  }
  @media (prefers-reduced-motion: reduce) {
    .recon,
    .recon * {
      animation: none !important;
      transition: none !important;
    }
  }
  :global(html.still) .recon,
  :global(html.still) .recon * {
    animation: none !important;
    transition: none !important;
  }
</style>
