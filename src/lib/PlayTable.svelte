<script lang="ts">
  import { cn } from "$lib/cardnames.svelte";
  import { keepScreenOn } from "$lib/wakelock";
  import { buzz } from "$lib/prefs.svelte";
  // Play a game, the table (rounds 34-35): always dark, the phone lying flat with the top row turned,
  // each panel tinted by its commander, − / + halves, chips, Damage and Counters buttons; the player
  // whose turn it is glows. Centre: tap = tools, hold = next turn. Saved after every change.
  import { onMount, untrack } from "svelte";
  import { fade } from "svelte/transition";
  import { backable } from "$lib/back";
  import Swords from "@lucide/svelte/icons/swords";
  import CirclePlus from "@lucide/svelte/icons/circle-plus";
  import Dices from "@lucide/svelte/icons/dices";
  import X from "@lucide/svelte/icons/x";
  import Minus from "@lucide/svelte/icons/minus";
  import Plus from "@lucide/svelte/icons/plus";
  import Crown from "@lucide/svelte/icons/crown";
  import Compass from "@lucide/svelte/icons/compass";
  import SunMoon from "@lucide/svelte/icons/sun-moon";
  import Biohazard from "@lucide/svelte/icons/biohazard";
  import Zap from "@lucide/svelte/icons/zap";
  import Star from "@lucide/svelte/icons/star";
  import Radiation from "@lucide/svelte/icons/radiation";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import ScrollText from "@lucide/svelte/icons/scroll-text";
  import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
  import Flag from "@lucide/svelte/icons/flag";
  import Shuffle from "@lucide/svelte/icons/shuffle";
  import CircleDollarSign from "@lucide/svelte/icons/circle-dollar-sign";
  import LogOut from "@lucide/svelte/icons/log-out";
  import AlertTriangle from "@lucide/svelte/icons/alert-triangle";
  import { artPalette, cardImage, saveLiveGame } from "$lib/api";
  import { designStyle } from "$lib/designs";
  import { moon } from "$lib/moon";
  import { DEFAULT_PALETTE, theme } from "$lib/theme.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import { portal } from "$lib/portal";
  import { SEAT_HUES } from "$lib/seats";
  import * as T from "$lib/table";
  import { locale, t as msg } from "$lib/i18n";
  const tp = msg.play;
  import type { Table, CounterKind } from "$lib/table";
  import { own, type LifeProps, type OwnSet } from "$lib/own/own.svelte";
  import type { Component } from "svelte";

  let { table, skin = null, onleave, onend }: { table: Table; /** Recon's look, for a game started from it. */ skin?: "recon" | null; onleave: (t: Table) => void; onend: (t: Table) => void } = $props();

  // svelte-ignore state_referenced_locally
  let t = $state<Table>(table);
  let sheet = $state<{ seat: number; focus: "damage" | "counters" } | null>(null);
  let tools = $state(false);
  // The game log (every change, to check the life totals): newest first.
  let showLog = $state(false);
  let restartAsk = $state(false);
  // Back gesture: closes an open sheet first, then leaves the table (the game is kept, as "Leave the table").
  onMount(() => backable(() => onleave(t)));
  $effect(() => (sheet ? backable(() => void (sheet = null)) : undefined));
  $effect(() => (tools ? backable(() => ((tools = false), void (restartAsk = false))) : undefined));
  $effect(() => (showLog ? backable(() => void (showLog = false)) : undefined));
  // A commander's card, over the table; sideways: that player's partner.
  let card = $state<{ seat: number; oracle: string } | null>(null);
  const cardSeat = $derived(card ? t.seats[card.seat].commanders : []);
  const printingOf = (o: string) => cardSeat.find((c) => c.oracle_id === o)?.scryfall_id ?? null;
  let coin = $state<string | null>(null);
  let picked = $state<number | null>(null);
  let otherName = $state("");
  let saveError = $state("");

  // The running change of each life total (like "−3" above it), gone 2 s after the last tap.
  // Any change counts (taps, commander damage, undo); a restart does not.
  let deltas = $state<Record<number, number>>({});
  const deltaTimers: Record<number, ReturnType<typeof setTimeout>> = {};
  let lastLives: number[] = [];
  let lastStart = 0;
  $effect(() => {
    const lives = t.players.map((p) => p.life);
    const start = t.startedAt;
    untrack(() => {
      if (start === lastStart && lives.length === lastLives.length)
        lives.forEach((l, i) => {
          const d = l - lastLives[i];
          if (!d) return;
          deltas[i] = (deltas[i] ?? 0) + d;
          clearTimeout(deltaTimers[i]);
          deltaTimers[i] = setTimeout(() => delete deltas[i], 2000);
        });
      else deltas = {};
      lastLives = lives;
      lastStart = start;
    });
  });

  /** Every change goes through here: shown at once, written to the database. */
  function apply(next: Table) {
    if (next === t) return;
    t = next;
    saveLiveGame(JSON.stringify(next)).then(
      () => (saveError = ""),
      (e) => (saveError = String(e)),
    );
  }

  // Panel colours from each player's first commander (the app's colour rule). Many arts give the
  // same purple, so a colour too close to an earlier seat's is swapped for a seat colour.
  let found = $state<(number | null)[]>([]);
  $effect(() => {
    const seats = t.seats;
    found = seats.map(() => null);
    seats.forEach((s, i) => {
      const id = s.commanders[0]?.scryfall_id;
      if (id)
        artPalette(id)
          .then((p) => (found[i] = p.accent))
          .catch(() => {});
    });
  });
  const hues = $derived.by(() => {
    const dist = (a: number, b: number) => Math.min(Math.abs(a - b), 360 - Math.abs(a - b));
    const used: number[] = [];
    return t.seats.map((_, i) => {
      let h = found[i] ?? null;
      if (h === null || used.some((u) => dist(u, h!) < 35)) h = SEAT_HUES.find((x) => !used.some((u) => dist(u, x) < 35)) ?? SEAT_HUES[i];
      used.push(h);
      return { tint: h, accent: h };
    });
  });

  // The screen stays on while the table is open (unless Settings says otherwise).
  onMount(keepScreenOn);

  // − / + halves: tap for 1; hold to keep counting (every 120 ms after 450 ms).
  let timer: ReturnType<typeof setTimeout> | null = null;
  function pressStart(seat: number, n: number) {
    if (mine?.turn) tapped = { seat, n };
    else apply(T.addLife(t, seat, n));
    timer = setTimeout(function again() {
      tapped = null;
      apply(T.addLife(t, seat, n));
      timer = setTimeout(again, 120);
    }, 450);
  }
  function pressEnd() {
    if (timer) clearTimeout(timer);
    timer = null;
  }

  // Centre: tap = tools, hold = next turn.
  let hold: ReturnType<typeof setTimeout> | null = null;
  let held = false;
  function centreDown() {
    held = false;
    hold = setTimeout(() => {
      held = true;
      apply(T.nextTurn(t));
      buzz(30);
    }, 500);
  }
  function centreUp() {
    if (hold) clearTimeout(hold);
    if (!held) tools = true;
  }

  const rows = $derived(T.facingRows(t.seats.length));
  // Two-Headed Giant: your team at the bottom, the other facing it.
  const teamRows = $derived.by(() => {
    if (!T.sharedLife(t)) return null;
    const mine = T.teammates(t, Math.max(0, t.seats.findIndex((s) => s.me)));
    return { top: t.seats.map((_, i) => i).filter((i) => !mine.includes(i)), bottom: mine };
  });
  /** The life left, as a share of the start. */
  const share = (life: number) => Math.max(0, Math.min(1, life / t.startLife));
  const vars = $derived(designStyle(theme.look, DEFAULT_PALETTE, true));
  // ---------- A design of its own draws the life totals (lib/own), and Recon its table ----------
  let reconLife = $state.raw<Component<LifeProps> | null>(null);
  $effect(() => {
    if (!skin) return;
    theme.skin = skin;
    import("$lib/own/recon/Life.svelte").then((m) => (reconLife = m.default));
    return () => (theme.skin = null);
  });
  const mine = $derived<Partial<OwnSet> | null>(skin ? (reconLife ? { Life: reconLife } : null) : own.set);
  const colourOf = (i: number) => `hsl(${hues[i]?.accent ?? SEAT_HUES[i]}, 75%, 60%)`;
  // With `turn`, a finger moved on a player's part changes the life; a tap on − / + still counts one.
  let drag: { seat: number; id: number; el: HTMLElement; up: boolean; last: { x: number; y: number }; from: { x: number; y: number }; sum: number; moved: boolean } | null = null;
  function dragStart(e: PointerEvent, seat: number, up: boolean) {
    if (!mine?.turn || drag || (e.target as Element).closest(".who, .chip, .chips, .actions, .members")) return;
    const p = { x: e.clientX, y: e.clientY };
    drag = { seat, id: e.pointerId, el: e.currentTarget as HTMLElement, up, last: p, from: p, sum: 0, moved: false };
  }
  function dragMove(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id || !mine?.turn) return;
    if (!drag.moved && Math.hypot(e.clientX - drag.from.x, e.clientY - drag.from.y) < 10) return;
    if (!drag.moved) ((drag.moved = true), (tapped = null), pressEnd());
    const b = drag.el.getBoundingClientRect(), k = drag.up ? -1 : 1;
    const of = (p: { x: number; y: number }) => ({ x: (p.x - b.left - b.width / 2) * k, y: (p.y - b.top - b.height / 2) * k });
    const p = { x: e.clientX, y: e.clientY };
    drag.sum += mine.turn(of(drag.last), of(p));
    drag.last = p;
    const n = Math.trunc(drag.sum);
    if (n) ((drag.sum -= n), buzz(4), apply(T.addLife(t, drag.seat, n)));
  }
  const dragEnd = (e: PointerEvent) => {
    if (drag?.id === e.pointerId) drag = null;
  };
  let tapped: { seat: number; n: number } | null = null;
  /** The finger lifts from − or + without having moved: one life. */
  function pressUp() {
    const x = tapped;
    tapped = null;
    pressEnd();
    if (x) apply(T.addLife(t, x.seat, x.n));
  }
  const DICE = [4, 6, 8, 10, 12, 20, 100];
  function roll(d: number) {
    apply(T.setRoll(t, `d${d} → ${1 + Math.floor(Math.random() * d)}`));
  }
  function flip() {
    coin = Math.random() < 0.5 ? tp.heads : tp.tails;
  }
  function randomPlayer() {
    const left = T.alive(t);
    picked = left[Math.floor(Math.random() * left.length)] ?? null;
  }
  const COUNTERS = $derived<{ kind: CounterKind; label: string; icon: typeof Zap; note?: string }[]>([
    { kind: "poison", label: tp.poison, icon: Biohazard, note: tp.loseAt(T.lethalPoison(t), T.sharedLife(t)) },
    { kind: "energy", label: tp.energy, icon: Zap },
    { kind: "experience", label: tp.experience, icon: Star },
    { kind: "rad", label: tp.rad, icon: Radiation },
  ]);
  const lastChange = $derived(t.undo[t.undo.length - 1]?.label ?? null);
  const logNewest = $derived([...(t.log ?? [])].reverse());
  const clockTime = (ms: number) => new Date(ms).toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit", second: "2-digit" });
  const startedAt = $derived(new Date(t.startedAt).toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" }));
</script>

{#snippet chipsOf(i: number, taken: ReturnType<typeof T.damageTaken>, p: T.Player, noPoison = false)}
    <div class="chips">
      {#each taken as d (d.seat + d.oracle)}
        <button
          class="chip from"
          class:danger={d.n >= 15}
          style:--from="hsl({hues[d.seat]?.accent ?? SEAT_HUES[d.seat]}, 70%, 58%)"
          title={tp.fromName(d.n, d.name)}
          onclick={() => (sheet = { seat: i, focus: "damage" })}><Swords size={13} /> {d.n}</button
        >
      {/each}
      {#if p.counters.poison && !noPoison}<button class="chip" class:danger={p.counters.poison >= T.lethalPoison(t) - 3} onclick={() => (sheet = { seat: i, focus: "counters" })}><Biohazard size={13} /> {p.counters.poison}</button>{/if}
      {#if p.counters.energy}<button class="chip" onclick={() => (sheet = { seat: i, focus: "counters" })}><Zap size={13} /> {p.counters.energy}</button>{/if}
      {#if p.counters.experience}<button class="chip" onclick={() => (sheet = { seat: i, focus: "counters" })}><Star size={13} /> {p.counters.experience}</button>{/if}
      {#if p.counters.rad}<button class="chip" onclick={() => (sheet = { seat: i, focus: "counters" })}><Radiation size={13} /> {p.counters.rad}</button>{/if}
      {#each Object.entries(p.counters.other).filter(([, n]) => n > 0) as [k, n] (k)}<button class="chip" onclick={() => (sheet = { seat: i, focus: "counters" })}>{k} {n}</button>{/each}
      {#if T.tax(p)}<button class="chip" onclick={() => (sheet = { seat: i, focus: "counters" })}>{tp.taxN(T.tax(p))}</button>{/if}
      {#if t.monarch === i}<span class="chip held" title={tp.monarch}><Crown size={13} /> <span>{tp.monarch}</span></span>{/if}
      {#if t.initiative === i}<span class="chip held" title={tp.initiative}><Compass size={13} /> <span>{tp.initiative}</span></span>{/if}
    </div>
{/snippet}

<!-- The player and their commander: a tap shows the card. -->
{#snippet who(i: number)}
  {@const s = t.seats[i]}
  <button class="who" onclick={() => (card = { seat: i, oracle: s.commanders[0].oracle_id })} aria-label={tp.seeCommander(s.name)}>
    <b>{s.name}</b>
    <small>{s.commanders.map((c) => cn(c.name, c.oracle_id).split(",")[0]).join(" + ")}</small>
  </button>
{/snippet}

{#snippet delta(seat: number)}
  {#if deltas[seat]}
    <span class="delta" class:neg={deltas[seat] < 0} out:fade={{ duration: 300 }} aria-live="polite">{deltas[seat] > 0 ? "+" : "−"}{Math.abs(deltas[seat])}</span>
  {/if}
{/snippet}

<!-- Two-Headed Giant: one panel per team, its shared life once, the two players and their commanders
     beneath (each with its own commander damage, counters and buttons). -->
{#snippet teamPanel(team: number[], top: boolean)}
  {@const lead = team[0]}
  {@const p = t.players[lead]}
  {@const out = T.lostBecause(t, lead)}
  {@const myTurn = T.isActive(t, lead) && !out}
  {@const h = hues[lead] ?? { tint: SEAT_HUES[lead], accent: SEAT_HUES[lead] }}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="panel team" class:top class:active={myTurn} class:out={!!out} style:--a="hsl({h.accent}, 75%, 60%)" style:--tint={h.tint} style:--life={share(p.life)} style:--moon={theme.look === "phases" ? moon(share(p.life)) : undefined} data-seat={lead} onpointerdown={(e) => dragStart(e, lead, top)}>
    {#if mine?.Life}<mine.Life life={p.life} start={t.startLife} art={t.seats[lead].commanders[0]?.scryfall_id ?? null} colour="hsl({h.accent}, 75%, 60%)" active={myTurn} out={!!out} seat={lead} />{/if}
    {#each team as m, k (m)}
      {#if t.seats[m].commanders[0]?.scryfall_id}<img class="art half{k}" src={cardImage(t.seats[m].commanders[0].scryfall_id, "art_crop")} alt="" />{/if}
    {/each}
    <div class="shade"></div>
    {#if myTurn}<span class="turn-pill">{tp.theirTurn}</span>{/if}
    <span class="pname">{T.roleOf(t, lead)} · {team.map((m) => t.seats[m].name).join(" & ")}</span>
    <div class="life-row">
      <button class="half minus" aria-label={tp.teamMinus} onpointerdown={() => pressStart(lead, -1)} onpointerup={pressUp} onpointerleave={pressEnd} onpointercancel={pressEnd}><Minus size={22} /></button>
      <span class="life">{#if mine?.Digits}<mine.Digits value={p.life} />{:else}{p.life}{/if}{@render delta(lead)}</span>
      <button class="half plus" aria-label={tp.teamPlus} onpointerdown={() => pressStart(lead, 1)} onpointerup={pressUp} onpointerleave={pressEnd} onpointercancel={pressEnd}><Plus size={22} /></button>
    </div>
    {#if out}<span class="lost">{tp.outWhy(out.replace(T.TABLE_TEXT.teamLoss(""), ""))}</span>{/if}
    {#if p.counters.poison}<button class="chip" class:danger={p.counters.poison >= T.lethalPoison(t) - 3} onclick={() => (sheet = { seat: lead, focus: "counters" })}><Biohazard size={13} /> {p.counters.poison} / {T.lethalPoison(t)}</button>{/if}
    <div class="members">
      {#each team as m (m)}
        {@const s = t.seats[m]}
        {@const mh = hues[m] ?? { tint: SEAT_HUES[m], accent: SEAT_HUES[m] }}
        <div class="member" style:--m="hsl({mh.accent}, 70%, 60%)">
          <button class="mhead" disabled={!s.commanders.length} onclick={() => (card = { seat: m, oracle: s.commanders[0].oracle_id })} aria-label={s.commanders.length ? tp.seeCommander(s.name) : s.name}>
            {#each s.commanders as c (c.oracle_id)}{#if c.scryfall_id}<img src={cardImage(c.scryfall_id, "art_crop")} alt="" />{/if}{/each}
            <span><b>{s.name}</b>{#if s.commanders.length}<small>{s.commanders.map((c) => cn(c.name, c.oracle_id).split(",")[0]).join(" + ")}</small>{/if}</span>
          </button>
          {@render chipsOf(m, T.damageTaken(t, m), t.players[m], true)}
          <div class="mact">
            <button onclick={() => (sheet = { seat: m, focus: "damage" })} aria-label={tp.damageOf(s.name)}><Swords size={15} /> <span>{tp.damage}</span></button>
            <button onclick={() => (sheet = { seat: m, focus: "counters" })} aria-label={tp.countersOf(s.name)}><CirclePlus size={15} /> <span>{tp.counters}</span></button>
          </div>
        </div>
      {/each}
    </div>
  </div>
{/snippet}

{#snippet panel(i: number, top: boolean)}
  {@const s = t.seats[i]}
  {@const p = t.players[i]}
  {@const out = T.lostBecause(t, i)}
  {@const taken = T.damageTaken(t, i)}
  {@const h = hues[i] ?? { tint: SEAT_HUES[i], accent: SEAT_HUES[i] }}
  {@const role = T.roleOf(t, i)}
  {@const myTurn = T.isActive(t, i) && !out}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="panel" class:top class:active={myTurn} class:out={!!out} style:--a="hsl({h.accent}, 75%, 60%)" style:--tint={h.tint} style:--life={share(p.life)} style:--moon={theme.look === "phases" ? moon(share(p.life)) : undefined} data-seat={i} onpointerdown={(e) => dragStart(e, i, top)}>
    {#if mine?.Life}<mine.Life life={p.life} start={t.startLife} art={s.commanders[0]?.scryfall_id ?? null} colour="hsl({h.accent}, 75%, 60%)" active={myTurn} out={!!out} seat={i} />{/if}
    {#if s.commanders[0]?.scryfall_id}<img class="art" src={cardImage(s.commanders[0].scryfall_id, "art_crop")} alt="" />{/if}
    {#if s.commanders[1]?.scryfall_id}<img class="art second" src={cardImage(s.commanders[1].scryfall_id, "art_crop")} alt="" />{/if}
    <div class="shade"></div>
    {#if myTurn}<span class="turn-pill">{T.sharedLife(t) ? tp.teamTurn : tp.theirTurn}</span>{/if}
    {#if s.commanders.length}{@render who(i)}{:else}<span class="pname">{s.name}</span>{/if}
    {#if role || T.sharedLife(t)}<span class="role">{role}{T.sharedLife(t) ? tp.sharedLife : ""}</span>{/if}
    <div class="life-row">
      <button class="half minus" aria-label={tp.minusLife(s.name)} onpointerdown={() => pressStart(i, -1)} onpointerup={pressUp} onpointerleave={pressEnd} onpointercancel={pressEnd}><Minus size={22} /></button>
      <span class="life">{#if mine?.Digits}<mine.Digits value={p.life} />{:else}{p.life}{/if}{@render delta(i)}</span>
      <button class="half plus" aria-label={tp.plusLife(s.name)} onpointerdown={() => pressStart(i, 1)} onpointerup={pressUp} onpointerleave={pressEnd} onpointercancel={pressEnd}><Plus size={22} /></button>
    </div>
    {#if out}
      <span class="lost">{tp.outWhy(out)}</span>
    {/if}
    {@render chipsOf(i, taken, p)}
    <div class="actions">
      <button onclick={() => (sheet = { seat: i, focus: "damage" })} aria-label={tp.damageOf(s.name)}><Swords size={15} /> <span>{tp.damage}</span></button>
      <button onclick={() => (sheet = { seat: i, focus: "counters" })} aria-label={tp.countersOf(s.name)}><CirclePlus size={15} /> <span>{tp.counters}</span></button>
    </div>
  </div>
{/snippet}

<svelte:window onpointermove={dragMove} onpointerup={dragEnd} onpointercancel={dragEnd} />

<div class="layer" use:portal style={vars} data-theme="dark" data-own={mine ? (skin ?? own.id) : undefined}>
  <div class="table">
    {#if mine?.Over}<mine.Over hit={(from, to, n) => apply(T.addLife(t, to, -n))} colour={colourOf} />{/if}
    {#if teamRows}
      <div class="trow top">{@render teamPanel(teamRows.top, true)}</div>
      <div class="trow">{@render teamPanel(teamRows.bottom, false)}</div>
    {:else}
      <div class="trow top">
        {#each rows.top as i (i)}{@render panel(i, true)}{/each}
      </div>
      <div class="trow">
        {#each rows.bottom as i (i)}{@render panel(i, false)}{/each}
      </div>
    {/if}
    <button
      class="centre"
      onkeydown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), (tools = true))}
      onpointerdown={centreDown} onpointerup={centreUp} onpointercancel={() => hold && clearTimeout(hold)} aria-label={tp.centre}>
      <Dices size={22} />
      <span>{tp.turn(t.turn)}</span>
    </button>
    {#if t.turn === 1 && t.active === t.first && t.undo.length < 3}<span class="centre-hint">{tp.centreHint}</span>{/if}
    {#if t.day}<span class="day">{t.day === "day" ? tp.day : tp.night}</span>{/if}
    {#if saveError}<p class="save-error">{tp.notSaved(saveError)}</p>{/if}
  </div>

  {#if sheet}
    {@const i = sheet.seat}
    {@const s = t.seats[i]}
    {@const p = t.players[i]}
    {@const worst = T.worstDamage(t, i)}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="scrim" onclick={() => (sheet = null)}></div>
    <div class="sheet" role="dialog" aria-label="{s.name}">
      <header>
        <span class="num" style:background="hsl({hues[i]?.accent ?? SEAT_HUES[i]}, 55%, 45%)">{i + 1}</span>
        <span class="title"><strong>{s.name} · {tp.lifeN(p.life)}</strong><small>{s.commanders.map((c) => cn(c.name, c.oracle_id)).join(" + ")}</small></span>
        <button class="round" onclick={() => (sheet = null)} aria-label={msg.common.close}><X size={20} /></button>
      </header>
      <div class="body">
        {#if worst && worst.n >= 15 && worst.n < T.LETHAL_DAMAGE}
          <p class="warn"><AlertTriangle size={16} /> {tp.nearly(worst.n, worst.from, T.LETHAL_DAMAGE - worst.n, s.name)}</p>
        {/if}
        {#if T.lostBecause(t, i)}<p class="warn"><AlertTriangle size={16} /> {tp.out(s.name, T.lostBecause(t, i) ?? "")}</p>{/if}

        <h3 id="damage">{tp.damageTaken} <small>{tp.damageHint}</small></h3>
        {#each T.opposingCommanders(t, i) as { seat: from, commander: c } (from + c.oracle_id)}
          {@const n = p.damage[T.damageKey(from, c.oracle_id)] ?? 0}
          <div class="line">
            {#if c.scryfall_id}<button class="see" onclick={() => (card = { seat: from, oracle: c.oracle_id })} aria-label={tp.seeCommander(t.seats[from].name)}><img decoding="async" src={cardImage(c.scryfall_id, "art_crop")} alt="" /></button>{:else}<span class="noart" style:background="hsl({hues[from]?.accent ?? SEAT_HUES[from]}, 45%, 30%)">{from + 1}</span>{/if}
            <span class="what">
              <span>{cn(c.name, c.oracle_id)}</span>
              <small>{t.seats[from].name}{t.seats[from].commanders.length > 1 ? " · partner" : ""}</small>
              <span class="meter"><span style:width="{Math.min(100, (100 * n) / T.LETHAL_DAMAGE)}%" style:background={n >= 15 ? undefined : `hsl(${hues[from]?.accent ?? SEAT_HUES[from]}, 70%, 58%)`} class:hot={n >= 15}></span></span>
            </span>
            <button class="round small" onclick={() => apply(T.addDamage(t, i, from, c.oracle_id, -1))} aria-label="−1"><Minus size={16} /></button>
            <b class:hot={n >= 15}>{n}</b>
            <button class="round small" onclick={() => apply(T.addDamage(t, i, from, c.oracle_id, 1))} aria-label="+1"><Plus size={16} /></button>
          </div>
        {/each}

        <h3 id="counters">{tp.counters}</h3>
        {#each COUNTERS as c (c.kind)}
          <div class="line">
            <span class="ic"><c.icon size={18} /></span>
            <span class="what"><span>{c.label}{#if c.note}<small> · {c.note}</small>{/if}</span></span>
            <button class="round small" onclick={() => apply(T.addCounter(t, i, c.kind, -1))} aria-label="−1"><Minus size={16} /></button>
            <b>{p.counters[c.kind]}</b>
            <button class="round small" onclick={() => apply(T.addCounter(t, i, c.kind, 1))} aria-label="+1"><Plus size={16} /></button>
          </div>
        {/each}
        {#each Object.keys(p.counters.other) as k (k)}
          <div class="line">
            <span class="ic"><CirclePlus size={18} /></span>
            <span class="what"><span>{k}</span></span>
            <button class="round small" onclick={() => apply(T.addCounter(t, i, k, -1, true))} aria-label="−1"><Minus size={16} /></button>
            <b>{p.counters.other[k]}</b>
            <button class="round small" onclick={() => apply(T.addCounter(t, i, k, 1, true))} aria-label="+1"><Plus size={16} /></button>
          </div>
        {/each}
        <form class="other" onsubmit={(e) => (e.preventDefault(), otherName.trim() && (apply(T.addCounter(t, i, otherName.trim(), 1, true)), (otherName = "")))}>
          <input bind:value={otherName} placeholder={tp.otherCounter} />
          <button type="submit" disabled={!otherName.trim()}>{tp.addCounter}</button>
        </form>

        <h3>{tp.status}</h3>
        <div class="status">
          <button class:on={t.monarch === i} onclick={() => apply(T.setHolder(t, "monarch", i))}><Crown size={16} /> {tp.monarch}</button>
          <button class:on={t.initiative === i} onclick={() => apply(T.setHolder(t, "initiative", i))}><Compass size={16} /> {tp.initiative}</button>
          <button class:on={!!t.day} onclick={() => apply(T.cycleDay(t))}><SunMoon size={16} /> {t.day === "night" ? tp.night : tp.day}</button>
        </div>

        {#if s.commanders.length}
          <h3>{tp.tax}</h3>
          {#each s.commanders as c (c.oracle_id)}
            {@const casts = p.casts[c.oracle_id] ?? 0}
            <div class="line">
              <span class="what"><span>{tp.casts(cn(c.name, c.oracle_id).split(",")[0], casts, 2 * casts)}</span></span>
              <button class="round small" onclick={() => apply(T.addCast(t, i, c.oracle_id, -1))} aria-label="−1"><Minus size={16} /></button>
              <b>{casts}</b>
              <button class="round small" onclick={() => apply(T.addCast(t, i, c.oracle_id, 1))} aria-label="+1"><Plus size={16} /></button>
            </div>
          {/each}
        {/if}
      </div>
    </div>
  {/if}

  {#if showLog}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="scrim" onclick={() => (showLog = false)}></div>
    <div class="sheet" role="dialog" aria-label={tp.gameLog}>
      <header>
        <span class="title"><strong>{tp.gameLog}</strong><small>{tp.newest(startedAt)}</small></span>
        <button class="round" onclick={() => (showLog = false)} aria-label={msg.common.close}><X size={20} /></button>
      </header>
      <div class="body">
        {#if !logNewest.length}
          <p class="muted">{tp.logEmpty}</p>
        {:else}
          <ol class="log">
            {#each logNewest as e, k (k)}
              <li class:undone={e.undone} class:turn={e.turnStart}>
                <small class="when">{clockTime(e.at)} · T{e.turn}</small>
                <span class="what">{e.text}</span>
                {#each e.life ?? [] as l (l.seat)}
                  {@const named = (e.life?.length ?? 0) > 1 || !e.text.startsWith(t.seats[l.seat]?.name ?? "\u0000")}
                  <span class="lchange" class:down={l.to < l.from} class:up={l.to > l.from}>{named ? `${t.seats[l.seat]?.name}: ` : ""}{l.from} → {l.to}</span>
                {/each}
              </li>
            {/each}
          </ol>
        {/if}
      </div>
    </div>
  {/if}

  {#if tools}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="scrim" onclick={() => ((tools = false), (restartAsk = false))}></div>
    <div class="sheet" role="dialog" aria-label={tp.tools}>
      <header>
        <span class="title"><strong>{tp.turn(t.turn)}</strong><small>{t.mode && t.mode !== "ffa" ? `${T.modeName(t.mode)} · ` : ""}{tp.turnOf(T.sharedLife(t) ? T.teammates(t, t.active).map((x) => t.seats[x].name).join(" & ") : t.seats[t.active].name, startedAt)}</small></span>
        <button class="round" onclick={() => apply(T.setTurn(t, t.turn - 1))} aria-label={tp.turnLess}><Minus size={18} /></button>
        <button class="round" onclick={() => apply(T.setTurn(t, t.turn + 1))} aria-label={tp.turnMore}><Plus size={18} /></button>
      </header>
      <div class="body">
        <h3>{tp.dice} {#if t.lastRoll}<small class="roll">{tp.last(t.lastRoll)}</small>{/if}</h3>
        <div class="dice">
          {#each DICE as d (d)}<button class:on={t.lastRoll?.startsWith(`d${d} `)} onclick={() => roll(d)}>d{d}</button>{/each}
          <!-- Planechase: blank ×4, Planeswalk, Chaos; each roll after the first in a turn costs one more. -->
          <button class="planar" class:on={t.lastRoll?.startsWith(T.TABLE_TEXT.planarDie("", 0).split(" →")[0])} onclick={() => apply(T.rollPlanar(t))} title={tp.planarTitle(t.planarRolls ?? 0)}>{tp.planar}</button>
        </div>
        <div class="two">
          <button onclick={flip}><CircleDollarSign size={18} /> {tp.flip}{#if coin} · <b>{coin}</b>{/if}</button>
          <button onclick={randomPlayer}><Shuffle size={18} /> {tp.randomPlayer}{#if picked !== null} · <b>{t.seats[picked].name}</b>{/if}</button>
        </div>

        <h3>{tp.game}</h3>
        <button class="item" onclick={() => ((showLog = true), (tools = false))}>
          <ScrollText size={20} /><span><strong>{tp.gameLog}</strong><small>{tp.logSteps(t.log?.length ?? 0)}</small></span>
        </button>
        <button class="item" disabled={!lastChange} onclick={() => apply(T.undo(t))}>
          <Undo2 size={20} /><span><strong>{tp.undoLast}</strong><small>{lastChange ?? tp.nothingUndo}</small></span>
        </button>
        {#if restartAsk}
          <div class="ask">
            <span>{tp.restartAsk}</span>
            <button class="danger" onclick={() => (apply(T.restart(t)), (restartAsk = false), (tools = false))}>{tp.restart}</button>
            <button onclick={() => (restartAsk = false)}>{tp.keepPlaying}</button>
          </div>
        {:else}
          <button class="item" onclick={() => (restartAsk = true)}><RotateCcw size={20} /><span><strong>{tp.restartSame}</strong></span></button>
        {/if}
        <button class="item" onclick={() => onend(t)}>
          <Flag size={20} /><span><strong>{tp.end}</strong><small>{tp.endSub}</small></span>
        </button>
        <button class="item" onclick={() => onleave(t)}>
          <LogOut size={20} /><span><strong>{tp.leave}</strong><small>{tp.leaveSub}</small></span>
        </button>
        <p class="muted note">{tp.screenOn}</p>
      </div>
    </div>
  {/if}
</div>

{#if card}
  <CardDetailView
    page="decks"
    oracleId={card.oracle}
    scryfallId={printingOf(card.oracle)}
    list={cardSeat.map((c) => c.oracle_id)}
    printingFor={printingOf}
    onclose={() => (card = null)}
  />
{/if}

<style>
  .layer {
    position: fixed;
    inset: 0;
    z-index: 50;
    background: #05060a;
    color: var(--text);
    font-family: var(--font);
    user-select: none;
    -webkit-user-select: none;
  }
  .table {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: calc(8px + env(safe-area-inset-top)) 8px calc(8px + env(safe-area-inset-bottom));
  }
  .trow {
    flex: 1;
    display: flex;
    gap: 8px;
    min-height: 0;
  }
  .panel {
    position: relative;
    flex: 1;
    min-width: 0;
    border-radius: calc(24px * var(--rp));
    overflow: hidden;
    border: 2px solid color-mix(in srgb, var(--a) 70%, transparent);
    background: hsl(var(--tint), 45%, 12%);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    /* Above: clear of the centre button; below: of Damage and Counters. */
    padding: 46px 8px 64px;
  }
  .panel.team {
    padding-bottom: 8px;
  }
  .team .pname {
    margin-top: auto;
  }
  .panel.top {
    transform: rotate(180deg);
  }
  /* A design of its own: the finger may move the life, so nothing else takes the movement. */
  .layer[data-own] .panel {
    touch-action: none;
  }
  .panel.active {
    box-shadow:
      0 0 0 2px var(--a),
      0 0 26px color-mix(in srgb, var(--a) 60%, transparent);
  }
  .panel.out {
    filter: grayscale(0.85) brightness(0.6);
  }
  .art {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .art.second,
  .art.half1 {
    left: 50%;
    width: 50%;
  }
  .art.half0 {
    width: 50%;
  }
  /* The centre button covers the middle of a full-width panel's edge: the pill goes to the corner. */
  .team .turn-pill {
    left: 16px;
  }
  .members {
    width: 100%;
    margin-top: auto;
    flex: 0 1 auto;
    min-height: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    grid-template-rows: minmax(0, 1fr);
    gap: 8px;
  }
  .member {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    border-radius: calc(16px * var(--rp));
    background: rgba(0, 0, 0, 0.42);
    border: 1px solid color-mix(in srgb, var(--m) 55%, transparent);
    min-width: 0;
    min-height: 0;
  }
  .mhead,
  .mact {
    flex: none;
  }
  .mhead {
    width: 100%;
    padding: 0;
    background: none;
    border: none;
    color: inherit;
    text-align: left;
    opacity: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .mhead img {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    object-fit: cover;
    flex: none;
    border: 1.5px solid var(--m);
  }
  .mhead img + img {
    margin-left: -14px;
  }
  .mhead span {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .mhead b,
  .mhead small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .mhead b {
    font-size: 14px;
  }
  .mhead small {
    font-size: 11.5px;
    opacity: 0.75;
  }
  .member .chips {
    justify-content: flex-start;
    max-height: 84px;
  }
  .mact {
    display: flex;
    gap: 6px;
  }
  .mact button {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    padding: 8px 2px;
    font-size: 12px;
    border-radius: calc(12px * var(--rs));
    background: rgba(0, 0, 0, 0.45);
    border: 1px solid rgba(255, 255, 255, 0.16);
    color: #fff;
  }
  .shade {
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, hsla(var(--tint), 50%, 8%, 0.55), hsla(var(--tint), 50%, 6%, 0.78));
  }
  .panel > :not(.art, .shade) {
    position: relative;
  }
  .turn-pill {
    position: absolute !important;
    top: 10px;
    padding: 3px 12px;
    border-radius: var(--r-pill);
    background: var(--a);
    color: #0b0b12;
    font-size: 12px;
    font-weight: 700;
  }
  .role {
    font-size: 11.5px;
    font-weight: 600;
    opacity: 0.8;
    margin-top: -4px;
  }
  .who {
    max-width: 100%;
    padding: 4px 9px;
    border-radius: calc(14px * var(--rp));
    background: rgba(0, 0, 0, 0.35);
    border: 1px solid rgba(255, 255, 255, 0.14);
    color: #fff;
    text-align: center;
  }
  .who b,
  .who small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .who b {
    font-size: 15px;
  }
  .who small {
    font-size: 12px;
    opacity: 0.8;
  }
  .see {
    padding: 0;
    background: none;
    border: none;
    flex: none;
    display: block;
  }
  .see img {
    display: block;
  }
  .pname {
    font-size: 16px;
    opacity: 0.9;
    max-width: 90%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .life-row {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .life {
    position: relative;
    font-size: clamp(48px, 15vw, 96px);
    font-weight: 700;
    line-height: 1;
    min-width: 2ch;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  /* At the top right of the life total, like an exponent: small, green or red. */
  .delta {
    position: absolute;
    left: 100%;
    top: 0.05em;
    margin-left: 2px;
    font-size: 0.32em;
    font-weight: 700;
    color: #3ddc97;
    text-shadow: 0 1px 6px rgba(0, 0, 0, 0.6);
    pointer-events: none;
    white-space: nowrap;
  }
  .delta.neg {
    color: #ff6b6b;
  }
  .half {
    flex: 1;
    align-self: stretch;
    min-height: 90px;
    background: none;
    border: none;
    border-radius: calc(16px * var(--rp));
    color: rgba(255, 255, 255, 0.55);
    display: flex;
    align-items: center;
    padding: 0 6px;
    touch-action: manipulation;
  }
  .half.minus {
    justify-content: flex-start;
  }
  .half.plus {
    justify-content: flex-end;
  }
  .half:active {
    background: rgba(255, 255, 255, 0.08);
  }
  .lost {
    font-size: 13px;
    color: #ff9aa0;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    align-content: flex-start;
    gap: 5px 4px;
    min-height: 26px;
    /* Many badges: they take what the name and the life total leave, then scroll. */
    width: 100%;
    flex: 0 1 auto;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: none;
    container-type: inline-size;
  }
  .who,
  .pname,
  .role,
  .life-row,
  .lost {
    flex: none;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 9px;
    border-radius: var(--r-pill);
    background: rgba(0, 0, 0, 0.45);
    border: 1px solid rgba(255, 255, 255, 0.18);
    color: #fff;
    font-size: 13px;
  }
  /* Commander damage: the colour of the player whose commander dealt it. */
  .chip.from {
    border-color: var(--from);
    background: color-mix(in srgb, var(--from) 30%, rgba(0, 0, 0, 0.55));
  }
  .chip.danger {
    border-color: #ff6b74;
    color: #ff8a90;
  }
  .actions {
    position: absolute !important;
    left: 8px;
    right: 8px;
    bottom: 8px;
    display: flex;
    gap: 6px;
  }
  .actions button {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    padding: 8px 2px;
    font-size: 12px;
    border-radius: calc(14px * var(--rp));
    background: rgba(0, 0, 0, 0.5);
    border: 1px solid rgba(255, 255, 255, 0.16);
    color: #fff;
    white-space: nowrap;
  }
  /* Narrow panels: smaller labels, then (5 or 6 players on a phone) only the icons, larger. */
  .actions,
  .mact {
    container-type: inline-size;
  }
  @container (max-width: 172px) {
    .actions button,
    .mact button {
      font-size: 11px;
      gap: 3px;
      padding-inline: 0;
    }
  }
  @container (max-width: 144px) {
    .chip {
      gap: 2px;
      padding: 2px 5px;
      font-size: 12px;
    }
    .chip.held span {
      display: none;
    }
  }
  /* Three of a row on a phone: three badges side by side. */
  @container (max-width: 112px) {
    .chip {
      padding: 2px 3px;
      font-size: 11.5px;
    }
    .chip :global(svg) {
      width: 11px;
      height: 11px;
    }
  }
  @container (max-width: 144px) {
    .actions button span,
    .mact button span {
      display: none;
    }
    .actions button :global(svg),
    .mact button :global(svg) {
      width: 19px;
      height: 19px;
    }
  }
  .centre {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    width: 92px;
    height: 92px;
    border-radius: 50%;
    border: 6px solid #05060a;
    background: radial-gradient(circle at 50% 35%, #2a2d3a, #14161f);
    color: #fff;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    font-size: 13px;
    font-weight: 600;
    padding: 0;
    z-index: 3;
    touch-action: none;
  }
  .centre-hint {
    position: absolute;
    left: 50%;
    top: calc(50% + 54px);
    transform: translateX(-50%);
    padding: 3px 10px;
    border-radius: var(--r-pill);
    background: rgba(0, 0, 0, 0.75);
    font-size: 12px;
    color: #ccc;
    z-index: 3;
    white-space: nowrap;
  }
  .day {
    position: absolute;
    left: 50%;
    top: calc(50% - 72px);
    transform: translateX(-50%);
    font-size: 12px;
    padding: 2px 10px;
    border-radius: var(--r-pill);
    background: rgba(0, 0, 0, 0.7);
    z-index: 3;
  }
  .save-error {
    position: absolute;
    left: 8px;
    right: 8px;
    bottom: 4px;
    margin: 0;
    font-size: 12px;
    color: #ff8a90;
    text-align: center;
    z-index: 3;
  }
  .scrim {
    position: absolute;
    inset: 0;
    z-index: 10;
    background: rgba(0, 0, 0, 0.55);
  }
  .sheet {
    position: absolute;
    z-index: 11;
    left: 0;
    right: 0;
    bottom: 0;
    max-height: 88vh;
    display: flex;
    flex-direction: column;
    border-radius: calc(26px * var(--rp)) calc(26px * var(--rp)) 0 0;
    background: #0d0f18;
    /* Its own, separately drawn layer: on a tablet the rows of the sheet showed stripes of the table
       underneath (a graphics glitch). */
    isolation: isolate;
    contain: paint;
    will-change: transform;
    border-top: 1px solid rgba(255, 255, 255, 0.1);
    padding-bottom: env(safe-area-inset-bottom);
  }
  @media (min-width: 900px) {
    /* Centred with margins, not translateX(-50%), which can land between pixels. */
    .sheet {
      right: 0;
      width: 520px;
      margin: 0 auto;
    }
  }
  .sheet header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 16px 18px 8px;
  }
  .num {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-weight: 700;
    color: #fff;
    flex: none;
  }
  .title {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .title strong {
    font-size: 20px;
  }
  .title small {
    color: var(--muted);
  }
  .body {
    overflow-y: auto;
    padding: 0 18px 18px;
  }
  h3 {
    font-size: 12px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
    margin: 16px 0 6px;
    font-weight: 600;
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }
  h3 small {
    text-transform: none;
    letter-spacing: 0;
    font-weight: 400;
  }
  .roll {
    color: var(--a1);
    font-weight: 600 !important;
  }
  .warn {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    border: 1px solid #ff6b74;
    border-radius: calc(12px * var(--rs));
    color: #ff8a90;
    font-size: 14px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.07);
  }
  .noart {
    display: grid;
    place-items: center;
    font-weight: 700;
    color: #fff;
  }
  .line img,
  .noart {
    width: 52px;
    height: 36px;
    border-radius: calc(6px * var(--rs));
    object-fit: cover;
    flex: none;
    background: #222;
  }
  .ic {
    color: var(--a1);
    width: 24px;
    display: grid;
    place-items: center;
  }
  .what {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .what small {
    color: var(--muted);
    font-size: 12px;
  }
  .meter {
    height: 5px;
    border-radius: 3px;
    background: rgba(255, 255, 255, 0.1);
    overflow: hidden;
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--a1);
  }
  .meter span.hot {
    background: #ff6b74;
  }
  .line b {
    min-width: 2ch;
    text-align: center;
    font-size: 18px;
  }
  .line b.hot {
    color: #ff6b74;
  }
  .round.small {
    width: 36px;
    height: 36px;
  }
  .other {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
  .other input {
    flex: 1;
    min-width: 0;
  }
  .status {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .status button,
  .two button {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 11px 4px;
    font-size: 14px;
  }
  .status button.on,
  .dice button.on {
    border-color: var(--a1);
    color: var(--soft-text);
    background: color-mix(in srgb, var(--a1) 18%, transparent);
  }
  .dice {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 6px;
  }
  .dice .planar {
    grid-column: 1 / -1;
  }
  .dice button {
    padding: 12px 0;
    font-weight: 700;
    font-size: 14px;
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 8px;
  }
  .item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 4px;
    background: none;
    border: none;
    border-bottom: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 0;
    text-align: left;
  }
  .item > :global(svg) {
    color: var(--a1);
    flex: none;
  }
  .item span {
    display: flex;
    flex-direction: column;
  }
  .item small {
    color: var(--muted);
    font-size: 13px;
  }
  .ask {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 10px 0;
  }
  .danger {
    color: #ff8a90;
    border-color: #ff6b74;
  }
  .note {
    font-size: 13px;
    margin-top: 14px;
  }
  /* The game log: one line per step (time · turn, what happened, life before → after). */
  .log {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .log li {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 10px;
    padding: 8px 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.07);
  }
  .log li.turn {
    border-top: 1px solid rgba(255, 255, 255, 0.25);
    font-weight: 700;
  }
  .log li.undone .what {
    color: var(--muted);
    font-style: italic;
  }
  .log .when {
    flex: none;
    width: 100%;
    color: var(--muted);
    font-size: 12px;
  }
  .log .what {
    flex: 1;
    min-width: 0;
  }
  .log .lchange {
    flex: none;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .log .lchange.down {
    color: #ff8a8a;
  }
  .log .lchange.up {
    color: #5fe0a8;
  }
  /* Tablet and PC: the active player stands out more (on a big screen the phone's ring and glow
     get lost): a thicker ring with a wider glow that breathes, a bigger "Their turn", and the other
     panels a little dimmer. Taps work the same. */
  @media (min-width: 600px) {
    .panel.active {
      box-shadow:
        0 0 0 4px var(--a),
        0 0 46px 8px color-mix(in srgb, var(--a) 65%, transparent);
      animation: breathe 2.4s ease-in-out infinite;
    }
    .panel:not(.active):not(.out)::after {
      content: "";
      position: absolute;
      inset: 0;
      background: rgba(0, 0, 0, 0.3);
      pointer-events: none;
    }
    .turn-pill {
      top: 14px;
      padding: 5px 18px;
      font-size: 15px;
      box-shadow: 0 0 18px color-mix(in srgb, var(--a) 70%, transparent);
    }
  }
  @keyframes breathe {
    50% {
      box-shadow:
        0 0 0 4px var(--a),
        0 0 70px 14px color-mix(in srgb, var(--a) 75%, transparent);
    }
  }
  /* Phone held sideways: panels half as high. The name on one line, a smaller life total and centre. */
  @media (max-height: 500px) {
    .panel {
      padding: 6px 8px 46px;
      gap: 3px;
    }
    .centre {
      width: 64px;
      height: 64px;
      font-size: 11px;
    }
    .life {
      font-size: 42px;
    }
    .half {
      min-height: 44px;
    }
    .who {
      padding: 1px 9px;
    }
    .who b,
    .who small {
      display: inline;
      font-size: 13px;
    }
    .who,
    .pname {
      align-self: flex-start;
      max-width: calc(50% - 34px);
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .turn-pill,
    .team .turn-pill {
      top: 6px;
      left: auto;
      right: 8px;
    }
    /* The name on the outer side, away from the centre button (the top row is turned around). */
    .trow:not(.top) > .panel:last-child:not(:first-child) .who,
    .trow:not(.top) > .panel:last-child:not(:first-child) .pname,
    .trow.top > .panel:first-child:not(:last-child) .who,
    .trow.top > .panel:first-child:not(:last-child) .pname {
      align-self: flex-end;
    }
    .trow:not(.top) > .panel:last-child:not(:first-child) .turn-pill,
    .trow.top > .panel:first-child:not(:last-child) .turn-pill {
      right: auto;
      left: 8px;
    }
    /* Two-Headed Giant: each player on one row. */
    .panel.team {
      padding-bottom: 6px;
    }
    .member {
      flex-direction: row;
      align-items: center;
      padding: 4px 8px;
    }
    .mhead {
      width: auto;
      max-width: 40%;
    }
    .member .chips {
      flex: 1;
      width: 0;
      max-height: 28px;
    }
    .mact {
      width: 84px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .panel.active {
      animation: none;
    }
  }
</style>
