<script lang="ts">
  import { cn } from "$lib/cardnames.svelte";
  import { prefs } from "$lib/prefs.svelte";
  import { t } from "$lib/i18n";
  const tp = t.play;
  // Play a game, set-up (rounds 35-36): players 2-6, starting life, seats in table order (you with your
  // deck; others "Player N" until a profile is loaded; commanders optional, two for partners), the
  // table preview (tap two seats to swap them), who starts.
  import ReadyCheck from "$lib/ReadyCheck.svelte";
  import { onMount, untrack } from "svelte";
  import { backable } from "$lib/back";
  import User from "@lucide/svelte/icons/user";
  import GripVertical from "@lucide/svelte/icons/grip-vertical";
  import Dices from "@lucide/svelte/icons/dices";
  import X from "@lucide/svelte/icons/x";
  import { cardImage, gameDefaults, home, keep, profiles, remember, saveProfile, type CommanderRef, type HomeDeck, type Profile } from "$lib/api";
  import CommanderSearch from "$lib/CommanderSearch.svelte";
  import { enemies, facingRows, MODES, newTable, roleOf, teamsChosen, teamsFor, teamsValid, type Mode, type Seat, type Table } from "$lib/table";
  import { SEAT_HUES } from "$lib/seats";

  let {
    onstart,
    oncancel,
    opponent = null,
    deck: chosen = null,
  }: { onstart: (t: Table) => void; oncancel: () => void; /** A profile's uid to seat first among the others. */ opponent?: string | null; /** The deck to play (Recon's "Play a game"). */ deck?: number | null } = $props();
  onMount(() => backable(() => oncancel()));

  // `team`: the player's team where teams are chosen (Two-Headed Giant, Teams); it follows them when seats move.
  type SetupSeat = Seat & { key: number; team: number };
  let decks = $state<HomeDeck[]>([]);
  let people = $state<Profile[]>([]);
  let seats = $state<SetupSeat[]>([]);
  // The mode (Free-for-all, Two-Headed Giant…), remembered for the next game.
  let mode = $state<Mode>(MODES.some((m) => m.id === remember("playMode", "ffa")) ? remember<Mode>("playMode", "ffa") : "ffa");
  const modeInfo = $derived(MODES.find((m) => m.id === mode)!);
  // Two-Headed Giant counts the team's shared life (60 in Commander).
  const lifeChoices = $derived(mode === "2hg" ? [30, 50, 60] : [20, 30, 40]);
  let life = $state(untrack(() => (mode === "2hg" ? 60 : prefs.startLife)));
  let otherLife = $state(false);
  let starter = $state<"random" | number>("random");
  let choosing = $state(false); // "I'll choose": the next tap on the preview picks who starts
  let swapFrom = $state<number | null>(null);
  let picker = $state<{ kind: "profile" | "commander" | "deck"; seat: number } | null>(null);
  // Back closes an open picker before leaving the set-up.
  $effect(() => (picker ? backable(() => void (picker = null)) : undefined));
  let newName = $state("");
  let error = $state("");
  let nextKey = 0;

  const deckOf = (id: number | null) => decks.find((d) => d.id === id) ?? null;
  const myDeck = $derived(deckOf(seats.find((s) => s.me)?.deckId ?? null));
  let readyFor = $state<number | null>(null);
  const deckCommanders = (d: HomeDeck | null) => (d?.commanders ?? []).map((c) => ({ oracle_id: c.oracle_id, name: c.name, scryfall_id: c.scryfall_id }));
  const guest = (i: number): SetupSeat => ({ key: nextKey++, profile: null, name: tp.player(i + 1), me: false, deckId: null, commanders: [], team: 0 });

  onMount(async () => {
    try {
      const [h, p, defaults] = await Promise.all([home(), profiles(), gameDefaults()]);
      decks = h.decks.filter((d) => !d.planned);
      people = p;
      const me = p.find((x) => x.is_me);
      const deck = deckOf(chosen) ?? deckOf(defaults.deck_id) ?? deckOf(h.recently_played[0]) ?? decks[0] ?? null;
      seats = [{ key: nextKey++, profile: me?.uid ?? null, name: me?.name ?? tp.player(1), me: true, deckId: deck?.id ?? null, commanders: deckCommanders(deck), team: 0 }];
      setPlayers(modeInfo.players.includes(defaults.players) ? defaults.players : modeInfo.players[0]);
      const them = opponent ? p.find((x) => x.uid === opponent) : null;
      const seat = seats.findIndex((s) => !s.me);
      if (them && seat >= 0) {
        picker = { kind: "profile", seat };
        pickProfile(them);
      }
    } catch (e) {
      error = String(e);
    }
  });

  function setMode(m: Mode) {
    const was = mode;
    mode = m;
    keep("playMode", m);
    const allowed = MODES.find((x) => x.id === m)!.players;
    if (!allowed.includes(seats.length)) setPlayers(allowed.reduce((a, b) => (Math.abs(b - seats.length) < Math.abs(a - seats.length) ? b : a)));
    if (m === "2hg" && was !== "2hg") ((life = 60), (otherLife = false));
    if (m !== "2hg" && was === "2hg") ((life = prefs.startLife), (otherLife = false));
    if (m === "archenemy") ((starter = "random"), (choosing = false));
    resetTeams();
  }
  /** Teams back to the mode's usual seating (A B A B, or A A B B in Two-Headed Giant). */
  function resetTeams() {
    const d = teamsFor(mode, seats.length);
    seats = seats.map((s, i) => ({ ...s, team: d?.[i] ?? 0 }));
  }
  const toggleTeam = (i: number) => (seats[i].team = 1 - seats[i].team);
  // The seats as the table will see them, for the team labels (`list`: an order being dragged).
  const shapeOf = (list: SetupSeat[]) =>
    ({ mode, team: (teamsChosen(mode) ? list.map((s) => s.team) : teamsFor(mode, list.length)) ?? undefined, seats: list }) as unknown as Table;
  const shape = $derived(shapeOf(seats));
  const teamsOk = $derived(!shape.team || !teamsChosen(mode) || teamsValid(shape.team));
  const role = (i: number) => {
    if (mode === "star") return tp.against(enemies(shape, i).map((e) => seats[e]?.name).join(" & "));
    return roleOf(shape, i);
  };
  const hueOfTeam = (team: number) => [205, 15][team];
  const teamHue = (i: number) => (shape.team ? hueOfTeam(shape.team[i]) : null);

  function setPlayers(n: number) {
    const next = seats.slice(0, n);
    // Your seat stays, wherever it is.
    if (!next.some((s) => s.me)) next[next.length - 1] = seats.find((s) => s.me)!;
    while (next.length < n) next.push(guest(next.length));
    seats = next;
    resetTeams();
    if (typeof starter === "number" && starter >= n) starter = "random";
  }

  function rename() {
    // Guests are named after their seat number, so the names follow a reorder.
    seats = seats.map((s, i) => (s.profile || s.me ? s : { ...s, name: tp.player(i + 1) }));
  }

  function move(from: number, to: number) {
    if (from === to) return;
    const list = [...seats];
    const [s] = list.splice(from, 1);
    list.splice(to, 0, s);
    seats = list;
    rename();
  }

  function swap(a: number, b: number) {
    const list = [...seats];
    [list[a], list[b]] = [list[b], list[a]];
    seats = list;
    rename();
  }

  function tapPreview(i: number) {
    if (choosing) {
      starter = i;
      choosing = false;
      return;
    }
    if (swapFrom === null) swapFrom = i;
    else {
      if (swapFrom !== i) swap(swapFrom, i);
      swapFrom = null;
    }
  }

  function openPicker(kind: "profile" | "commander" | "deck", seat: number) {
    picker = picker?.kind === kind && picker.seat === seat ? null : { kind, seat };
    newName = "";
  }

  function pickProfile(p: Profile | null) {
    if (!picker) return;
    const i = picker.seat;
    // An opponent with known commanders and none chosen yet: their usual one (saved, else most played).
    const usual = !seats[i].me && !seats[i].commanders.length ? p?.commanders[0]?.commanders : undefined;
    seats[i] = {
      ...seats[i],
      profile: p?.uid ?? null,
      name: p?.name ?? tp.player(seats[i].me ? 1 : i + 1),
      commanders: usual ? usual.map((c) => ({ oracle_id: c.oracle_id, name: c.name, scryfall_id: c.scryfall_id })) : seats[i].commanders,
    };
    picker = null;
  }

  async function createProfile() {
    const name = newName.trim();
    if (!name || !picker) return;
    try {
      const me = seats[picker.seat].me;
      await saveProfile(null, name, me && !people.some((p) => p.is_me));
      people = await profiles();
      pickProfile(people.find((p) => p.name === name) ?? null);
    } catch (e) {
      error = String(e);
    }
  }

  function pickCommander(c: CommanderRef) {
    if (!picker) return;
    const i = picker.seat;
    if (!seats[i].commanders.some((x) => x.oracle_id === c.oracle_id))
      seats[i].commanders = [...seats[i].commanders, { oracle_id: c.oracle_id, name: c.name, scryfall_id: c.scryfall_id }].slice(0, 2);
    picker = null;
  }

  function pickDeck(d: HomeDeck) {
    if (!picker) return;
    const i = picker.seat;
    seats[i] = { ...seats[i], deckId: d.id, commanders: deckCommanders(d) };
    picker = null;
  }

  function start() {
    const n = seats.length;
    const first = starter === "random" ? Math.floor(Math.random() * n) : starter;
    onstart(newTable(seats.map(({ key: _k, team: _t, ...s }) => s), life, first, Date.now(), mode, shape.team));
  }

  const rows = $derived(facingRows(seats.length));
  const sub = (s: SetupSeat) => {
    if (s.me) {
      const d = deckOf(s.deckId);
      return [s.profile ? tp.yourProfile : tp.you, d ? tp.deckName(d.name) : tp.noDeck].join(" · ");
    }
    if (s.commanders.length) return s.commanders.map((c) => cn(c.name, c.oracle_id)).join(" + ");
    return s.profile ? tp.noCommander : tp.tapProfile;
  };

  // Reordering the list: drag the handle up or down.
  // `height`: the dragged row plus the gap (how far the others slide); `centres`: each row's middle when
  // the drag began (rows differ in height: usual commanders, an open picker), `min`/`max`: how far it goes.
  let drag = $state<{ from: number; dy: number; height: number; centres: number[]; min: number; max: number } | null>(null);
  let startY = 0;
  function dragStart(e: PointerEvent, i: number) {
    const row = (e.currentTarget as HTMLElement).closest("li")!;
    const rects = [...row.parentElement!.children].map((li) => li.getBoundingClientRect());
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    startY = e.clientY;
    const own = rects[i];
    drag = {
      from: i,
      dy: 0,
      height: own.height + 8,
      centres: rects.map((r) => r.top + r.height / 2),
      min: rects[0].top - own.top,
      max: rects[rects.length - 1].bottom - own.bottom,
    };
  }
  function dragMove(e: PointerEvent) {
    // Kept within the list, so the row never leaves it.
    if (drag) drag.dy = Math.max(drag.min, Math.min(drag.max, e.clientY - startY));
  }
  // Where the dragged row would land: the other rows slide aside to make room, the numbers and the
  // table preview follow, so the drop is never blind.
  // It takes the place of every row whose middle its own middle has passed.
  const dragTo = $derived.by(() => {
    if (!drag) return null;
    const { from, dy, centres } = drag;
    const c = centres[from] + dy;
    return from + centres.filter((m, j) => j > from && m < c).length - centres.filter((m, j) => j < from && m > c).length;
  });
  /** Position row `i` takes once dropped (its own index without a drag). */
  function landing(i: number) {
    if (!drag || dragTo === null) return i;
    if (i === drag.from) return dragTo;
    if (drag.from < i && i <= dragTo) return i - 1;
    if (dragTo <= i && i < drag.from) return i + 1;
    return i;
  }
  function rowShift(i: number) {
    if (!drag) return undefined;
    if (i === drag.from) return `translateY(${drag.dy}px)`;
    const d = landing(i) - i;
    return d ? `translateY(${d * drag.height}px)` : undefined;
  }
  // The table preview during a drag: the order as it will be.
  const shown = $derived.by(() => {
    if (!drag || dragTo === null) return seats;
    const list = [...seats];
    const [s] = list.splice(drag.from, 1);
    list.splice(dragTo, 0, s);
    return list;
  });
  const shownShape = $derived(drag ? shapeOf(shown) : shape);
  function dragEnd() {
    if (!drag) return;
    const to = dragTo ?? drag.from;
    move(drag.from, to);
    drag = null;
  }
</script>

<div class="setup">
  <header>
    <h2>{tp.title}</h2>
    <button class="round" onclick={oncancel} aria-label={t.common.cancel}><X size={20} /></button>
  </header>

  <h3>{tp.mode}</h3>
  <div class="chips modes">
    {#each MODES as m (m.id)}
      <button class:soft={mode === m.id} onclick={() => setMode(m.id)}>{m.name}</button>
    {/each}
  </div>
  <p class="about">{modeInfo.about}</p>

  <h3>{tp.players}</h3>
  <div class="chips five">
    {#each [2, 3, 4, 5, 6] as n (n)}
      <button class:soft={seats.length === n} disabled={!modeInfo.players.includes(n)} onclick={() => setPlayers(n)}>{n}</button>
    {/each}
  </div>

  <h3>{mode === "2hg" ? tp.lifeTeam : tp.startingLife}</h3>
  <div class="chips four">
    {#each lifeChoices as n (n)}
      <button class:soft={life === n && !otherLife} onclick={() => ((life = n), (otherLife = false))}>{n}</button>
    {/each}
    {#if otherLife}
      <input type="number" min="1" max="999" bind:value={life} aria-label={tp.startingLife} />
    {:else}
      <button onclick={() => (otherLife = true)}>{tp.other}</button>
    {/if}
  </div>

  <h3>{tp.seats} <small>{tp.seatsHint}</small></h3>
  <ul class="seats">
    {#each seats as s, i (s.key)}
      <li
        class="seat glass"
        class:dragging={drag?.from === i}
        class:sliding={drag !== null && drag.from !== i}
        style:transform={rowShift(i)}
      >
        <div class="row">
          <span class="num" style:background="hsl({SEAT_HUES[landing(i)]}, 55%, 45%)">{landing(i) + 1}</span>
          {#if teamsChosen(mode)}
            <button class="teampick" style:--th={hueOfTeam(s.team)} onclick={() => toggleTeam(i)} aria-label={tp.teamTap("AB"[s.team])} title={tp.teamTap("AB"[s.team])}
              >{"AB"[s.team]}</button
            >
          {/if}
          <button class="who" onclick={() => openPicker("profile", i)}>
            <strong>{s.name}{#if role(i) && !teamsChosen(mode)}<span class="role" style:--th={teamHue(i)}>{role(i)}</span>{/if}</strong>
            <small>{sub(s)}</small>
          </button>
          {#if s.me}
            <button class="deck" onclick={() => openPicker("deck", i)} aria-label={tp.chooseDeck}>
              {#if s.commanders[0]?.scryfall_id}<img src={cardImage(s.commanders[0].scryfall_id, "art_crop")} alt="" />{:else}{t.games.deck}{/if}
            </button>
          {:else}
            {#each s.commanders as c (c.oracle_id)}
              <button class="deck small" onclick={() => (seats[i].commanders = s.commanders.filter((x) => x.oracle_id !== c.oracle_id))} title={tp.removeName(cn(c.name, c.oracle_id))}>
                {#if c.scryfall_id}<img src={cardImage(c.scryfall_id, "art_crop")} alt={cn(c.name, c.oracle_id)} />{:else}{c.name.charAt(0)}{/if}
              </button>
            {/each}
            <button class="pill-btn" onclick={() => openPicker("profile", i)}><User size={14} /> {tp.profile}</button>
            {#if s.commanders.length < 2}<button class="pill-btn" onclick={() => openPicker("commander", i)}>+ {s.commanders.length ? tp.partner : tp.cmdr}</button>{/if}
          {/if}
          <span
            class="handle"
            role="button"
            tabindex="-1"
            aria-label={tp.drag}
            data-nodrag
            onpointerdown={(e) => dragStart(e, i)}
            onpointermove={dragMove}
            onpointerup={dragEnd}
            onpointercancel={dragEnd}><GripVertical size={18} /></span
          >
        </div>

        <!-- The picked opponent's usual commanders: one tap. -->
        {#if !s.me && s.profile && picker?.seat !== i}
          {@const known = people.find((p) => p.uid === s.profile)?.commanders ?? []}
          {#if known.length}
            <div class="usual">
              {#each known.slice(0, 6) as k (k.commanders.map((c) => c.oracle_id).join())}
                {@const on = k.commanders.length === s.commanders.length && k.commanders.every((c) => s.commanders.some((x) => x.oracle_id === c.oracle_id))}
                <button
                  class:on
                  onclick={() => (seats[i].commanders = k.commanders.map((c) => ({ oracle_id: c.oracle_id, name: c.name, scryfall_id: c.scryfall_id })))}
                  title={k.commanders.map((c) => cn(c.name, c.oracle_id)).join(" + ")}
                >
                  {#each k.commanders as c (c.oracle_id)}{#if c.scryfall_id}<img src={cardImage(c.scryfall_id, "art_crop")} alt="" />{/if}{/each}
                  {k.commanders.map((c) => cn(c.name, c.oracle_id).split(",")[0]).join(" + ")}
                </button>
              {/each}
            </div>
          {/if}
        {/if}

        {#if picker?.seat === i && picker.kind === "profile"}
          <div class="picker">
            {#each people.filter((p) => (s.me ? true : !p.is_me)) as p (p.id)}
              <button class:on={p.uid === s.profile} onclick={() => pickProfile(p)}>{p.name}</button>
            {/each}
            <button onclick={() => pickProfile(null)}>{tp.player(s.me ? 1 : i + 1)}</button>
            <form class="new" onsubmit={(e) => (e.preventDefault(), createProfile())}>
              <input bind:value={newName} placeholder={tp.newProfile} autocapitalize="words" />
              <button type="submit" disabled={!newName.trim()}>{tp.add}</button>
            </form>
          </div>
        {:else if picker?.seat === i && picker.kind === "commander"}
          <CommanderSearch onpick={pickCommander} />
        {:else if picker?.seat === i && picker.kind === "deck"}
          <div class="decks">
            {#each decks as d (d.id)}
              <button class:on={d.id === s.deckId} onclick={() => pickDeck(d)}>
                {#if d.commanders[0]}<img src={cardImage(d.commanders[0].scryfall_id, "art_crop")} alt="" loading="lazy" />{/if}
                <span>{d.name}</span>
              </button>
            {/each}
          </div>
        {/if}
      </li>
    {/each}
  </ul>
  {#if teamsChosen(mode)}
    <p class="about" class:error={!teamsOk}>{teamsOk ? tp.teamsHint : tp.teamsUneven(seats.length / 2)}</p>
  {/if}
  {#if myDeck}
    <button class="ready" onclick={() => (readyFor = myDeck.id)}>{tp.readyAsk(myDeck.name)}</button>
  {/if}

  <h3>{tp.atTable}</h3>
  <div class="table-row">
    <div class="preview">
      {#each [rows.top, rows.bottom] as row, r (r)}
        <div class="prow" class:top={r === 0}>
          {#each row as i (shown[i]?.key ?? i)}
            {@const s = shown[i]}
            {#if s}
              <button
                class="pseat"
                class:picked={swapFrom === i}
                class:first={starter === i}
                style:--h={SEAT_HUES[i]}
                onclick={() => tapPreview(i)}
              >
                <span class="pnum">{i + 1}</span>
                <span class="pname">{s.name}</span>
                {#if shownShape.team}<span class="pteam" style:--th={hueOfTeam(shownShape.team[i])}>{mode === "archenemy" ? (shownShape.team[i] === 0 ? tp.archenemy : "") : tp.team("AB"[shownShape.team[i]])}</span>{/if}
              </button>
            {/if}
          {/each}
        </div>
      {/each}
      <span class="hub"></span>
    </div>
    <p class="explain">
      {#if choosing}
        {tp.tapStarter}
      {:else if swapFrom !== null}
        {tp.tapSwap}
      {:else}
        {tp.tableHint}
      {/if}
    </p>
  </div>

  <h3>{tp.whoStarts}</h3>
  {#if mode === "archenemy"}
    <p class="about">{tp.archenemyStarts}</p>
  {:else}
  <div class="chips two">
    <button class:soft={starter === "random"} onclick={() => ((starter = "random"), (choosing = false))}><Dices size={18} /> {tp.random}</button>
    <button class:soft={typeof starter === "number" || choosing} onclick={() => ((choosing = true), (swapFrom = null))}>
      {typeof starter === "number" ? tp.starts(seats[starter]?.name ?? "", mode === "2hg") : tp.illChoose}
    </button>
  </div>
  {/if}

  {#if error}<p class="error">{error}</p>{/if}

  <footer>
    <button class="cancel" onclick={oncancel}>{t.common.cancel}</button>
    <button class="primary go" disabled={!seats.length || life < 1 || !teamsOk} onclick={start}>{tp.start}</button>
  </footer>
</div>

{#if readyFor !== null}
  <ReadyCheck deckId={readyFor} onclose={() => (readyFor = null)} />
{/if}

<style>
  .usual {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
    padding: 6px 0 2px 40px;
  }
  .usual button {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 10px 2px 2px;
    border-radius: var(--r-pill);
    font-size: 13px;
    white-space: nowrap;
    cursor: pointer;
  }
  .usual button.on {
    border-color: var(--a1);
    background: color-mix(in srgb, var(--a1) 20%, transparent);
  }
  .usual img {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    object-fit: cover;
  }
  .usual img + img {
    margin-left: -10px;
  }
  .ready {
    display: block;
    margin: 4px auto 12px;
    background: none;
    border: none;
    color: var(--a1);
    font-size: 14px;
    cursor: pointer;
  }
  .setup {
    max-width: 640px;
    margin: 0 auto;
    padding: calc(12px + env(safe-area-inset-top)) 16px calc(20px + env(safe-area-inset-bottom));
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  header h2 {
    margin: 0;
    font-size: 24px;
  }
  h3 {
    font-size: 12px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
    margin: 18px 2px 8px;
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-weight: 600;
  }
  h3 small {
    text-transform: none;
    letter-spacing: 0;
    font-weight: 400;
    text-align: right;
  }
  .chips {
    display: grid;
    gap: 8px;
  }
  .modes {
    grid-template-columns: repeat(3, 1fr);
  }
  .modes button {
    font-size: 14px;
    padding: 10px 4px;
  }
  .chips button:disabled {
    opacity: 0.35;
  }
  .about {
    margin: 8px 2px 0;
    font-size: 13.5px;
    line-height: 1.4;
    color: var(--muted);
  }
  .role {
    margin-left: 8px;
    padding: 1px 8px;
    border-radius: var(--r-pill);
    font-size: 11.5px;
    font-weight: 600;
    vertical-align: 2px;
    background: hsla(var(--th, 260), 60%, 50%, 0.25);
    border: 1px solid hsla(var(--th, 260), 60%, 60%, 0.6);
  }
  .pteam {
    font-size: 9.5px;
    font-weight: 700;
    color: hsl(var(--th, 260), 80%, 78%);
  }
  .five {
    grid-template-columns: repeat(5, 1fr);
  }
  .four {
    grid-template-columns: repeat(4, 1fr);
  }
  .two {
    grid-template-columns: 1fr 1fr;
  }
  .chips button,
  .chips input {
    padding: 11px 0;
    font-weight: 600;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    text-align: center;
    min-width: 0;
  }
  .seats {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 8px;
  }
  .seat {
    padding: 8px 6px 8px 10px;
    border-radius: calc(16px * var(--rp));
    touch-action: pan-y;
  }
  .seat.sliding {
    transition: transform 0.15s ease;
  }
  .teampick {
    width: 30px;
    height: 30px;
    flex: none;
    padding: 0;
    border-radius: 50%;
    font-weight: 800;
    font-size: 13px;
    color: hsl(var(--th), 80%, 82%);
    background: hsla(var(--th), 60%, 50%, 0.25);
    border: 1px solid hsla(var(--th), 60%, 60%, 0.7);
    cursor: pointer;
  }
  .seat.dragging {
    position: relative;
    z-index: 2;
    /* Solid while held, so its text never mixes with the row it passes over. */
    background: linear-gradient(var(--glass-strong), var(--glass-strong)), var(--bg2);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .num {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-weight: 700;
    color: #fff;
    flex: none;
  }
  .who {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: none;
    border: none;
    padding: 0;
    text-align: left;
  }
  .who small {
    color: var(--muted);
    font-size: 12px;
  }
  /* The commander's art, about as tall as the seat's name and subtitle (it looked lost in the row). */
  .deck {
    flex: none;
    width: 76px;
    height: 54px;
    padding: 0;
    overflow: hidden;
    border-radius: calc(10px * var(--rs));
    font-size: 12px;
  }
  .deck.small {
    width: 58px;
    height: 44px;
  }
  .deck img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .pill-btn {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 5px 9px;
    border-radius: var(--r-pill);
    font-size: 13px;
  }
  .handle {
    flex: none;
    padding: 6px 2px;
    color: var(--muted);
    touch-action: none;
    cursor: grab;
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
  .decks {
    display: grid;
    gap: 4px;
    margin-top: 8px;
    max-height: 240px;
    overflow-y: auto;
  }
  .decks button {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 10px 0 0;
    overflow: hidden;
    border-radius: calc(10px * var(--rs));
    text-align: left;
  }
  .decks button.on {
    border-color: var(--a1);
  }
  .decks img {
    width: 54px;
    height: 34px;
    object-fit: cover;
  }
  .table-row {
    display: flex;
    gap: 14px;
    align-items: flex-start;
  }
  .preview {
    position: relative;
    flex: none;
    width: 168px;
    height: 220px;
    border: 3px solid #3a3d4a;
    border-radius: calc(22px * var(--rp));
    background: #07080d;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .prow {
    flex: 1;
    display: flex;
    gap: 6px;
  }
  .pseat {
    flex: 1;
    min-width: 0;
    padding: 2px;
    border-radius: calc(10px * var(--rs));
    border: 1.5px solid hsl(var(--h), 60%, 55%);
    background: hsla(var(--h), 55%, 30%, 0.75);
    color: #fff;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
  }
  .top .pseat {
    transform: rotate(180deg);
  }
  .pseat.picked {
    border-style: dashed;
    border-color: #fff;
  }
  .pseat.first {
    box-shadow: 0 0 12px hsl(var(--h), 70%, 60%);
  }
  .pnum {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: hsl(var(--h), 55%, 50%);
    font-size: 11px;
    font-weight: 700;
    display: grid;
    place-items: center;
  }
  .pname {
    font-size: 11px;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hub {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 30px;
    height: 30px;
    transform: translate(-50%, -50%);
    border-radius: 50%;
    background: #07080d;
    border: 3px solid #3a3d4a;
  }
  .explain {
    margin: 0;
    font-size: 14px;
    color: var(--muted);
  }
  .error {
    color: var(--danger);
  }
  footer {
    display: grid;
    grid-template-columns: 1fr 1.7fr;
    gap: 10px;
    margin-top: 22px;
  }
  footer button {
    padding: 14px 0;
    border-radius: var(--r-pill);
    font-size: 16px;
    font-weight: 600;
  }
</style>
