<script lang="ts">
  // Game history (rounds 26-29). Phone: filters, totals, nemesis, games by month; a game opens its page
  // (version A: short art strip, white name) with Edit and Delete. PC: list · the game · stats.
  import { cn } from "$lib/cardnames.svelte";
  import { onDataChanged } from "$lib/undo.svelte";
  import { locale, t } from "$lib/i18n";
  const tg = t.games;
  import { onMount, untrack } from "svelte";
  import { BACK, backable } from "$lib/back";
  import { swipeBack } from "$lib/pager";
  import Plus from "@lucide/svelte/icons/plus";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import Crown from "@lucide/svelte/icons/crown";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import { cardImage, deleteGame, games as loadGames, type Game } from "$lib/api";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import { markdown, markdownLine } from "$lib/markdown";
  import { RESULT_LABEL } from "$lib/when";
  import * as H from "$lib/history";
  import { tabActive } from "$lib/tabs";

  let {
    wide = false,
    onback,
    deck = null,
    latestOf = null,
  }: {
    wide?: boolean;
    onback: () => void;
    deck?: number | null;
    /** Home's "Recently played": open this deck's latest game straight away; its back goes back to Home. */
    latestOf?: number | null;
  } = $props();
  // Opened straight on a game (from Home): leaving the game leaves the history too.
  // svelte-ignore state_referenced_locally
  let direct = latestOf !== null;
  // Back gesture: a game's page goes back to the list, the list goes back where it came from. Inside a
  // deck, the deck screen closes the list (it shows this screen); a game's page is closed here.
  const active = tabActive();
  /** ‹, on the screen showing: from a game's page to the list (or Home, opened from there), from the list out. */
  function leave() {
    if (openId !== null && !wide && !direct) openId = null;
    else onback();
  }
  $effect(() => {
    if (!active() || (deck !== null && (openId === null || wide || direct))) return;
    return untrack(() =>
      backable(() => {
        const inside = openId !== null && !wide && !direct;
        leave();
        return inside;
      }, BACK.inner),
    );
  });

  let all = $state<Game[]>([]);
  let error = $state("");
  // svelte-ignore state_referenced_locally
  let f = $state<H.Filters>({ ...H.NO_FILTERS, deck });
  let openId = $state<number | null>(null);
  let editing = $state<Game | null>(null);
  let adding = $state(false);
  // An opponent's commander, tapped on a game's page: its card (fetched from Scryfall when not known yet).
  // Sideways: the other commanders of that game.
  let card = $state<{ oracle: string; all: Game["opponents"][number]["commanders"] } | null>(null);
  const printingOf = (o: string) => card?.all.find((c) => c.oracle_id === o)?.scryfall_id ?? null;
  function showCommander(g: Game, oracle: string) {
    const all = g.opponents.flatMap((o) => o.commanders);
    card = { oracle, all: all.filter((c, i) => all.findIndex((x) => x.oracle_id === c.oracle_id) === i) };
  }
  let askDelete = $state(false);

  async function load() {
    try {
      all = await loadGames();
      if (latestOf !== null && openId === null) {
        const mine = all.filter((g) => g.deck_id === latestOf);
        openId = mine.reduce<Game | null>((a, g) => (!a || g.played_at > a.played_at ? g : a), null)?.id ?? null;
        if (openId === null) direct = false;
      }
    } catch (e) {
      error = String(e);
    }
  }
  onMount(load);

  const shown = $derived(H.filterGames(all, f));
  const tot = $derived(H.totals(shown));
  const nem = $derived(H.nemesis(all));
  const months = $derived(H.byMonth(shown));
  const decks = $derived(H.byDeck(all));
  const persons = $derived(H.people(all));
  // On the PC the middle column always shows a game: the one opened, else the latest shown.
  const current = $derived(all.find((g) => g.id === openId) ?? (wide ? shown[0] : undefined) ?? null);

  function when(t: number, long = false) {
    const d = new Date(t * 1000);
    const today = new Date();
    const time = d.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
    if (d.toDateString() === today.toDateString()) return tg.today(time);
    const date = d.toLocaleDateString(locale, { weekday: "short", day: "numeric", month: "short", ...(long ? { year: "numeric" } : {}) });
    return long ? `${date} · ${time}` : date;
  }
  const firstLine = (s: string) => s.split("\n").find((l) => l.trim())?.replace(/[*_#>`-]/g, "").trim() ?? "";

  async function remove(g: Game) {
    try {
      await deleteGame(g.id);
      askDelete = false;
      openId = null;
      await load();
    } catch (e) {
      error = String(e);
    }
  }
  async function edited(saved: boolean) {
    editing = null;
    adding = false;
    if (saved) await load();
  }
  const toInitial = (g: Game) => ({
    id: g.id,
    deck_id: g.deck_id,
    result: g.result,
    players: g.players,
    opponents: g.opponents.map((o) => ({ ...o, commanders: [...o.commanders] })),
    played_at: g.played_at,
    turns: g.turns,
    note: g.note,
  });
  // Undo changed the data: show it again.
  onMount(() => onDataChanged(load));
</script>

{#snippet faces(g: Game)}
  <span class="faces">
    {#each g.opponents as o, i (i)}
      <span class="face" class:winner={o.winner} title="{o.name}{o.commanders.length ? ` · ${o.commanders.map((c) => cn(c.name, c.oracle_id)).join(' + ')}` : ''}{o.winner ? ` · ${tg.won}` : ''}">
        {#if o.commanders[0]?.scryfall_id}<img src={cardImage(o.commanders[0].scryfall_id, "art_crop")} alt="" loading="lazy" />{:else}<span>{o.name.charAt(0)}</span>{/if}
        {#if o.winner}<i class="crown"><Crown size={12} /></i>{/if}
      </span>
    {/each}
  </span>
{/snippet}

{#snippet filters()}
  <div class="filters">
    <label class="pill sel" class:set={f.deck !== null}>
      <select bind:value={f.deck} aria-label={tg.deck}>
        <option value={null}>{tg.allDecks}</option>
        {#each decks as d (d.key)}{#if !d.key.startsWith("n:")}<option value={Number(d.key)}>{d.label}</option>{/if}{/each}
      </select>
    </label>
    <label class="pill sel" class:set={f.result !== null}>
      <select bind:value={f.result} aria-label={tg.result}>
        <option value={null}>{tg.anyResult}</option>
        <option value="win">{tg.wins}</option>
        <option value="loss">{tg.losses}</option>
        <option value="draw">{tg.draws}</option>
      </select>
    </label>
    <label class="pill sel" class:set={f.players !== null}>
      <select bind:value={f.players} aria-label={tg.players}>
        <option value={null}>{tg.players}</option>
        {#each [2, 3, 4, 5, 6] as n (n)}<option value={n}>{tg.nPlayers(n)}</option>{/each}
      </select>
    </label>
    {#if persons.length}
      <label class="pill sel" class:set={f.opponent !== null}>
        <select bind:value={f.opponent} aria-label={tg.opponent}>
          <option value={null}>{tg.opponent}</option>
          {#each persons as p (p.key)}<option value={p.key}>{p.name}</option>{/each}
        </select>
      </label>
    {/if}
  </div>
{/snippet}

{#snippet totalsBox()}
  <div class="totals glass">
    <span><small>{tg.games}</small><b>{tot.games}</b></span>
    <span><small>{tg.wins}</small><b class="win">{tot.wins}</b></span>
    <span><small>{tg.losses}</small><b class="loss">{tot.losses}</b></span>
    <span><small>{tg.draws}</small><b>{tot.draws}</b></span>
    <span><small>{tg.winRate}</small><b>{tot.rate === null ? "–" : tg.pct(tot.rate)}</b></span>
  </div>
{/snippet}

{#snippet nemesisBox()}
  {#if nem}
    <div class="nemesis glass">
      <span class="nface">{#if nem.commander?.scryfall_id}<img src={cardImage(nem.commander.scryfall_id, "art_crop")} alt="" />{:else}{nem.name.charAt(0)}{/if}</span>
      <span>
        <small>{tg.nemesis}</small>
        <strong>{nem.name}</strong>
        <small class="muted">{tg.beatYou(nem.theirWins, nem.games, nem.commander?.name ?? null)}</small>
      </span>
    </div>
  {/if}
{/snippet}

{#snippet list()}
  {#each months as m (m.key)}
    <div class="month"><h3>{m.label}</h3><small>{tg.monthLine(m.games.length, m.wins)}</small></div>
    {#each m.games as g (g.id)}
      <button class="game glass" class:on={wide && current?.id === g.id} onclick={() => ((openId = g.id), (direct = false))}>
        {#if g.commanders[0]?.scryfall_id}<img class="gart" src={cardImage(g.commanders[0].scryfall_id, "art_crop")} alt="" loading="lazy" />{:else}<span class="gart"></span>{/if}
        <span class="gtext">
          <strong>{g.deck_name || tg.noDeck} · <span class={g.result}>{RESULT_LABEL[g.result]}</span></strong>
          <small>{when(g.played_at)} · {tg.nPlayers(g.players)}</small>
          {#if g.note}<em>{@html markdownLine(firstLine(g.note))}</em>{/if}
        </span>
        {@render faces(g)}
      </button>
    {/each}
  {:else}
    <p class="muted empty">{all.length ? tg.noMatch : tg.noneYet}</p>
  {/each}
{/snippet}

{#snippet page(g: Game)}
  <article class="page">
    <div class="strip">
      {#if g.commanders[0]?.scryfall_id}<img src={cardImage(g.commanders[0].scryfall_id, "art_crop")} alt="" />{/if}
      <div class="strip-top">
        <button class="round" onclick={() => (direct ? onback() : (openId = null))} aria-label={tg.backGames}><ChevronLeft size={20} /></button>
        {#if wide}<span class="crumb">{tg.games}</span>{/if}
        <span class="sp"></span>
        <button class="pill act" onclick={() => (editing = g)}><Pencil size={14} /> {tg.edit}</button>
        <button class="pill act del" onclick={() => (askDelete = true)}><Trash2 size={14} /> {tg.delete}</button>
      </div>
      <div class="strip-name">
        <span class="title"><strong>{g.deck_name || tg.noDeck}</strong>{#if g.commanders.length}<Pips identity={[...new Set(g.commanders.flatMap((c) => c.color_identity.split("")))].join("")} />{/if}</span>
        <span class="res {g.result}">{RESULT_LABEL[g.result]}</span>
      </div>
    </div>
    {#if askDelete}
      <p class="ask glass">{tg.deleteAsk} <button class="danger" onclick={() => remove(g)}>{tg.delete}</button> <button onclick={() => (askDelete = false)}>{tg.keepIt}</button></p>
    {/if}
    <div class="cols" class:wide>
      <div>
        <div class="facts glass">
          <span><small>{tg.when}</small><b>{when(g.played_at, true)}</b></span>
          <span><small>{tg.players}</small><b>{g.players}</b></span>
          {#if g.turns}<span><small>{tg.turns}</small><b>{g.turns}</b></span>{/if}
        </div>
        <div class="opps glass">
          <h4>{tg.opponents}</h4>
          {#each g.opponents as o, i (i)}
            <button class="opp" disabled={!o.commanders.length} onclick={() => showCommander(g, o.commanders[0].oracle_id)} aria-label={o.commanders.length ? t.play.seeCommander(o.name) : o.name}>
              {#if o.commanders[0]?.scryfall_id}<img src={cardImage(o.commanders[0].scryfall_id, "art_crop")} alt="" loading="lazy" />{:else}<span class="oface">{o.name.charAt(0)}</span>{/if}
              <span class="otext">
                <strong>{o.name}</strong>
                {#if o.commanders.length}<small>{o.commanders.map((c) => cn(c.name, c.oracle_id)).join(" + ")}</small>{/if}
              </span>
              {#if o.winner}<span class="won"><Crown size={13} /> {tg.wonBadge}</span>{/if}
              {#if o.commanders.length}<ChevronRight size={16} />{/if}
            </button>
          {:else}
            <p class="muted">{tg.noOpponent}</p>
          {/each}
        </div>
      </div>
      <div class="note glass">
        <h4>{tg.note} <button class="link" onclick={() => (editing = g)}><Pencil size={13} /> {tg.edit}</button></h4>
        {#if g.note}
          <div class="md">{@html markdown(g.note)}</div>
        {:else}
          <p class="muted">{tg.noNote}</p>
        {/if}
      </div>
    </div>
  </article>
{/snippet}

{#snippet stats()}
  {@render totalsBox()}
  {@render nemesisBox()}
  {#if all.length}
    <div class="box glass">
      <h4>{tg.bySize}</h4>
      {#each H.byTableSize(all) as r (r.key)}
        <div class="bar-row"><span>{r.label}</span><span class="track"><span style:width="{r.rate}%"></span></span><b>{r.rate}%</b><small>{tg.nGames(r.games)}</small></div>
      {/each}
    </div>
    <div class="box glass">
      <h4>{tg.byDeck}</h4>
      {#each decks as d (d.key)}
        <button class="deck-row" onclick={() => !d.key.startsWith("n:") && (f = { ...f, deck: Number(d.key) })}>
          {#if d.art}<img src={cardImage(d.art, "art_crop")} alt="" loading="lazy" />{:else}<span class="noimg"></span>{/if}
          <span class="dname">{d.label}</span><small>{d.wins}–{d.losses}</small><b>{d.rate}%</b>
        </button>
      {/each}
    </div>
    <div class="box glass">
      <h4>{tg.last10} <small>{tg.oldestLatest}</small></h4>
      <div class="last">{#each H.lastResults(all) as r, i (i)}<span class={r}>{tg.letters[r]}</span>{/each}</div>
    </div>
    {#if persons.length}
      <div class="box glass">
        <h4>{tg.faceMost} <small>{tg.yourRecord}</small></h4>
        {#each persons.slice(0, 5) as p (p.key)}
          <button class="deck-row" onclick={() => (f = { ...f, opponent: p.key })}>
            {#if p.commander?.scryfall_id}<img class="circle" src={cardImage(p.commander.scryfall_id, "art_crop")} alt="" loading="lazy" />{:else}<span class="noimg circle">{p.name.charAt(0)}</span>{/if}
            <span class="dname">{p.name} <small>· {tg.nGames(p.games)}</small></span>
            <b class={p.wins >= p.losses ? "win" : "loss"}>{p.wins}–{p.losses}</b>
          </button>
        {/each}
      </div>
    {/if}
  {/if}
{/snippet}

<div class="history" class:wide use:swipeBack={leave}>
  {#if error}<p class="error">{error}</p>{/if}
  {#if wide}
    <section class="col list-col glass">
      <div class="top"><button class="back" onclick={onback}><ChevronLeft size={18} /> {tg.home}</button><button class="round add" onclick={() => (adding = true)} aria-label={tg.logGame}><Plus size={20} /></button></div>
      {@render filters()}
      {@render list()}
    </section>
    <section class="col game-col glass">
      {#if current}{@render page(current)}{:else}<p class="muted empty">{tg.chooseGame}</p>{/if}
    </section>
    <section class="col stats-col">{@render stats()}</section>
  {:else if current}
    {@render page(current)}
  {:else}
    <div class="top"><button class="back" onclick={onback}><ChevronLeft size={18} /> {tg.home}</button><h2>{tg.yourGames}</h2><button class="round add" onclick={() => (adding = true)} aria-label={tg.logGame}><Plus size={20} /></button></div>
    {@render filters()}
    {@render totalsBox()}
    {@render nemesisBox()}
    {@render list()}
  {/if}
</div>

{#if editing}{#await import("$lib/LogGame.svelte") then { default: LogGame }}<LogGame initial={toInitial(editing)} onclose={edited} />{/await}{/if}
{#if adding}{#await import("$lib/LogGame.svelte") then { default: LogGame }}<LogGame onclose={edited} />{/await}{/if}
{#if card}
  <CardDetailView
    page="decks"
    oracleId={card.oracle}
    scryfallId={printingOf(card.oracle)}
    list={card.all.map((c) => c.oracle_id)}
    printingFor={printingOf}
    onclose={() => (card = null)}
  />
{/if}

<style>
  /* As tall as the screen, so a swipe back works below a short page too. */
  .history:not(.wide) {
    min-height: 75vh;
  }
  .history {
    max-width: 760px;
    margin: 0 auto;
  }
  .history.wide {
    max-width: 1500px;
    display: grid;
    grid-template-columns: minmax(300px, 1fr) minmax(0, 1.5fr) minmax(300px, 1fr);
    gap: 16px;
    align-items: start;
  }
  .col {
    border-radius: calc(22px * var(--rp));
    padding: 14px;
    max-height: calc(100vh - 140px);
    overflow-y: auto;
  }
  .stats-col {
    padding: 0;
    display: grid;
    gap: 12px;
  }
  .game-col {
    padding: 0;
    overflow: hidden auto;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 12px;
  }
  .top h2 {
    flex: 1;
    margin: 0;
    font-size: 22px;
  }
  .wide .top {
    justify-content: space-between;
  }
  .back {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    background: none;
    border: none;
    padding: 4px 0;
    color: var(--muted);
  }
  .add {
    background: var(--fill);
    color: var(--on-accent);
    border: none;
  }
  .filters {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    margin-bottom: 12px;
    flex-wrap: wrap;
  }
  .sel {
    padding: 0 4px 0 10px;
  }
  .sel.set {
    background: color-mix(in srgb, var(--a1) 20%, transparent);
    border-color: color-mix(in srgb, var(--a1) 55%, transparent);
  }
  .sel select {
    background: none !important;
    border: none !important;
    padding: 6px 4px !important;
    font-size: 14px;
    color: var(--text);
  }
  .totals {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    padding: 10px 8px;
    border-radius: calc(18px * var(--rp));
    margin-bottom: 12px;
    text-align: center;
  }
  .totals span {
    display: flex;
    flex-direction: column;
  }
  .totals small {
    color: var(--muted);
    font-size: 12px;
  }
  .totals b {
    font-size: 22px;
    font-weight: 600;
  }
  .win {
    color: var(--win);
  }
  .loss {
    color: var(--danger);
  }
  .draw {
    color: var(--muted);
  }
  .nemesis {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 14px;
    border-radius: calc(18px * var(--rp));
    margin-bottom: 12px;
  }
  .nemesis > span:last-child {
    display: flex;
    flex-direction: column;
  }
  .nemesis small:first-child {
    font-size: 11px;
    letter-spacing: 0.08em;
    color: var(--muted);
  }
  .nface {
    width: 50px;
    height: 50px;
    border-radius: 50%;
    overflow: hidden;
    border: 2px solid var(--danger);
    display: grid;
    place-items: center;
    flex: none;
    font-weight: 700;
  }
  .nface img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .month {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin: 16px 2px 8px;
  }
  .month h3 {
    margin: 0;
    font-size: 18px;
  }
  .month small {
    color: var(--muted);
  }
  .game {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 10px 0 0;
    margin-bottom: 8px;
    min-height: 72px;
    overflow: hidden;
    border-radius: calc(16px * var(--rp));
    text-align: left;
  }
  .game.on {
    border-color: var(--a1);
    box-shadow: 0 0 12px var(--glow);
  }
  .gart {
    width: 82px;
    align-self: stretch;
    object-fit: cover;
    flex: none;
    -webkit-mask-image: linear-gradient(90deg, #000 70%, transparent);
    mask-image: linear-gradient(90deg, #000 70%, transparent);
  }
  .gtext {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    padding: 8px 0;
  }
  .gtext strong {
    font-weight: 600;
  }
  .gtext small,
  .gtext em {
    font-size: 13px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .faces {
    display: flex;
    flex: none;
  }
  .face {
    position: relative;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    border: 2px solid var(--bg);
    margin-left: -8px;
    background: var(--surface-2);
    display: grid;
    place-items: center;
    font-size: 12px;
    font-weight: 700;
  }
  .face img {
    width: 100%;
    height: 100%;
    border-radius: 50%;
    object-fit: cover;
  }
  .face.winner {
    border-color: var(--a1);
    z-index: 1;
  }
  .crown {
    position: absolute;
    top: -11px;
    left: 50%;
    transform: translateX(-50%);
    color: var(--a1);
    display: flex;
  }
  .empty {
    padding: 20px 4px;
  }
  .page {
    position: relative;
  }
  .strip {
    position: relative;
    height: 230px;
    margin: 0 -14px;
    overflow: hidden;
  }
  .wide .strip,
  .game-col .strip {
    margin: 0;
    height: 260px;
  }
  .strip img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .strip::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, rgba(5, 8, 20, 0.2) 30%, rgba(5, 8, 20, 0.85));
  }
  .strip-top {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 14px;
  }
  .crumb {
    color: #fff;
  }
  .sp {
    flex: 1;
  }
  /* Dark enough to read on the palest art. */
  .act {
    background: rgba(0, 0, 0, 0.7);
    color: #fff;
    border-color: rgba(255, 255, 255, 0.25);
    cursor: pointer;
  }
  .act.del {
    color: #ff8a90;
    border-color: #ff6b74;
  }
  .strip-name {
    position: absolute;
    z-index: 1;
    left: 16px;
    right: 16px;
    bottom: 14px;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .title {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .title strong {
    font-size: 28px;
    font-weight: 600;
    color: #fff;
  }
  .res {
    padding: 5px 14px;
    border-radius: var(--r-pill);
    font-weight: 600;
    color: #fff;
  }
  .res.win {
    background: #1f9e6c;
  }
  .res.loss {
    background: #e0525c;
  }
  .res.draw {
    background: #6d7080;
  }
  .ask {
    padding: 12px;
    border-radius: calc(14px * var(--rp));
    margin: 12px 0 0;
  }
  .danger {
    color: var(--danger);
    border-color: var(--danger);
  }
  .cols {
    display: grid;
    gap: 12px;
    margin-top: 12px;
  }
  .game-col .cols {
    padding: 0 14px 14px;
  }
  .cols.wide {
    grid-template-columns: 1fr 1fr;
  }
  .facts,
  .opps,
  .note,
  .box {
    border-radius: calc(18px * var(--rp));
    padding: 12px 14px;
  }
  .facts {
    display: grid;
    gap: 8px;
    margin-bottom: 12px;
  }
  .facts span {
    display: flex;
    justify-content: space-between;
  }
  .facts small {
    color: var(--muted);
    font-size: 14px;
  }
  .facts b {
    font-weight: 500;
  }
  h4 {
    margin: 0 0 8px;
    font-size: 16px;
    font-weight: 600;
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  h4 small {
    font-weight: 400;
    color: var(--muted);
    font-size: 12px;
  }
  .opp {
    width: 100%;
    background: none;
    border: none;
    border-radius: 0;
    color: inherit;
    text-align: left;
    opacity: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 0;
    border-bottom: 1px solid var(--edge);
  }
  .opp:last-child {
    border-bottom: none;
  }
  .opp img,
  .oface {
    width: 56px;
    height: 38px;
    border-radius: calc(6px * var(--rs));
    object-fit: cover;
    flex: none;
    display: grid;
    place-items: center;
    background: var(--surface-2);
    font-weight: 700;
  }
  .otext {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .otext small {
    color: var(--muted);
    font-size: 13px;
  }
  .won {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 10px;
    border-radius: var(--r-pill);
    background: var(--fill);
    color: var(--on-accent);
    font-size: 13px;
  }
  .link {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: none;
    border: none;
    padding: 0;
    color: var(--a1);
    font-size: 14px;
    font-weight: 400;
  }
  .md :global(p),
  .md :global(ul) {
    margin: 0 0 8px;
  }
  .bar-row {
    display: grid;
    grid-template-columns: 80px 1fr 40px 64px;
    align-items: center;
    gap: 8px;
    padding: 3px 0;
    font-size: 14px;
  }
  .bar-row small {
    color: var(--muted);
  }
  .track {
    height: 7px;
    border-radius: 4px;
    background: var(--surface-2);
    overflow: hidden;
  }
  .track span {
    display: block;
    height: 100%;
    background: var(--a1);
  }
  .deck-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 0;
    background: none;
    border: none;
    border-radius: 0;
    text-align: left;
  }
  .deck-row img,
  .noimg {
    width: 40px;
    height: 28px;
    border-radius: calc(5px * var(--rs));
    object-fit: cover;
    background: var(--surface-2);
    display: grid;
    place-items: center;
    font-weight: 700;
    flex: none;
  }
  .circle {
    width: 30px !important;
    height: 30px !important;
    border-radius: 50% !important;
  }
  .dname {
    flex: 1;
  }
  .dname small,
  .deck-row > small {
    color: var(--muted);
  }
  .last {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .last span {
    width: 26px;
    height: 26px;
    border-radius: calc(7px * var(--rs));
    display: grid;
    place-items: center;
    font-size: 12px;
    font-weight: 700;
    color: #0b0b12;
  }
  .last .win {
    background: #3ddc97;
  }
  .last .loss {
    background: #ff6b74;
  }
  .last .draw {
    background: #9a9cab;
  }
  .error {
    color: var(--danger);
  }
</style>
