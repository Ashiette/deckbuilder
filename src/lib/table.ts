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

/**
 * How the game is played (Comprehensive Rules, section 8, with the usual Commander numbers):
 * - ffa: Free-for-all, every player for themselves (the default; games saved before modes are ffa).
 * - 2hg: Two-Headed Giant, two teams of two: each team shares one life total (60) and its poison
 *   (lose at 15); teammates take their turn together; 21 damage from one commander to either
 *   player makes the whole team lose.
 * - teams: two teams (2 vs 2, 3 vs 3) sitting in turns A B A B; each player has their own life and
 *   turn; a team wins when every opponent is out.
 * - emperor: two teams of three; the middle player of each team is its emperor; a team loses when
 *   its emperor does.
 * - star: five players, each against the two across the table (not their neighbours); you win when
 *   both your enemies are out.
 * - archenemy: one player (seat 1, who starts) against all the others as a team.
 */
export type Mode = "ffa" | "2hg" | "teams" | "emperor" | "star" | "archenemy";

/** Every text the rules write (mode names, roles, why a player lost, the game log), English by default
 *  for the tests; the app puts the chosen language's in at startup (`setTableText`, from i18n). */
export const TABLE_TEXT = {
  modes: {
    ffa: ["Free-for-all", "Every player for themselves; the last one standing wins."],
    "2hg": ["Two-Headed Giant", "Two teams of two. Each team shares its life (60) and poison (lose at 15) and takes its turns together. 21 damage from one commander to either player and the team loses."],
    teams: ["Teams", "Two teams of the same size, each player with their own life and turn. A team wins when all its opponents are out."],
    emperor: ["Emperor", "Two teams of three; the one in the middle of each team is its emperor. Take out the other emperor to win. Usually each player only reaches their neighbours (emperors two seats away)."],
    star: ["Star", "Five players, each against the two across the table; your neighbours are your allies. Win when both your enemies are out."],
    archenemy: ["Archenemy", "Seat 1 is the archenemy, against all the others as one team. The archenemy starts."],
  } as Record<Mode, [string, string]>,
  archenemy: "Archenemy",
  emperor: "Emperor",
  general: "General",
  team: (letter: string) => `Team ${letter}`,
  teamLoss: (why: string) => `team: ${why}`,
  emperorLost: "their emperor lost",
  zeroLife: "0 life",
  damageFrom: (n: number, name: string) => `${n} damage from ${name}`,
  poisonN: (n: number) => `${n} poison counters`,
  theirCommander: (name: string) => `${name}'s commander`,
  undone: (label: string) => `Undone: ${label}`,
  life: "life",
  lifeFrom: (name: string) => `life (${name})`,
  damageUnit: (name: string) => `commander damage from ${name}`,
  counters: { poison: "poison", energy: "energy", experience: "experience", rad: "rad" } as Record<string, string>,
  casts: (who: string, n: number) => `${who}: commander cast ${n} time${n === 1 ? "" : "s"}`,
  nobodyMonarch: "Nobody is the monarch",
  nobodyInitiative: "Nobody is holding the initiative",
  isMonarch: (who: string) => `${who} is the monarch`,
  takesInitiative: (who: string) => `${who} takes the initiative`,
  itIs: (when: "day" | "night") => `It is ${when}`,
  dayNightOff: "Day and night off",
  turnOf: (who: string) => `${who}'s turn`,
  planar: { planeswalk: "Planeswalk", chaos: "Chaos", blank: "blank" },
  planarDie: (face: string, cost: number) => `Planar die → ${face}${cost ? ` (cost ${cost})` : ""}`,
  turnN: (n: number) => `Turn ${n}`,
};
export type TableText = typeof TABLE_TEXT;
export const setTableText = (x: TableText) => {
  Object.assign(TABLE_TEXT, x);
  for (const m of MODES) [m.name, m.about] = TABLE_TEXT.modes[m.id];
};
const T = TABLE_TEXT;

export const MODES: { id: Mode; name: string; players: number[]; about: string }[] = [
  { id: "ffa", name: "Free-for-all", players: [2, 3, 4, 5, 6], about: "Every player for themselves; the last one standing wins." },
  { id: "2hg", name: "Two-Headed Giant", players: [4], about: "Two teams of two. Each team shares its life (60) and poison (lose at 15) and takes its turns together. 21 damage from one commander to either player and the team loses." },
  { id: "teams", name: "Teams", players: [4, 6], about: "Two teams of the same size, each player with their own life and turn. A team wins when all its opponents are out." },
  { id: "emperor", name: "Emperor", players: [6], about: "Two teams of three; the one in the middle of each team is its emperor. Take out the other emperor to win. Usually each player only reaches their neighbours (emperors two seats away)." },
  { id: "star", name: "Star", players: [5], about: "Five players, each against the two across the table; your neighbours are your allies. Win when both your enemies are out." },
  { id: "archenemy", name: "Archenemy", players: [3, 4, 5, 6], about: "Seat 1 is the archenemy, against all the others as one team. The archenemy starts." },
];
export const modeName = (m: Mode | undefined) => MODES.find((x) => x.id === (m ?? "ffa"))!.name;

/** Each seat's team in that mode (seats in turn order), or null when everyone plays alone. */
export function teamsFor(mode: Mode, players: number): number[] | null {
  switch (mode) {
    case "2hg":
    case "emperor":
      return Array.from({ length: players }, (_, i) => (i < players / 2 ? 0 : 1));
    case "teams":
      return Array.from({ length: players }, (_, i) => i % 2);
    case "archenemy":
      return Array.from({ length: players }, (_, i) => (i === 0 ? 0 : 1));
    default:
      return null;
  }
}

/** Modes whose teams are chosen at set-up (they start as `teamsFor` gives them); in the others the
 *  seats decide (Emperor: the middle of each side; Archenemy: seat 1). */
export const teamsChosen = (mode: Mode) => mode === "2hg" || mode === "teams";
/** Chosen teams must be two teams of the same size. */
export const teamsValid = (team: number[]) =>
  team.length > 0 && team.every((x) => x === 0 || x === 1) && team.filter((x) => x === 0).length * 2 === team.length;

export type Table = {
  version: 1;
  /** Missing in games saved before modes: Free-for-all. */
  mode?: Mode;
  /** Team of each seat (team modes only). */
  team?: number[];
  /** Planar die rolls this turn (Planechase: each roll after the first costs one more mana). */
  planarRolls?: number;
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
/** Two-Headed Giant: the team's shared poison. */
export const LETHAL_POISON_2HG = 15;
export const lethalPoison = (t: Table) => (t.mode === "2hg" ? LETHAL_POISON_2HG : LETHAL_POISON);

const modeOf = (t: Table): Mode => t.mode ?? "ffa";
/** Team modes: the seat's team; otherwise each seat is its own. */
export const teamOf = (t: Table, seat: number) => t.team?.[seat] ?? seat;
/** The seat and its teammates. */
export const teammates = (t: Table, seat: number) => t.seats.map((_, i) => i).filter((i) => teamOf(t, i) === teamOf(t, seat));
/** Two-Headed Giant: life and poison belong to the team. */
export const sharedLife = (t: Table) => t.mode === "2hg";
/** Emperor: the middle seat of a team of three. */
export function isEmperor(t: Table, seat: number): boolean {
  if (t.mode !== "emperor") return false;
  const mates = teammates(t, seat);
  return mates[Math.floor(mates.length / 2)] === seat;
}
/** Star: the two seats across the table (not the neighbours). */
export const enemies = (t: Table, seat: number) => {
  const n = t.seats.length;
  return [(seat + 2) % n, (seat + n - 2) % n];
};
/** A short label for a seat's place in the mode ("Team A", "Emperor", "Archenemy"), or null. */
export function roleOf(t: Table, seat: number): string | null {
  const m = modeOf(t);
  if (m === "archenemy") return teamOf(t, seat) === 0 ? T.archenemy : null;
  if (m === "emperor") return `${isEmperor(t, seat) ? T.emperor : T.general} · ${T.team("AB"[teamOf(t, seat)])}`;
  if (m === "2hg" || m === "teams") return T.team("AB"[teamOf(t, seat)]);
  return null;
}
/** The names of a team ("Léo & Camille"), for the log. */
const teamName = (t: Table, seat: number) =>
  teammates(t, seat)
    .map((i) => t.seats[i].name)
    .join(" & ");
const UNDO_DEPTH = 60;

export function newTable(seats: Seat[], startLife: number, first: number, now = Date.now(), mode: Mode = "ffa", chosen?: number[]): Table {
  const fits = teamsChosen(mode) && chosen?.length === seats.length && teamsValid(chosen);
  const team = (fits ? [...chosen!] : teamsFor(mode, seats.length)) ?? undefined;
  // Two-Headed Giant: the team's first seat starts (teammates share the turn). Archenemy: the archenemy.
  if (mode === "2hg" && team) first = team.indexOf(team[first]);
  if (mode === "archenemy") first = 0;
  return {
    version: 1,
    ...(mode !== "ffa" ? { mode } : {}),
    ...(team ? { team } : {}),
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
  return newTable(t.seats, t.startLife, t.first, now, modeOf(t), t.team);
}

export const damageKey = (seat: number, oracle: string) => `${seat}:${oracle}`;

/** Why a player has lost, or null while they are in the game. Team rules: in Two-Headed Giant a
 *  teammate's loss is the team's; in Emperor the team falls with its emperor. */
export function lostBecause(t: Table, seat: number): string | null {
  const own = ownLoss(t, seat);
  if (own) return own;
  if (t.mode === "2hg") {
    for (const m of teammates(t, seat)) {
      const why = m !== seat && ownLoss(t, m);
      if (why) return T.teamLoss(why);
    }
  }
  if (t.mode === "emperor" && !isEmperor(t, seat)) {
    const emperor = teammates(t, seat).find((m) => isEmperor(t, m));
    if (emperor !== undefined && ownLoss(t, emperor)) return T.emperorLost;
  }
  return null;
}

function ownLoss(t: Table, seat: number): string | null {
  const p = t.players[seat];
  if (p.life <= 0) return T.zeroLife;
  for (const [key, n] of Object.entries(p.damage)) {
    if (n >= LETHAL_DAMAGE) {
      const [from, oracle] = splitKey(key);
      return T.damageFrom(LETHAL_DAMAGE, commanderName(t, from, oracle));
    }
  }
  if (p.counters.poison >= lethalPoison(t)) return T.poisonN(lethalPoison(t));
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
  return s.commanders.length ? s.commanders : [{ oracle_id: UNNAMED, name: T.theirCommander(s.name), scryfall_id: null }];
}

/** Every opposing commander that can hurt this player (partners separately; not teammates'). */
export function opposingCommanders(t: Table, seat: number): { seat: number; commander: SeatCommander }[] {
  return t.seats.flatMap((_, i) => (teamOf(t, i) === teamOf(t, seat) ? [] : commandersOf(t, i).map((c) => ({ seat: i, commander: c }))));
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
  back.log = [...(t.log ?? []), { at: clock(), turn: back.turn, text: T.undone(last.label), life: lifeChanges(t, back), undone: true }];
  return back;
}

const sign = (n: number) => (n > 0 ? `+${n}` : `${n}`);

/** Seats whose life (and poison) a change to this seat touches: the whole team in Two-Headed Giant. */
const lifeSeats = (t: Table, seat: number) => (sharedLife(t) ? teammates(t, seat) : [seat]);
const lifeWho = (t: Table, seat: number) => (sharedLife(t) ? teamName(t, seat) : t.seats[seat].name);

export function addLife(t: Table, seat: number, n: number): Table {
  const who = lifeWho(t, seat);
  const key = lifeSeats(t, seat)[0];
  return change(
    t,
    `${who}: ${sign(n)} ${T.life}`,
    (x) => {
      for (const i of lifeSeats(t, seat)) x.players[i].life += n;
    },
    { key: `life:${key}`, n, who, unit: T.life },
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
    `${t.seats[seat].name}: ${sign(-real)} ${T.lifeFrom(name)}`,
    (x) => {
      x.players[seat].damage[key] = before + real;
      for (const i of lifeSeats(t, seat)) x.players[i].life -= real;
    },
    { key: `dmg:${seat}:${key}`, n: real, who: t.seats[seat].name, unit: T.damageUnit(name) },
  );
}

export type CounterKind = "poison" | "energy" | "experience" | "rad";

export function addCounter(t: Table, seat: number, kind: CounterKind | string, n: number, other = false): Table {
  const c = t.players[seat].counters;
  const now = other ? (c.other[kind] ?? 0) : c[kind as CounterKind];
  const next = Math.max(0, now + n);
  if (next === now) return t;
  // Two-Headed Giant: poison is the team's, like life.
  const shared = !other && kind === "poison" && sharedLife(t);
  const seats = shared ? lifeSeats(t, seat) : [seat];
  const who = shared ? lifeWho(t, seat) : t.seats[seat].name;
  return change(
    t,
    `${who}: ${sign(next - now)} ${T.counters[kind] ?? kind}`,
    (x) => {
      for (const i of seats) {
        if (other) x.players[i].counters.other[kind] = next;
        else x.players[i].counters[kind as CounterKind] = next;
      }
    },
    { key: `ctr:${seats[0]}:${kind}`, n: next - now, who, unit: T.counters[kind] ?? kind },
  );
}

export function addCast(t: Table, seat: number, oracle: string, n: number): Table {
  const now = t.players[seat].casts[oracle] ?? 0;
  const next = Math.max(0, now + n);
  if (next === now) return t;
  return change(t, T.casts(t.seats[seat].name, next), (x) => {
    x.players[seat].casts[oracle] = next;
  });
}

/** Commander tax: 2 more mana for each earlier cast from the command zone. */
export const tax = (p: Player) => Object.values(p.casts).reduce((s, n) => s + 2 * n, 0);

/** Monarch or the initiative to this seat (again: nobody). */
export function setHolder(t: Table, what: "monarch" | "initiative", seat: number): Table {
  const holder = t[what] === seat ? null : seat;
  return change(t, holder === null ? (what === "monarch" ? T.nobodyMonarch : T.nobodyInitiative) : (what === "monarch" ? T.isMonarch : T.takesInitiative)(t.seats[seat].name), (x) => {
    x[what] = holder;
  });
}

export function cycleDay(t: Table): Table {
  const next = t.day === null ? "day" : t.day === "day" ? "night" : null;
  return change(t, next ? T.itIs(next) : T.dayNightOff, (x) => {
    x.day = next;
  });
}

/** Hold the centre: the next player still in the game; a new round when it comes back to the first.
 *  Two-Headed Giant: the next team (its first seat stands for both). */
export function nextTurn(t: Table): Table {
  const n = t.seats.length;
  const together = sharedLife(t);
  let i = t.active;
  let wrapped = false;
  for (let k = 0; k < n; k++) {
    i = (i + 1) % n;
    if (i === t.first) wrapped = true;
    if (together && (teamOf(t, i) === teamOf(t, t.active) || teammates(t, i)[0] !== i)) continue;
    if (!lostBecause(t, i)) break;
  }
  return change(
    t,
    T.turnOf(together ? teamName(t, i) : t.seats[i].name),
    (x) => {
      x.active = i;
      x.planarRolls = 0;
      if (wrapped) x.turn += 1;
    },
    undefined,
    { turnStart: true },
  );
}

/** Whose turn it is, as shown: the active seat, and in Two-Headed Giant its teammate too. */
export const isActive = (t: Table, seat: number) => (sharedLife(t) ? teamOf(t, seat) === teamOf(t, t.active) : seat === t.active);

/** Planechase's planar die: Planeswalk on 1 side, Chaos on 1, blank on 4. Each roll after the first in
 *  a turn costs one more mana than the last. */
export function rollPlanar(t: Table, roll = Math.floor(Math.random() * 6)): Table {
  const face = roll === 0 ? T.planar.planeswalk : roll === 1 ? T.planar.chaos : T.planar.blank;
  const cost = t.planarRolls ?? 0;
  return { ...t, planarRolls: cost + 1, lastRoll: T.planarDie(face, cost) };
}

export function setTurn(t: Table, turn: number): Table {
  if (turn < 1 || turn === t.turn) return t;
  return change(t, T.turnN(turn), (x) => {
    x.turn = turn;
  });
}

export function setRoll(t: Table, text: string): Table {
  return { ...t, lastRoll: text };
}

/** For Log a game when the game ends: how it went for you, and who won (`winners`: every winning
 *  seat, teammates included; `winner`: the first of them who isn't you). */
export function outcome(t: Table): { result: "win" | "loss" | "draw" | null; winner: number | null; winners: number[] } {
  const left = alive(t);
  const me = t.seats.findIndex((s) => s.me);
  const done = (winners: number[]) => ({
    result: winners.length ? (winners.includes(me) ? ("win" as const) : ("loss" as const)) : ("draw" as const),
    winner: winners.find((w) => w !== me) ?? null,
    winners,
  });
  const open = { result: null, winner: null, winners: [] as number[] };
  if (left.length === 0) return done([]);
  const mode = modeOf(t);
  if (mode === "star") {
    // Anyone still in whose two enemies are both out has won.
    const won = left.filter((i) => enemies(t, i).every((e) => !left.includes(e)));
    if (won.length) return done(won);
    if (me >= 0 && !left.includes(me)) return { ...open, result: "loss" };
    return open;
  }
  if (t.team) {
    // One team still standing: it wins (a player out early still wins with their team).
    const teams = new Set(left.map((i) => teamOf(t, i)));
    if (teams.size === 1) return done(teammates(t, left[0]));
    return open;
  }
  if (left.length === 1) return done(left);
  if (me >= 0 && !left.includes(me)) return { ...open, result: "loss" };
  return open;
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
