<script lang="ts">
  // Log a game (round 25 + round 36): a sheet over the screen on the phone, a dialog on the PC.
  // Deck (last played first, strip of recent decks), result, players 2-6, opponents (profile or
  // "Player N", commanders, crown on each winner: a team wins together), when, short note. Also edits a logged game.
  import { cn } from "$lib/cardnames.svelte";
  import { onMount } from "svelte";
  import { t } from "$lib/i18n";
  const tg = t.games;
  import Trophy from "@lucide/svelte/icons/trophy";
  import Skull from "@lucide/svelte/icons/skull";
  import Handshake from "@lucide/svelte/icons/handshake";
  import X from "@lucide/svelte/icons/x";
  import Crown from "@lucide/svelte/icons/crown";
  import Calendar from "@lucide/svelte/icons/calendar";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import UserPlus from "@lucide/svelte/icons/user-plus";
  import {
    cardImage,
    gameDefaults,
    home,
    profiles,
    saveGame,
    saveProfile,
    type CommanderRef,
    type GameInput,
    type GameResult,
    type HomeDeck,
    type Profile,
  } from "$lib/api";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import CommanderSearch from "$lib/CommanderSearch.svelte";
  import { fromLocalInput, longWhen, toLocalInput } from "$lib/when";
  import { portal } from "$lib/portal";
  import MarkdownEditor from "$lib/MarkdownEditor.svelte";
  import { backable } from "$lib/back";
  import { dragClose } from "$lib/dragclose";

  /** A seat at the table other than yours, while editing. */
  type Seat = { profile: string | null; name: string; commanders: CommanderRef[]; winner: boolean };

  let {
    initial = null,
    deck: forDeck = null,
    onclose,
  }: {
    /** A logged game to edit, or a game to pre-fill (from Play a game: id null). */
    initial?: (Omit<GameInput, "opponents" | "result"> & { result: GameResult | null; opponents: Seat[] }) | null;
    /** `saved`: the game was saved (the caller reloads). */
    onclose: (saved: boolean) => void;
    /** A new game with this deck (a deck's long-press menu). */
    deck?: number | null;
  } = $props();

  let decks = $state<HomeDeck[]>([]);
  let recent = $state<number[]>([]);
  let people = $state<Profile[]>([]);
  let deckId = $state<number | null>(null);
  let result = $state<GameResult | null>(null);
  let players = $state(4);
  let seats = $state<Seat[]>([]);
  let playedAt = $state(Math.round(Date.now() / 1000));
  let note = $state("");
  let turns = $state<number | null>(null);
  let editingWhen = $state(false);
  let chooseDeck = $state(false);
  let error = $state("");
  let busy = $state(false);
  let touched = $state(false);
  let askDiscard = $state(false);

  // The one open picker: a profile for seat i, or a commander search for seat i.
  let picker = $state<{ kind: "profile" | "commander"; seat: number } | null>(null);
  let newName = $state("");

  const deck = $derived(decks.find((d) => d.id === deckId) ?? null);
  const strip = $derived(
    [...recent, ...decks.filter((d) => !d.planned).map((d) => d.id)]
      .filter((id, i, all) => all.indexOf(id) === i)
      .slice(0, 8)
      .map((id) => decks.find((d) => d.id === id)!)
      .filter(Boolean),
  );

  const guest = (i: number): Seat => ({ profile: null, name: tg.player(i + 2), commanders: [], winner: false });

  // The seat list follows the number of players (your seat is not in it).
  function setPlayers(n: number) {
    touched = true;
    players = n;
    const next = seats.slice(0, n - 1);
    while (next.length < n - 1) next.push(guest(next.length));
    seats = next;
  }

  onMount(async () => {
    try {
      const [h, p, defaults] = await Promise.all([home(), profiles(), gameDefaults()]);
      decks = h.decks;
      recent = h.recently_played;
      people = p;
      if (initial) {
        deckId = initial.deck_id;
        result = initial.result;
        players = initial.players;
        seats = initial.opponents.map((o) => ({ ...o, commanders: [...o.commanders] }));
        while (seats.length < players - 1) seats.push(guest(seats.length));
        playedAt = initial.played_at;
        note = initial.note;
        turns = initial.turns;
      } else {
        deckId = forDeck ?? defaults.deck_id ?? h.recently_played[0] ?? h.decks.find((d) => !d.planned)?.id ?? null;
        setPlayers(defaults.players);
        touched = false;
      }
    } catch (e) {
      error = String(e);
    }
  });

  function setResult(r: GameResult) {
    if (result === r) return;
    touched = true;
    result = r;
    // The crowns belonged to the other result: start again (a teammate is then crowned by hand).
    seats = seats.map((s) => ({ ...s, winner: false }));
  }

  /** "Who won", you: on = a win, together with whoever is already crowned; off = the others won without you. */
  function crownMe() {
    touched = true;
    result = result === "win" ? "loss" : "win";
  }

  /** The crown of another player, on or off. Several can wear it (a team); in a game you won, it marks a teammate. */
  function crown(i: number) {
    touched = true;
    seats[i].winner = !seats[i].winner;
    if (seats[i].winner && result !== "win") result = "loss";
  }

  function openPicker(kind: "profile" | "commander", seat: number) {
    picker = picker?.kind === kind && picker.seat === seat ? null : { kind, seat };
    newName = "";
  }

  function pickProfile(p: Profile | null) {
    if (!picker) return;
    const i = picker.seat;
    touched = true;
    seats[i] = { ...seats[i], profile: p?.uid ?? null, name: p?.name ?? tg.player(i + 2) };
    picker = null;
  }

  async function createProfile() {
    const name = newName.trim();
    if (!name) return;
    try {
      await saveProfile(null, name, false);
      people = await profiles();
      pickProfile(people.find((p) => p.name === name && !p.is_me) ?? null);
    } catch (e) {
      error = String(e);
    }
  }

  function pickCommander(c: CommanderRef) {
    if (!picker) return;
    const i = picker.seat;
    touched = true;
    if (!seats[i].commanders.some((x) => x.oracle_id === c.oracle_id)) seats[i].commanders = [...seats[i].commanders, c].slice(0, 2);
    picker = null;
  }

  function dropCommander(i: number, oracle: string) {
    touched = true;
    seats[i].commanders = seats[i].commanders.filter((c) => c.oracle_id !== oracle);
  }

  function close() {
    if (touched && !askDiscard) {
      askDiscard = true;
      return;
    }
    onclose(false);
  }

  // Android's back gesture: closes the sheet (asking first when something was filled in), not the app.
  // Still open and asking: it stays registered, so the next back gesture answers "Discard".
  onMount(() =>
    backable(() => {
      close();
      return askDiscard;
    }),
  );

  async function save() {
    if (!result) {
      error = tg.chooseResult;
      return;
    }
    busy = true;
    error = "";
    try {
      await saveGame({
        id: initial?.id ?? null,
        deck_id: deckId,
        result,
        players,
        opponents: seats.map((s) => ({ profile: s.profile, name: s.name, commanders: s.commanders.map((c) => c.oracle_id), winner: s.winner })),
        played_at: playedAt,
        turns,
        note,
      });
      onclose(true);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  const initialOf = (s: Seat, i: number) => (s.profile ? s.name.charAt(0).toUpperCase() : String(i + 2));
  const faceHue = (s: string) => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);
</script>

<div class="layer" use:portal>
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" onclick={close}></div>
<div class="sheet glass" use:dragClose={close} role="dialog" aria-modal="true" aria-label={tg.logGame}>
  <div class="grab"></div>
  <header>
    <h2>{initial?.id ? tg.editGame : tg.logGame}</h2>
    <button class="round" onclick={close} aria-label={t.common.close}><X size={20} /></button>
  </header>

  <div class="body">
    <h3>{tg.deck}</h3>
    <button class="deck-row" onclick={() => (chooseDeck = !chooseDeck)}>
      {#if deck?.commanders[0]}
        <img src={cardImage(deck.commanders[0].scryfall_id, "art_crop")} alt="" />
      {:else}
        <span class="noart"></span>
      {/if}
      <span class="deck-name">
        <strong>{deck?.name ?? tg.noDeck}</strong>
        {#if deck}<Pips identity={deck.color_identity} size={12} />{/if}
        {#if deck?.record.last_played && deck.id === recent[0]}<small class="muted">{tg.playedLast}</small>{/if}
      </span>
      {#if deck}<Hex n={deck.bracket} size={26} />{/if}
      <ChevronDown size={18} />
    </button>
    {#if chooseDeck}
      <ul class="deck-list">
        {#each decks as d (d.id)}
          <li>
            <button class:on={d.id === deckId} onclick={() => ((deckId = d.id), (chooseDeck = false), (touched = true))}>
              {#if d.commanders[0]}<img src={cardImage(d.commanders[0].scryfall_id, "art_crop")} alt="" loading="lazy" />{/if}
              <span>{d.name}</span>
              <Pips identity={d.color_identity} size={11} />
            </button>
          </li>
        {/each}
      </ul>
    {:else if strip.length > 1}
      <div class="strip">
        {#each strip as d (d.id)}
          <button class:on={d.id === deckId} onclick={() => ((deckId = d.id), (touched = true))} title={d.name}>
            {#if d.commanders[0]}<img src={cardImage(d.commanders[0].scryfall_id, "art_crop")} alt={d.name} loading="lazy" />{:else}<span>{d.name}</span>{/if}
          </button>
        {/each}
      </div>
    {/if}

    <h3>{tg.result}</h3>
    <div class="results">
      <button class="res win" class:on={result === "win"} onclick={() => setResult("win")}><Trophy size={20} /> {tg.win}</button>
      <button class="res loss" class:on={result === "loss"} onclick={() => setResult("loss")}><Skull size={20} /> {tg.loss}</button>
      <button class="res draw" class:on={result === "draw"} onclick={() => setResult("draw")}><Handshake size={20} /> {tg.draw}</button>
    </div>

    <h3>{tg.players} <small class="muted">{tg.youIncluded}</small></h3>
    <div class="players">
      {#each [2, 3, 4, 5, 6] as n (n)}
        <button class:soft={players === n} onclick={() => setPlayers(n)}>{n}</button>
      {/each}
    </div>

    <h3>{tg.opponents} <small class="muted">{tg.tapName}</small></h3>
    <ul class="seats">
      {#each seats as s, i (i)}
        <li class="seat" class:won={s.winner} class:guest={!s.profile}>
          <div class="seat-row">
            <span class="face" style:background={s.profile ? `hsl(${faceHue(s.name)}, 45%, 45%)` : "#b08a2e"}>{initialOf(s, i)}</span>
            <button class="who" onclick={() => openPicker("profile", i)}>
              <strong>{s.name}</strong>
              <small class="muted">
                {s.commanders.length ? s.commanders.map((c) => cn(c.name, c.oracle_id)).join(" + ") : s.profile ? tg.cmdOptional : tg.noProfileCmd}
              </small>
            </button>
            {#each s.commanders as c (c.oracle_id)}
              <button class="cmd" onclick={() => dropCommander(i, c.oracle_id)} title={tg.removeName(cn(c.name, c.oracle_id))}>
                {#if c.scryfall_id}<img src={cardImage(c.scryfall_id, "art_crop")} alt={cn(c.name, c.oracle_id)} />{:else}{c.name.charAt(0)}{/if}
              </button>
            {/each}
            {#if s.commanders.length < 2}
              <button class="add" onclick={() => openPicker("commander", i)}>+ {s.commanders.length ? tg.partner : tg.cmdr}</button>
            {/if}
            <button class="crown" class:on={s.winner} onclick={() => crown(i)} aria-label={tg.wonName(s.name)}>
              <Crown size={16} />
            </button>
          </div>

          {#if picker?.seat === i && picker.kind === "profile"}
            <div class="picker">
              {#each people.filter((p) => !p.is_me) as p (p.id)}
                <button class:on={p.uid === s.profile} onclick={() => pickProfile(p)}>{p.name}</button>
              {/each}
              <button onclick={() => pickProfile(null)}>{tg.player(i + 2)}</button>
              <form class="new" onsubmit={(e) => (e.preventDefault(), createProfile())}>
                <input bind:value={newName} placeholder={tg.newProfile} autocapitalize="words" />
                <button type="submit" disabled={!newName.trim()} aria-label={tg.createProfile}><UserPlus size={16} /></button>
              </form>
            </div>
          {:else if picker?.seat === i && picker.kind === "commander"}
            <CommanderSearch onpick={pickCommander} />
          {/if}
        </li>
      {/each}
    </ul>

    <h3>{tg.whoWon} <small class="muted">{tg.whoWonHint}</small></h3>
    <div class="winners">
      <button class:soft={result === "win"} aria-pressed={result === "win"} onclick={crownMe}><Trophy size={15} /> {tg.you}</button>
      {#each seats as s, i (i)}
        <button class:soft={s.winner} aria-pressed={s.winner} onclick={() => crown(i)}><Crown size={15} /> {s.name}</button>
      {/each}
      <button class:soft={result === "draw"} onclick={() => setResult("draw")}><Handshake size={15} /> {tg.nobody}</button>
    </div>
    {#if result === "loss" && !seats.some((s) => s.winner)}<p class="hint-line">{tg.lossHint}</p>{/if}
    {#if result === "win" && seats.some((s) => s.winner)}<p class="hint-line">{tg.teamWin(seats.filter((s) => s.winner).map((s) => s.name).join(", "))}</p>{/if}

    <h3>{tg.when}</h3>
    {#if editingWhen}
      <input
        class="when-input"
        type="datetime-local"
        value={toLocalInput(playedAt)}
        onchange={(e) => {
          const v = e.currentTarget.value;
          if (v) playedAt = fromLocalInput(v);
          touched = true;
        }}
      />
    {:else}
      <button class="when" onclick={() => (editingWhen = true)}>
        <Calendar size={18} /> <span>{longWhen(playedAt)}</span> <small class="muted">{tg.change}</small>
      </button>
    {/if}

    <h3>{tg.note}</h3>
    <MarkdownEditor bind:value={note} oninput={() => (touched = true)} rows={3} placeholder={tg.noteHint} />
    <p class="md-hint muted">{tg.markdown}</p>

    {#if error}<p class="error">{error}</p>{/if}
    {#if askDiscard}
      <p class="ask">{tg.discardAsk} <button class="link" onclick={() => onclose(false)}>{tg.discard}</button> <button class="link" onclick={() => (askDiscard = false)}>{tg.keepEditing}</button></p>
    {/if}
  </div>

  <footer>
    <button class="discard" onclick={close}>{tg.discard}</button>
    <button class="primary save" disabled={busy || !result} onclick={save}>{busy ? tg.saving : initial?.id ? tg.saveChanges : tg.saveGame}</button>
  </footer>
</div>
</div>

<style>
  .md-hint {
    font-size: 12px;
    margin: 4px 2px 0;
  }
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 40;
    background: rgba(0, 0, 0, 0.55);
    backdrop-filter: blur(3px);
  }
  .sheet {
    position: fixed;
    z-index: 41;
    left: 0;
    right: 0;
    bottom: 0;
    max-height: 94vh;
    display: flex;
    flex-direction: column;
    border-radius: calc(26px * var(--rp)) calc(26px * var(--rp)) 0 0;
    background: linear-gradient(180deg, var(--bg2), var(--bg) 60%);
    padding-bottom: env(safe-area-inset-bottom);
  }
  @media (min-width: 900px) {
    .sheet {
      left: 50%;
      right: auto;
      bottom: auto;
      top: 50%;
      transform: translate(-50%, -50%);
      width: 560px;
      max-height: 88vh;
      border-radius: calc(24px * var(--rp));
    }
    .grab {
      display: none;
    }
  }
  .grab {
    width: 44px;
    height: 5px;
    border-radius: 3px;
    background: var(--faint);
    margin: 8px auto 0;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 18px 4px;
  }
  header h2 {
    font-size: 22px;
    margin: 0;
  }
  .body {
    overflow-y: auto;
    padding: 0 18px 12px;
  }
  h3 {
    font-size: 12px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
    margin: 16px 2px 8px;
    display: flex;
    justify-content: space-between;
    font-weight: 600;
  }
  h3 small {
    text-transform: none;
    letter-spacing: 0;
    font-weight: 400;
  }
  .deck-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 12px 0 0;
    overflow: hidden;
    border-radius: calc(14px * var(--rp));
    text-align: left;
  }
  .deck-row img,
  .noart {
    width: 86px;
    height: 54px;
    object-fit: cover;
    flex: none;
  }
  .deck-name {
    flex: 1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 6px;
    min-width: 0;
  }
  .deck-name small {
    width: 100%;
    font-size: 12px;
  }
  .strip {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    margin-top: 8px;
  }
  .strip button {
    flex: none;
    width: 62px;
    height: 40px;
    padding: 0;
    overflow: hidden;
    border-radius: calc(8px * var(--rs));
    opacity: 0.75;
  }
  .strip button.on {
    opacity: 1;
    outline: 2px solid var(--a1);
  }
  .strip img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .strip span {
    font-size: 10px;
  }
  .deck-list {
    list-style: none;
    margin: 8px 0 0;
    padding: 0;
    max-height: 260px;
    overflow-y: auto;
    display: grid;
    gap: 4px;
  }
  .deck-list button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 10px 0 0;
    overflow: hidden;
    border-radius: calc(10px * var(--rs));
    text-align: left;
  }
  .deck-list button.on {
    border-color: var(--a1);
  }
  .deck-list img {
    width: 56px;
    height: 36px;
    object-fit: cover;
  }
  .deck-list span {
    flex: 1;
  }
  .results {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .res {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 12px 0;
    border-radius: calc(14px * var(--rp));
  }
  .res.win :global(svg) {
    color: var(--win);
  }
  .res.loss :global(svg) {
    color: var(--danger);
  }
  .res.on.win {
    background: color-mix(in srgb, var(--win) 22%, transparent);
    border-color: var(--win);
  }
  .res.on.loss {
    background: color-mix(in srgb, var(--danger) 24%, transparent);
    border-color: var(--danger);
  }
  .res.on.draw {
    background: color-mix(in srgb, var(--text) 14%, transparent);
    border-color: var(--text-soft);
  }
  .players {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 8px;
  }
  .players button {
    padding: 10px 0;
    font-weight: 600;
  }
  .seats {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 8px;
  }
  .seat {
    border: 1px solid var(--edge);
    border-radius: calc(14px * var(--rp));
    background: var(--glass);
    padding: 8px 10px;
  }
  .seat.guest {
    border-style: dashed;
  }
  .seat.won {
    border-color: var(--a1);
    box-shadow: 0 0 12px var(--glow);
  }
  .seat-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .face {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: #fff;
    font-weight: 700;
    font-size: 13px;
    flex: none;
  }
  .who {
    flex: 1 1 0;
    width: 0;
    min-width: 0;
    overflow: hidden;
    display: block;
    background: none;
    border: none;
    padding: 0 0 0 2px;
    text-align: left;
  }
  .who strong,
  .who small {
    display: block;
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .who small {
    font-size: 12px;
  }
  .cmd {
    width: 44px;
    height: 32px;
    padding: 0;
    overflow: hidden;
    border-radius: calc(7px * var(--rs));
    flex: none;
  }
  .cmd img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .add {
    flex: none;
    white-space: nowrap;
    padding: 5px 10px;
    border-radius: var(--r-pill);
    font-size: 13px;
  }
  /* Always the same round size at the right edge: the name gets shorter, never the buttons. */
  .crown {
    flex: none;
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    padding: 0;
    border-radius: 50%;
    color: var(--muted);
    font-size: 13px;
  }
  .crown.on {
    background: var(--fill);
    color: var(--on-accent);
    border-color: transparent;
  }
  .picker {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
  .picker > button {
    border-radius: var(--r-pill);
    padding: 5px 12px;
    font-size: 14px;
  }
  .picker > button.on {
    border-color: var(--a1);
  }
  .new {
    display: flex;
    gap: 6px;
    width: 100%;
  }
  .new input {
    flex: 1;
  }
  .winners {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .winners button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    border-radius: var(--r-pill);
    font-size: 14px;
  }
  .hint-line {
    margin: 6px 2px 0;
    font-size: 13px;
    color: var(--muted);
  }
  .when {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    border-radius: calc(14px * var(--rp));
    padding: 12px 14px;
    text-align: left;
  }
  .when :global(svg) {
    color: var(--a1);
  }
  .when span {
    flex: 1;
  }
  .when-input {
    width: 100%;
  }
  .error {
    color: var(--danger);
  }
  .ask {
    font-size: 14px;
  }
  .link {
    background: none;
    border: none;
    color: var(--a1);
    padding: 0 6px;
    text-decoration: underline;
  }
  footer {
    display: grid;
    grid-template-columns: 1fr 1.7fr;
    gap: 10px;
    padding: 12px 18px 16px;
    border-top: 1px solid var(--edge);
  }
  footer button {
    padding: 14px 0;
    border-radius: var(--r-pill);
    font-size: 16px;
    font-weight: 600;
  }
</style>
