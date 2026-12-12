// Play a game (rounds 34-36): the rules of the table, kept apart from the screen (PlayTable.svelte)
// so they can be tested (`npm test`). The whole state is plain JSON: it is saved in the database
// after every change (live_game) and restored when the app opens again.

export type SeatCommander = { oracle_id: string; name: string; scryfall_id: string | null };

/** Who sits where, decided at set-up. Seats are in turn order (clockwise). */
export type Seat = {
  /** Profile uid, or null for "Player N". */
  profile: string | null;
  name: string;
  /** Your own seat (the one whose deck is logged). */
  me: boolean;
  /** Your deck, for your seat. */
  deckId: number | null;
  /** One commander, two with partners, or none. */
  commanders: SeatCommander[];
};

export type Counters = { poison: number; energy: number; experience: number; rad: number; other: Record<string, number> };

export type Player = {
  life: number;
  /** Commander damage taken, by "<seat index>:<oracle id>" of the commander that dealt it. */
  damage: Record<string, number>;
  counters: Counters;
  /** Times each of this player's commanders was cast from the command zone (tax = 2 per cast). */
  casts: Record<string, number>;
};

export type Table = {
  version: 1;
  startedAt: number;
  startLife: number;
  seats: Seat[];
  players: Player[];
  /** Round number: goes up when the turn comes back to the player who started. */
  turn: number;
  /** Seat whose turn it is, and the seat who started. */
  active: number;
  first: number;
  monarch: number | null;
  initiative: number | null;
  day: "day" | "night" | null;
  /** Earlier states for Undo (latest last), each with what the change was. */
  undo: { label: string; state: string }[];
  lastRoll: string | null;
  /** Every change in order, to check the life totals afterwards (missing in games saved before it). */
  log?: LogEntry[];
};

/** One step of the game log. Taps in a row on the same counter (`key`, within a few seconds, same
 *  turn) are merged into one entry: `n` adds up and `life` keeps the first "from". */
export type LogEntry = {
  at: number;
  turn: number;
  text: string;
  /** Life totals that changed: before and after. */
  life?: { seat: number; from: number; to: number }[];
  key?: string;
  n?: number;
  /** For a merged entry's text: "<who>: <n> <unit>". */
  who?: string;
  unit?: string;
  undone?: boolean;
  /** A new turn (shown as a separator). */
  turnStart?: boolean;
};

const MERGE_MS = 6000;
let clock = () => Date.now();
/** Tests: a fake clock. */
export function setClock(f: () => number) {
  clock = f;
}

export const LETHAL_DAMAGE = 21;
export const LETHAL_POISON = 10;
const UNDO_DEPTH = 60;

export function newTable(seats: Seat[], startLife: number, first: number, now = Date.now()): Table {
  return {
    version: 1,
    startedAt: now,
    startLife,
    seats,
    players: seats.map(() => freshPlayer(startLife)),
    turn: 1,
    active: first,
    first,
    monarch: null,
    initiative: null,
    day: null,
    undo: [],
    lastRoll: null,
    log: [],
  };
}

function freshPlayer(life: number): Player {
  return { life, damage: {}, counters: { poison: 0, energy: 0, experience: 0, rad: 0, other: {} }, casts: {} };
}

/** The same players, everything back to the start. */
export function restart(t: Table, now = Date.now()): Table {
  return newTable(t.seats, t.startLife, t.first, now);
}

export const damageKey = (seat: number, oracle: string) => `${seat}:${oracle}`;

/** Why a player has lost, or null while they are in the game. */
export function lostBecause(t: Table, seat: number): string | null {
  const p = t.players[seat];
  if (p.life <= 0) return "0 life";
  for (const [key, n] of Object.entries(p.damage)) {
    if (n >= LETHAL_DAMAGE) {
      const [from, oracle] = splitKey(key);
      return `${LETHAL_DAMAGE} damage from ${commanderName(t, from, oracle)}`;
    }
  }
  if (p.counters.poison >= LETHAL_POISON) return `${LETHAL_POISON} poison counters`;
  return null;
}

function splitKey(key: string): [number, string] {
  const i = key.indexOf(":");
  return [Number(key.slice(0, i)), key.slice(i + 1)];
}

export const alive = (t: Table) => t.seats.map((_, i) => i).filter((i) => !lostBecause(t, i));

/** The most commander damage this player took from one commander, and from which. */
export function worstDamage(t: Table, seat: number): { n: number; from: string } | null {
  let best: { n: number; from: string } | null = null;
  for (const [key, n] of Object.entries(t.players[seat].damage)) {
    if (n > 0 && (!best || n > best.n)) {
      const [from, oracle] = splitKey(key);
      best = { n, from: commanderName(t, from, oracle) };
    }
  }
  return best;
}

/** Stands for a commander nobody named at set-up (a quick game), so its damage can still be counted. */
export const UNNAMED = "unnamed";

/** A seat's commanders, or one unnamed commander when none was set. */
export function commandersOf(t: Table, seat: number): SeatCommander[] {
  const s = t.seats[seat];
  return s.commanders.length ? s.commanders : [{ oracle_id: UNNAMED, name: `${s.name}'s commander`, scryfall_id: null }];
}

/** Every opposing commander that can hurt this player (partners separately). */
export function opposingCommanders(t: Table, seat: number): { seat: number; commander: SeatCommander }[] {
  return t.seats.flatMap((_, i) => (i === seat ? [] : commandersOf(t, i).map((c) => ({ seat: i, commander: c }))));
}

/** Commander damage this player took, one entry per commander that dealt some, most first. */
export function damageTaken(t: Table, seat: number): { seat: number; oracle: string; name: string; n: number }[] {
  return Object.entries(t.players[seat].damage)
    .filter(([, n]) => n > 0)
    .map(([key, n]) => {
      const [from, oracle] = splitKey(key);
      return { seat: from, oracle, name: commanderName(t, from, oracle), n };
    })
    .sort((a, b) => b.n - a.n || a.seat - b.seat);
}

function commanderName(t: Table, seat: number, oracle: string): string {
  return commandersOf(t, seat).find((c) => c.oracle_id === oracle)?.name ?? "one commander";
}

// ---------- Changes. Each returns a new table with the old state kept for Undo. ----------

// Undo states leave the log out (it would be copied into every one of them); Undo adds an
// "Undone" entry to the log instead, so the log stays the true order of events.
function snapshot(t: Table): string {
  const { undo: _undo, log: _log, ...rest } = t;
  return JSON.stringify(rest);
}

/** Life totals that differ between two states. */
function lifeChanges(a: Table, b: Table): LogEntry["life"] {
  const l = a.players.map((p, seat) => ({ seat, from: p.life, to: b.players[seat]?.life ?? p.life })).filter((x) => x.from !== x.to);
  return l.length ? l : undefined;
}

type Merge = { key: string; n: number; who: string; unit: string };
const mergedText = (m: { who?: string; n?: number; unit?: string }) => `${m.who}: ${sign(m.n ?? 0)} ${m.unit}`;

/** Adds a change to the log (merged into the last entry when it is the same counter, just now). */
function logChange(t: Table, next: Table, text: string, merge?: Merge, extra: Partial<LogEntry> = {}): LogEntry[] {
  const log = [...(t.log ?? [])];
  const at = clock();
  const life = lifeChanges(t, next);
  const last = log[log.length - 1];
  if (merge && last && !last.undone && last.key === merge.key && last.turn === next.turn && at - last.at < MERGE_MS) {
    const n = (last.n ?? 0) + merge.n;
    const merged: LogEntry = { ...last, at, n };
    merged.text = mergedText(merged);
    // The first "from" stays; the new "to".
    const lifeAll = new Map((last.life ?? []).map((x) => [x.seat, { ...x }]));
    for (const x of life ?? []) {
      const had = lifeAll.get(x.seat);
      lifeAll.set(x.seat, had ? { ...had, to: x.to } : x);
    }
    const kept = [...lifeAll.values()].filter((x) => x.from !== x.to);
    merged.life = kept.length ? kept : undefined;
    if (n === 0 && !merged.life) log.pop();
    else log[log.length - 1] = merged;
    return log;
  }
  log.push({ at, turn: next.turn, text: merge ? mergedText(merge) : text, life, ...(merge ?? {}), ...extra });
  return log;
}

function change(t: Table, label: string, edit: (n: Table) => void, merge?: Merge, extra?: Partial<LogEntry>): Table {
  const next: Table = JSON.parse(JSON.stringify(t));
  edit(next);
  next.undo = [...t.undo, { label, state: snapshot(t) }].slice(-UNDO_DEPTH);
  next.log = logChange(t, next, label, merge, extra);
  return next;
}

export function undo(t: Table): Table {
  const last = t.undo[t.undo.length - 1];
  if (!last) return t;
  const back: Table = { ...(JSON.parse(last.state) as Omit<Table, "undo" | "log">), undo: t.undo.slice(0, -1) };
  back.log = [...(t.log ?? []), { at: clock(), turn: back.turn, text: `Undone: ${last.label}`, life: lifeChanges(t, back), undone: true }];
  return back;
}

const sign = (n: number) => (n > 0 ? `+${n}` : `${n}`);

export function addLife(t: Table, seat: number, n: number): Table {
  return change(
    t,
    `${t.seats[seat].name}: ${sign(n)} life`,
    (x) => {
      x.players[seat].life += n;
    },
    { key: `life:${seat}`, n, who: t.seats[seat].name, unit: "life" },
  );
}

/** Commander damage: counted against that commander, and the life goes down by the same amount. */
export function addDamage(t: Table, seat: number, fromSeat: number, oracle: string, n: number): Table {
  const key = damageKey(fromSeat, oracle);
  const before = t.players[seat].damage[key] ?? 0;
  const real = Math.max(-before, n); // never below 0 taken
  if (real === 0) return t;
  const name = commanderName(t, fromSeat, oracle);
  return change(
    t,
    `${t.seats[seat].name}: ${sign(-real)} life (${name})`,
    (x) => {
      x.players[seat].damage[key] = before + real;
      x.players[seat].life -= real;
    },
    { key: `dmg:${seat}:${key}`, n: real, who: t.seats[seat].name, unit: `commander damage from ${name}` },
  );
}

export type CounterKind = "poison" | "energy" | "experience" | "rad";

export function addCounter(t: Table, seat: number, kind: CounterKind | string, n: number, other = false): Table {
  const c = t.players[seat].counters;
  const now = other ? (c.other[kind] ?? 0) : c[kind as CounterKind];
  const next = Math.max(0, now + n);
  if (next === now) return t;
  return change(
    t,
    `${t.seats[seat].name}: ${sign(next - now)} ${kind}`,
    (x) => {
      if (other) x.players[seat].counters.other[kind] = next;
      else x.players[seat].counters[kind as CounterKind] = next;
    },
    { key: `ctr:${seat}:${kind}`, n: next - now, who: t.seats[seat].name, unit: kind },
  );
}

export function addCast(t: Table, seat: number, oracle: string, n: number): Table {
  const now = t.players[seat].casts[oracle] ?? 0;
  const next = Math.max(0, now + n);
  if (next === now) return t;
  return change(t, `${t.seats[seat].name}: commander cast ${next} time${next === 1 ? "" : "s"}`, (x) => {
    x.players[seat].casts[oracle] = next;
  });
}

/** Commander tax: 2 more mana for each earlier cast from the command zone. */
export const tax = (p: Player) => Object.values(p.casts).reduce((s, n) => s + 2 * n, 0);

/** Monarch or the initiative to this seat (again: nobody). */
export function setHolder(t: Table, what: "monarch" | "initiative", seat: number): Table {
  const holder = t[what] === seat ? null : seat;
  return change(t, holder === null ? `Nobody is ${what === "monarch" ? "the monarch" : "holding the initiative"}` : `${t.seats[seat].name} ${what === "monarch" ? "is the monarch" : "takes the initiative"}`, (x) => {
    x[what] = holder;
  });
}

export function cycleDay(t: Table): Table {
  const next = t.day === null ? "day" : t.day === "day" ? "night" : null;
  return change(t, next ? `It is ${next}` : "Day and night off", (x) => {
    x.day = next;
  });
}

/** Hold the centre: the next player still in the game; a new round when it comes back to the first. */
export function nextTurn(t: Table): Table {
  const n = t.seats.length;
  let i = t.active;
  let wrapped = false;
  for (let k = 0; k < n; k++) {
    i = (i + 1) % n;
    if (i === t.first) wrapped = true;
    if (!lostBecause(t, i)) break;
  }
  return change(
    t,
    `${t.seats[i].name}'s turn`,
    (x) => {
      x.active = i;
      if (wrapped) x.turn += 1;
    },
    undefined,
    { turnStart: true },
  );
}

export function setTurn(t: Table, turn: number): Table {
  if (turn < 1 || turn === t.turn) return t;
  return change(t, `Turn ${turn}`, (x) => {
    x.turn = turn;
  });
}

export function setRoll(t: Table, text: string): Table {
  return { ...t, lastRoll: text };
}

/** For Log a game when the game ends: who is left, and how it went for you. */
export function outcome(t: Table): { result: "win" | "loss" | "draw" | null; winner: number | null } {
  const left = alive(t);
  const me = t.seats.findIndex((s) => s.me);
  if (left.length === 1) {
    const w = left[0];
    return { result: w === me ? "win" : "loss", winner: w === me ? null : w };
  }
  if (left.length === 0) return { result: "draw", winner: null };
  if (me >= 0 && !left.includes(me)) return { result: "loss", winner: null };
  return { result: null, winner: null };
}

/**
 * Where each seat sits on the phone lying flat ("2 facing 2"): the top row is turned to face the
 * other side. Turn order runs clockwise: seat 0 bottom-left, then up the left, along the top,
 * and back along the bottom from the right.
 */
export function facingRows(n: number): { top: number[]; bottom: number[] } {
  const t = Math.floor(n / 2);
  const top = Array.from({ length: t }, (_, i) => 1 + i);
  const bottom = [0, ...Array.from({ length: n - 1 - t }, (_, i) => n - 1 - i)];
  return { top, bottom };
}
