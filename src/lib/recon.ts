// Recon, the instrument for building a deck: everything it calculates, without the screen (ReconView.svelte).
// The deck is a list of points, one per physical card. A lens gives each point a place on the radar (an
// angle and a distance from the centre), so that changing lens makes the same points fly to new places. A
// change being tried (cards out, cards in) gives a new list of points, and every figure is calculated again.
// Tested by `npm test` (recon.test.ts).
import type { Gives } from "./api.ts";
import { landCount } from "./lands.ts";
import { kind } from "./swaps.ts";

export type Status = "here" | "proxy" | "in_box" | "other_deck" | "missing";
export type Card = {
  oracle: string;
  name: string;
  /** The printing shown. */
  art: string;
  kind: string;
  commander: boolean;
  basic: boolean;
  cmc: number;
  cost: string | null;
  /** Coloured symbols: W, U, B, R, G. */
  pips: number[];
  /** Colours of the deck a land makes. */
  mana: string;
  /** The mana it gives besides being a land; null: none. */
  gives: Gives | null;
  roles: string[];
  gc: boolean;
  price: number | null;
  /** Share of EDHREC's decks that play it; null: not among its cards. */
  played: number | null;
  /** Copies in the list, and how many of them are here, as real cards or proxies. */
  qty: number;
  here: number;
  proxies: number;
  /** Where the copies that are not here are. */
  status: Status;
  /** The box or deck where it waits. */
  place: string | null;
};
export type Point = { id: string; card: Card; status: Status };
/** Copies taken out, and cards (with copies) put in. */
export type Trial = { out: Record<string, number>; in: { card: Card; qty: number }[] };
export const NO_TRIAL: Trial = { out: {}, in: [] };
export const isTrying = (t: Trial) => t.in.length > 0 || Object.keys(t.out).length > 0;

export const WUBRG = ["W", "U", "B", "R", "G"];
export type Role = "ramp" | "draw" | "removal" | "wipe" | "land";
/** The usual number of cards for each role; lands follow the curve instead. */
export const ROLES: [Role, number][] = [["ramp", 10], ["draw", 10], ["removal", 9], ["wipe", 2], ["land", 36]];

const TAU = 2 * Math.PI;
const clamp = (x: number, a: number, b: number) => Math.max(a, Math.min(b, x));
export const isLand = (c: Card) => c.kind === "Land";
export const cardKind = (typeLine: string) => kind(typeLine);
/** A card's roles, a board wipe not counted again as removal. */
export function rolesOf(c: Card): Role[] {
  if (isLand(c)) return ["land"];
  const wipe = c.roles.includes("board-wipe");
  const out: Role[] = [];
  if (c.roles.includes("ramp")) out.push("ramp");
  if (c.roles.includes("draw")) out.push("draw");
  if (c.roles.includes("removal") && !wipe) out.push("removal");
  if (wipe) out.push("wipe");
  return out;
}

/** One point per physical card, with the same id from one calculation to the next, so that it can travel. */
export function points(cards: Card[], trial: Trial = NO_TRIAL): Point[] {
  const list: Point[] = [];
  const add = (card: Card, n: number, from = 0) => {
    for (let i = from; i < from + n; i++) {
      const status: Status = i < card.here ? "here" : i < card.here + card.proxies ? "proxy" : card.status === "here" || card.status === "proxy" ? "missing" : card.status;
      list.push({ id: `${card.oracle}/${i}`, card, status });
    }
  };
  for (const c of cards) add(c, Math.max(0, c.qty - (trial.out[c.oracle] ?? 0)));
  for (const { card, qty } of trial.in) add(card, qty, cards.find((c) => c.oracle === card.oracle)?.qty ?? 0);
  return list;
}
export const away = (p: Point) => p.status !== "here" && p.status !== "proxy";

export type ColourUse = { colour: string; pips: number; pipShare: number; lands: number; landShare: number; basics: number; advised: number; basic: Card | null };
export type Figures = {
  points: Point[];
  lands: number;
  /** Average mana value of the spells. */
  avg: number;
  /** Lands this curve asks for. */
  want: number;
  role: Record<Role, Point[]>;
  colours: ColourUse[];
  gc: Point[];
  /** Points not in the deck, and what the missing ones cost. */
  away: Point[];
  here: number;
  toBuy: number;
  /** Cards EDHREC's players do not run; empty when EDHREC's list is not known. */
  rare: Point[];
};

/** Splits `total` by these shares into whole numbers that add up to it (largest remainders first). */
export function split(total: number, shares: number[]): number[] {
  const sum = shares.reduce((a, b) => a + b, 0);
  if (!sum) return shares.map(() => 0);
  const exact = shares.map((s) => (total * s) / sum), out = exact.map(Math.floor);
  const order = exact.map((x, i) => [x - Math.floor(x), i]).sort((a, b) => b[0] - a[0]);
  for (let k = 0, left = total - out.reduce((a, b) => a + b, 0); k < left; k++) out[order[k][1]]++;
  return out;
}

export function figures(points: Point[], identity: string, knowsPlayed = true): Figures {
  const spells = points.filter((p) => !isLand(p.card)), lands = points.filter((p) => isLand(p.card));
  const role = Object.fromEntries(ROLES.map(([k]) => [k, points.filter((p) => rolesOf(p.card).includes(k))])) as Record<Role, Point[]>;
  const advice = landCount(spells.map((p) => ({ cmc: p.card.cmc, ramp: p.card.roles.includes("ramp"), draw: p.card.roles.includes("draw") })));
  const cols = WUBRG.filter((c) => identity.includes(c));
  const pips = cols.map((c) => spells.reduce((n, p) => n + (p.card.pips[WUBRG.indexOf(c)] ?? 0), 0));
  const made = cols.map((c) => lands.filter((p) => p.card.mana.includes(c)).length);
  const basics = cols.map((c) => lands.filter((p) => p.card.basic && p.card.mana === c));
  const total = basics.reduce((n, b) => n + b.length, 0);
  // Only the kinds of basic land the deck already plays can be traded for one another.
  const advised = split(total, pips.map((n, i) => (basics[i].length ? n : 0)));
  const sum = (a: number[]) => a.reduce((x, y) => x + y, 0) || 1;
  const off = points.filter(away);
  return {
    points,
    lands: lands.length,
    avg: spells.length ? spells.reduce((n, p) => n + p.card.cmc, 0) / spells.length : 0,
    want: advice.lands,
    role,
    colours: cols.map((colour, i) => ({ colour, pips: pips[i], pipShare: pips[i] / sum(pips), lands: made[i], landShare: made[i] / sum(made), basics: basics[i].length, advised: advised[i], basic: basics[i][0]?.card ?? null })),
    gc: points.filter((p) => p.card.gc),
    away: off,
    here: points.length - off.length,
    toBuy: off.filter((p) => p.status === "missing").reduce((n, p) => n + (p.card.price ?? 0), 0),
    rare: knowsPlayed ? spells.filter((p) => !p.card.commander && p.card.played === null) : [],
  };
}

/** The cards that give mana besides the lands, and the lands worth more than one. */
export const givers = (points: Point[]) => points.filter((p) => p.card.gives && !p.card.commander);

/** How many Game Changers a bracket allows, and the lowest bracket for a number of them (stats.rs). */
export const gcAllowed = (bracket: number) => (bracket <= 2 ? 0 : bracket === 3 ? 3 : bracket === 4 ? 6 : Infinity);
export const gcBracket = (n: number) => (n > 6 ? 5 : n > 3 ? 4 : n ? 3 : 1);
/** The bracket shown: the one set by hand, else the lowest the cards fit. `floor`: what the deck's
 *  other cards ask for (combos, extra turns…), as the engine found it for the deck as it is. */
export const bracketOf = (gc: number, floor: number, target: number | null) => target ?? Math.max(1, floor, gcBracket(gc));

export type Odds = {
  /** % of opening hands with 0, 1, 2… 7 lands. */
  hand: number[];
  /** The turn the commander can first be cast, on average: with every mana of the deck, with its lands only.
   *  Null when it is too often later than the last turn. */
  turn: number | null;
  landsTurn: number | null;
  /** % by turn (index 1 to 10): the commander can be cast; a land for each turn; two lands at most. */
  cast: number[];
  drop: number[];
  stuck: number[];
};
export const TURNS = 10;
export const HANDS = 6000;
const dice = (s: number) => () => ((s = (s * 16807) % 2147483647) - 1) / 2147483646;

// Mana is counted by the colours one can choose from: a mask (W 1, U 2, B 4, R 8, G 16; 0: colourless) and how much of it.
const maskOf = (colours: string) => WUBRG.reduce((m, c, i) => (colours.includes(c) ? m | (1 << i) : m), 0);
const MASKS = Array.from({ length: 32 }, (_, m) => m);
const bits = MASKS.map((m) => WUBRG.filter((_, i) => m & (1 << i)).length);
/** Paid from first: what makes the fewest colours. */
const PLAIN = [...MASKS].sort((a, b) => bits[a] - bits[b]);
/** A cost: its mana, and for each group of its colours how much must come from them. */
type Cost = { n: number; pips: number[]; asks: [number, number][] };
function costOf(cmc: number, pips: number[], extra = 0): Cost {
  const used = maskOf(WUBRG.filter((_, i) => pips[i]).join(""));
  const asks = MASKS.filter((m) => m && (m & used) === m).map((m): [number, number] => [m, pips.reduce((n, p, i) => (m & (1 << i) ? n + p : n), 0)]);
  return { n: Math.max(cmc + extra, pips.reduce((a, b) => a + b, 0)), pips, asks };
}
const sumOf = (pool: number[]) => pool.reduce((a, b) => a + b, 0);
function affords(pool: number[], c: Cost): boolean {
  if (sumOf(pool) < c.n) return false;
  for (const [group, n] of c.asks) {
    let from = 0;
    for (let m = 1; m < 32; m++) if (m & group) from += pool[m];
    if (from < n) return false;
  }
  return true;
}
/** Takes a cost out of the pool; false (and the pool as it was) when it cannot be paid. */
function pay(pool: number[], c: Cost): boolean {
  if (!affords(pool, c)) return false;
  const was = [...pool];
  let rest = c.n;
  for (let i = 0; i < 5; i++)
    for (let k = 0; k < c.pips[i]; k++) {
      const m = PLAIN.find((m) => m & (1 << i) && pool[m]);
      if (m === undefined) {
        pool.splice(0, 32, ...was);
        return false;
      }
      pool[m]--;
      rest--;
    }
  for (const m of PLAIN) {
    const n = Math.min(rest, pool[m]);
    pool[m] -= n;
    rest -= n;
  }
  return true;
}

/** A card of the library as the odds see it: a land, a card that gives mana, or neither. */
type Drawn = { land: boolean; mask: number; more: number; moreMask: number; gives: Gives | null; cost: Cost };

/** The first turn the commander can be cast with these cards, drawn in this order (seven, then one a turn):
 *  a land a turn, then what gives mana, the cheapest first, as soon as it can be paid. */
function firstTurn(cards: Drawn[], boss: Cost, lands: boolean): number {
  const hand: Drawn[] = [], kept: number[] = Array(32).fill(0), once: number[] = Array(32).fill(0);
  for (let t = 1; t <= TURNS; t++) {
    for (let i = t === 1 ? 0 : 6 + t; i < Math.min(cards.length, 7 + t); i++) if (cards[i].land || (cards[i].gives && !lands)) hand.push(cards[i]);
    // The land that makes most of the commander's colours still missing.
    let best = -1, top = -1;
    hand.forEach((c, i) => {
      if (!c.land) return;
      let v = c.more * 2 + 0.1 * bits[c.mask];
      for (let k = 0; k < 5; k++) if (c.mask & (1 << k) && boss.pips[k]) v += kept.reduce((n, x, m) => (m & (1 << k) ? n + x : n), 0) < boss.pips[k] ? 3 : 0.2;
      if (v > top) (top = v), (best = i);
    });
    if (best >= 0) {
      const [c] = hand.splice(best, 1);
      kept[c.mask]++;
      kept[c.moreMask] += c.more;
    }
    const pool = [...kept];
    const ready = () => {
      const all = pool.map((n, m) => n + once[m]);
      if (affords(all, boss)) return true;
      for (const c of hand) if (c.gives?.kind === "ritual" && c.gives.n > c.cost.n && pay(all, c.cost)) all[maskOf(c.gives.mana)] += c.gives.n;
      return affords(all, boss);
    };
    if (ready()) return t;
    for (;;) {
      const i = hand.reduce((b, c, i) => (c.gives && !c.land && c.gives.kind !== "ritual" && (b < 0 || c.cost.n < hand[b].cost.n) && affords(pool, c.cost) ? i : b), -1);
      if (i < 0 || !pay(pool, hand[i].cost)) break;
      const g = hand.splice(i, 1)[0].gives!, m = maskOf(g.mana);
      if (g.kind === "once") once[m] += g.n;
      else {
        kept[m] += g.n;
        if (!g.wait) pool[m] += g.n;
      }
      for (let k = 0; k < g.hand; k++) hand.push({ land: true, mask: m, more: 0, moreMask: 0, gives: null, cost: costOf(0, [0, 0, 0, 0, 0]) });
      if ((g.kind === "once" || !g.wait) && ready()) return t;
    }
  }
  return TURNS + 1;
}

/** Deals the deck thousands of times: the lands seen by each turn, one card drawn a turn, and the first turn the
 *  commander (not in the library) can be cast, with every mana the deck gives (mana.rs) and with its lands only. */
export function deal(points: Point[], commander: Card | null, hands = HANDS): Odds {
  const boss = costOf(Math.ceil(commander?.cmc ?? 0), commander?.pips ?? [0, 0, 0, 0, 0]);
  const known = new Map<Card, Drawn>();
  const drawn = (c: Card): Drawn => ({ land: isLand(c), mask: maskOf(c.mana), more: isLand(c) && c.gives ? c.gives.n - 1 : 0, moreMask: maskOf(c.gives?.mana ?? ""), gives: c.gives, cost: costOf(c.cmc, c.pips, c.gives?.extra) });
  const lib = points.filter((p) => !p.card.commander).map((p) => known.get(p.card) ?? (known.set(p.card, drawn(p.card)), known.get(p.card)!));
  const other = lib.some((c) => c.gives && !c.land);
  const r = dice(4242), seen = Math.min(lib.length, 7 + TURNS);
  const hand = Array(8).fill(0), first = Array(TURNS + 2).fill(0), plain = Array(TURNS + 2).fill(0), drop = Array(TURNS + 1).fill(0), stuck = Array(TURNS + 1).fill(0);
  for (let k = 0; k < hands; k++) {
    let lands = 0;
    for (let i = 0; i < seen; i++) {
      const j = i + Math.floor(r() * (lib.length - i)), x = lib[j];
      lib[j] = lib[i];
      lib[i] = x;
      if (x.land) lands++;
      if (i === 6) hand[lands]++;
      const t = i - 6;
      if (t < 1) continue;
      if (lands >= t) drop[t]++;
      if (lands <= 2) stuck[t]++;
    }
    const cards = lib.slice(0, seen), with_ = firstTurn(cards, boss, false);
    first[with_]++;
    plain[other ? firstTurn(cards, boss, true) : with_]++;
  }
  const pct = (a: number[]) => a.map((n) => Math.round((100 * n) / hands));
  let sum = 0;
  const cast = first.slice(0, TURNS + 1).map((n) => (sum += n));
  // A few hands go beyond the last turn: counted as the next one.
  const mean = (a: number[]) => (commander && a[TURNS + 1] < hands * 0.1 ? a.reduce((n, x, t) => n + x * t, 0) / hands : null);
  return { hand: pct(hand), turn: mean(first), landsTurn: mean(plain), cast: pct(cast), drop: pct(drop), stuck: pct(stuck) };
}

// ---------- Lenses ----------

export type LensId = "cards" | "curve" | "roles" | "mana" | "swaps";
export const LENSES: LensId[] = ["cards", "curve", "roles", "mana", "swaps"];
/** How flat the radar lies in each lens (1: seen from straight above). */
export const TILT: Record<LensId, number> = { cards: 0.62, curve: 0.84, roles: 0.84, mana: 0.84, swaps: 0.7 };
/** A sector: its key (a kind, a mana value, a role, a colour) and the points it speaks of. */
export type Sector = { key: string; points: Point[] };
export type Place = { point: Point; a: number; r: number };
export type Chart = { sectors: Sector[]; places: Place[]; /** Places of cards still wanted, drawn empty. */ gaps: [number, number][] };

/** Rows of points filling a sector from the centre outwards: how many fit in each. */
const rowSize = (n: number, r0: number, step: number) => (row: number) => Math.max(1, Math.floor((TAU / n) * (r0 + row * step) * 7.2 - 0.3));
function pack(i: number, count: number, sector: number, n: number, r0: number, step: number): [number, number] {
  const size = rowSize(n, r0, step);
  let row = 0, k = i;
  while (k >= size(row)) k -= size(row++);
  const inRow = Math.min(size(row), count - (i - k)), r = r0 + row * step;
  return [((sector + 0.5) / n) * TAU + ((k - (inRow - 1) / 2) * 0.14) / r, r];
}
/** The widest rows with which the fullest sector still ends inside the rim. */
function snug(count: number, n: number, r0 = 0.2, rim = 0.93): number {
  let best = 0.02;
  for (let step = 0.02; step < 0.17; step += 0.002) {
    const size = rowSize(n, r0, step);
    let left = count, row = 0;
    while ((left -= size(row)) > 0) row++;
    if (r0 + row * step <= rim) best = step;
  }
  return best;
}
const rowsOf = (groups: Point[][], r0 = 0.2, rim = 0.93, room = 0): Place[] => {
  const step = snug(Math.max(1, room, ...groups.map((g) => g.length)), groups.length, r0, rim);
  return groups.flatMap((g, s) => g.map((point, i) => { const [a, r] = pack(i, g.length, s, groups.length, r0, step); return { point, a, r }; }));
};

const KIND_ORDER = ["Creature", "Instant", "Sorcery", "Artifact", "Enchantment", "Planeswalker", "Battle", "Other", "Land"];
/** By kind of card, each kind spread over its sector, at the distance `rad` gives. */
function byKind(f: Figures, rad: (c: Card, i: number, n: number) => number): Chart {
  const kinds = KIND_ORDER.filter((k) => f.points.some((p) => p.card.kind === k));
  const sectors = kinds.map((key) => ({ key, points: f.points.filter((p) => p.card.kind === key) }));
  const places = sectors.flatMap(({ points }, s) =>
    points.map((point, i) => {
      const n = points.length, spread = (((i * (n % 5 ? 5 : 7)) % n) + 0.5) / n;
      return { point, a: ((s + 0.08 + 0.84 * spread) / kinds.length) * TAU, r: point.card.commander ? 0 : rad(point.card, i + 1, n) };
    }),
  );
  return { sectors, places, gaps: [] };
}
export const wanted = (f: Figures, role: Role) => (role === "land" ? f.want : ROLES.find(([k]) => k === role)![1]);

export function chart(lens: LensId, f: Figures): Chart {
  if (lens === "cards") return byKind(f, (c, i, n) => (isLand(c) ? 0.2 + (0.76 * ((i * 7) % n)) / n : clamp(c.cmc, 0.6, 7) / 7.3 + (((i * 37) % 10) - 5) * 0.006));
  if (lens === "swaps") return byKind(f, (c, i) => (c.basic ? 0.12 + (0.26 * ((i * 7) % 25)) / 25 : c.played === null ? 0.9 + ((i * 7) % 5) * 0.022 : 0.86 - (0.7 * clamp(c.played, 0, 100)) / 100));
  if (lens === "curve") {
    const groups = [1, 2, 3, 4, 5, 6, 7].map((v) => f.points.filter((p) => !isLand(p.card) && clamp(Math.floor(p.card.cmc), 1, 7) === v));
    const lands = f.points.filter((p) => isLand(p.card));
    return { sectors: groups.map((points, i) => ({ key: String(i + 1), points })), places: [...rowsOf(groups, 0.2, 0.88), ...lands.map((point, i) => ({ point, a: (i / lands.length) * TAU, r: 1 }))], gaps: [] };
  }
  if (lens === "roles") {
    const keys = ROLES.map(([k]) => k), first = (p: Point) => rolesOf(p.card)[0];
    const groups = [...keys.map((k) => f.points.filter((p) => first(p) === k)), f.points.filter((p) => !first(p))];
    const short = keys.map((k) => Math.max(0, wanted(f, k) - f.role[k].length));
    const room = Math.max(...groups.map((g, i) => g.length + (short[i] ?? 0)));
    const step = snug(room, groups.length);
    return {
      // A card with two roles lies in one sector, and counts in both.
      sectors: [...keys.map((k) => ({ key: k as string, points: f.role[k] })), { key: "rest", points: groups[5] }],
      places: rowsOf(groups, 0.2, 0.93, room),
      gaps: keys.flatMap((_, s) => Array.from({ length: short[s] }, (_, i) => pack(groups[s].length + i, groups[s].length + short[s], s, groups.length, 0.2, step))),
    };
  }
  // Mana: one sector per colour of the deck, one for the cards of several, one for the colourless.
  const cols = f.colours.map((c) => c.colour), keys = [...cols, ...(cols.length > 1 ? ["M"] : []), "C"];
  const of = (p: Point) => {
    const has = isLand(p.card) ? cols.filter((c) => p.card.mana.includes(c)) : cols.filter((c) => p.card.pips[WUBRG.indexOf(c)]);
    return keys.indexOf(has.length > 1 ? "M" : (has[0] ?? "C"));
  };
  const inside = keys.map((_, s) => f.points.filter((p) => !isLand(p.card) && of(p) === s));
  const rim = keys.map((_, s) => f.points.filter((p) => isLand(p.card) && of(p) === s));
  return {
    sectors: keys.map((key, s) => ({ key, points: inside[s] })),
    places: [...rowsOf(inside, 0.18, 0.84), ...rim.flatMap((g, s) => g.map((point, i) => ({ point, a: ((s + ((i + 0.5) / g.length) * 0.86 + 0.07) / keys.length) * TAU, r: 0.97 })))],
    gaps: [],
  };
}

// ---------- Findings ----------

export type Finding =
  | { key: "gc"; n: number; allowed: number; bracket: number }
  | { key: "away"; n: number; missing: number; cost: number; box: number; other: number }
  | { key: "short"; role: Role; n: number; want: number }
  | { key: "lands"; n: number; want: number; far: boolean }
  | { key: "wipes"; n: number }
  | { key: "rare"; n: number }
  | { key: "size"; n: number };
/** What it lights on the radar. */
export const findingKey = (f: Finding) => "f-" + (f.key === "short" ? f.role : f.key === "lands" ? "land" : f.key === "wipes" ? "wipe" : f.key);
/** The two to say beside the deck's cards: real gaps only. What is not here is said there already. */
export const pressing = (all: Finding[], cards: number) => (cards < 60 ? [] : all.filter((f) => f.key !== "away" && f.key !== "rare" && f.key !== "wipes" && (f.key !== "lands" || f.far)).slice(0, 2));
/** What is worth a look, the most pressing first. */
export function findings(f: Figures, target: number | null, rolesKnown: boolean): Finding[] {
  const out: Finding[] = [];
  const allowed = target === null ? Infinity : gcAllowed(target);
  if (f.gc.length > allowed) out.push({ key: "gc", n: f.gc.length, allowed, bracket: target! });
  if (f.points.length !== 100) out.push({ key: "size", n: f.points.length });
  const n = (s: Status) => f.away.filter((p) => p.status === s).length;
  if (f.away.length) out.push({ key: "away", n: f.away.length, missing: n("missing"), cost: f.toBuy, box: n("in_box"), other: n("other_deck") });
  if (rolesKnown) for (const [role, want] of ROLES) if (role !== "land" && f.role[role].length < want) out.push({ key: "short", role, n: f.role[role].length, want });
  if (f.lands !== f.want) out.push({ key: "lands", n: f.lands, want: f.want, far: Math.abs(f.lands - f.want) > 2 });
  if (f.role.wipe.length > 3) out.push({ key: "wipes", n: f.role.wipe.length });
  if (f.rare.length) out.push({ key: "rare", n: f.rare.length });
  return out;
}

/** Seven cards of the library, lands first. `random`: 0 to 1. */
export function sevenOf(points: Point[], random = Math.random): Card[] {
  const lib = points.filter((p) => !p.card.commander).map((p) => p.card);
  for (let i = 0; i < Math.min(7, lib.length); i++) {
    const j = i + Math.floor(random() * (lib.length - i));
    [lib[i], lib[j]] = [lib[j], lib[i]];
  }
  return lib.slice(0, 7).sort((a, b) => Number(isLand(b)) - Number(isLand(a)) || a.cmc - b.cmc);
}

// ---------- Changes being tried ----------

/** One copy less: a card tried in goes back first, else a copy of the list goes out. */
export function takeOut(t: Trial, card: Card): Trial {
  const i = t.in.findIndex((x) => x.card.oracle === card.oracle);
  if (i >= 0) return { ...t, in: t.in.flatMap((x, k) => (k !== i ? [x] : x.qty > 1 ? [{ ...x, qty: x.qty - 1 }] : [])) };
  const n = t.out[card.oracle] ?? 0;
  return n >= card.qty ? t : { ...t, out: { ...t.out, [card.oracle]: n + 1 } };
}
/** One copy more: a copy taken out comes back first, else the card is tried in. */
export function putIn(t: Trial, card: Card): Trial {
  const n = t.out[card.oracle] ?? 0;
  if (n) {
    const { [card.oracle]: _, ...rest } = t.out;
    return { ...t, out: n > 1 ? { ...rest, [card.oracle]: n - 1 } : rest };
  }
  const i = t.in.findIndex((x) => x.card.oracle === card.oracle);
  return { ...t, in: i >= 0 ? t.in.map((x, k) => (k === i ? { ...x, qty: x.qty + 1 } : x)) : [...t.in, { card, qty: 1 }] };
}
/** The basic lands traded for one another, as the symbols ask. */
export function tradeBasics(t: Trial, f: Figures): Trial {
  for (const c of f.colours) if (c.basic) for (let i = c.basics; i > c.advised; i--) t = takeOut(t, c.basic);
  for (const c of f.colours) if (c.basic) for (let i = c.basics; i < c.advised; i++) t = putIn(t, c.basic);
  return t;
}
