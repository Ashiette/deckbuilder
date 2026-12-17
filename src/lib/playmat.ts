// The playmat's game state: a solo goldfish table for one deck. Pure functions on plain data,
// so the screen can keep an undo history by copying the state.

export type Zone = "library" | "hand" | "battlefield" | "graveyard" | "exile" | "command";
export const ZONES: Zone[] = ["library", "hand", "battlefield", "graveyard", "exile", "command"];
/** Every text the playmat writes (zone names, the log), English by default for the tests; the app
 *  puts the chosen language's in at startup (`setPlaymatText`, from i18n). */
export const PLAYMAT_TEXT = {
  zones: { library: "Library", hand: "Hand", battlefield: "Battlefield", graveyard: "Graveyard", exile: "Exile", command: "Command zone" } as Record<Zone, string>,
  zonesLower: { library: "library", hand: "hand", battlefield: "battlefield", graveyard: "graveyard", exile: "exile", command: "command zone" } as Record<Zone, string>,
  newGame: "New game: 7 cards drawn.",
  drew: (n: number) => (n === 1 ? "Drew a card." : `Drew ${n} cards.`),
  mulligan: (n: number, size: number) => `Mulligan ${n}: new hand of ${size}.`,
  kept: (n: number) => `Kept ${n} cards.`,
  tokenGone: (name: string) => `${name} (token) left the battlefield and is gone.`,
  libraryBottom: "the bottom of the library",
  libraryTop: "the top of the library",
  moved: (name: string, from: string, to: string) => `${name}: ${from} → ${to}.`,
  cast: (name: string) => `Cast ${name}.`,
  untapDraw: (turn: number) => `Turn ${turn}: untapped, drew a card.`,
  shuffled: "Library shuffled.",
  milled: (n: number, names: string) => `Milled ${n}: ${names}.`,
  coin: (heads: boolean) => `Coin: ${heads ? "heads" : "tails"}.`,
  rolled: (sides: number, n: number) => `Rolled a d${sides}: ${n}.`,
  zombieName: (name: string) => `${name} (Zombie copy)`,
  created: (name: string, zombie: boolean) => `Created ${zombie ? `a Zombie copy of ${name}` : `a ${name} token`}.`,
};
export type PlaymatText = typeof PLAYMAT_TEXT;
export const setPlaymatText = (x: PlaymatText) => {
  Object.assign(PLAYMAT_TEXT, x);
  Object.assign(ZONE_NAMES, x.zones);
};
const P = PLAYMAT_TEXT;
export const ZONE_NAMES: Record<Zone, string> = { ...PLAYMAT_TEXT.zones };

export type PCard = {
  id: number;
  scryfallId: string;
  name: string;
  typeLine: string;
  hasBack: boolean;
  commander: boolean;
  /** A token: it stops existing when it leaves the battlefield. */
  token: boolean;
  /** A Ratadrabik of Urborg copy: a 2/2 black Zombie token. */
  zombie: boolean;
  tapped: boolean;
  /** Showing its back face. */
  flipped: boolean;
  counters: number;
  /** Mana value and cost (games saved before the restyle lack them). */
  oracleId?: string;
  cmc?: number;
  manaCost?: string | null;
  /** Makes mana: a non-land one sits in the lands' row. */
  makesMana?: boolean;
  /** Times cast from the command zone (commander tax = 2 each). */
  casts?: number;
};

export type Game = {
  zones: Record<Zone, PCard[]>;
  /** Mulligans taken so far; the opening hand is kept once `kept` is true. */
  mulligans: number;
  kept: boolean;
  turn: number;
  life: number;
  nextId: number;
  log: string[];
};

export type DeckCard = {
  scryfall_id: string;
  name: string;
  type_line: string;
  has_back: boolean;
  commander: boolean;
  qty: number;
  oracle_id?: string;
  cmc?: number;
  mana_cost?: string | null;
  makes_mana?: boolean;
};

/** Random integer in [0, n), from the system's secure generator. */
function random(n: number): number {
  const a = new Uint32Array(1);
  crypto.getRandomValues(a);
  return a[0] % n;
}

export function shuffle<T>(list: T[]): T[] {
  for (let i = list.length - 1; i > 0; i--) {
    const j = random(i + 1);
    [list[i], list[j]] = [list[j], list[i]];
  }
  return list;
}

const front = (typeLine: string) => typeLine.split(" // ")[0];
export const isLand = (c: PCard) => /\bLand\b/.test(front(c.typeLine)) && !c.flipped;
export const isCreature = (c: PCard) => /\bCreature\b/.test(front(c.typeLine));

function log(g: Game, line: string) {
  g.log.unshift(`T${g.turn} · ${line}`);
  if (g.log.length > 50) g.log.length = 50;
}

/** A new game: commanders in the command zone, the rest shuffled, 7 cards drawn. */
export function newGame(cards: DeckCard[]): Game {
  const g: Game = {
    zones: { library: [], hand: [], battlefield: [], graveyard: [], exile: [], command: [] },
    mulligans: 0,
    kept: false,
    turn: 1,
    life: 40,
    nextId: 1,
    log: [],
  };
  for (const c of cards) {
    for (let i = 0; i < c.qty; i++) {
      const card: PCard = {
        id: g.nextId++,
        scryfallId: c.scryfall_id,
        name: c.name,
        typeLine: c.type_line,
        hasBack: c.has_back,
        commander: c.commander,
        token: false,
        zombie: false,
        tapped: false,
        flipped: false,
        counters: 0,
        oracleId: c.oracle_id,
        cmc: c.cmc,
        manaCost: c.mana_cost ?? null,
        makesMana: c.makes_mana ?? false,
        casts: 0,
      };
      (c.commander ? g.zones.command : g.zones.library).push(card);
    }
  }
  shuffle(g.zones.library);
  draw(g, 7, false);
  log(g, P.newGame);
  return g;
}

export function draw(g: Game, n = 1, say = true): number {
  let drawn = 0;
  for (; drawn < n && g.zones.library.length; drawn++) g.zones.hand.push(g.zones.library.shift()!);
  if (say) log(g, P.drew(drawn));
  return drawn;
}

/** How many cards the next mulligan draws: the first is free (7), then one fewer each time. */
export const mulliganSize = (taken: number) => Math.max(0, taken === 0 ? 7 : 7 - taken);

/** Warren's group's mulligan: the hand is set aside, a new hand is drawn (7, 7, 6, 5...), then the
 *  set-aside cards are shuffled back into the library. */
export function mulligan(g: Game) {
  const size = mulliganSize(g.mulligans);
  g.mulligans++;
  const aside = g.zones.hand;
  g.zones.hand = [];
  draw(g, size, false);
  g.zones.library.push(...aside);
  shuffle(g.zones.library);
  log(g, P.mulligan(g.mulligans, size));
}

export function keepHand(g: Game) {
  g.kept = true;
  log(g, P.kept(g.zones.hand.length));
}

export function find(g: Game, id: number): [Zone, number] | null {
  for (const z of ZONES) {
    const i = g.zones[z].findIndex((c) => c.id === id);
    if (i >= 0) return [z, i];
  }
  return null;
}

export function card(g: Game, id: number): PCard | null {
  const at = find(g, id);
  return at ? g.zones[at[0]][at[1]] : null;
}

/** Moves a card. In the library it goes on top unless `bottom`. A token leaving the battlefield
 *  stops existing. Leaving the battlefield untaps, unflips and clears counters. */
export function move(g: Game, id: number, to: Zone, bottom = false) {
  const at = find(g, id);
  if (!at) return;
  const [from, i] = at;
  const [c] = g.zones[from].splice(i, 1);
  if (from === "command" && (to === "battlefield" || to === "hand")) c.casts = (c.casts ?? 0) + 1;
  if (from === "battlefield" && to !== "battlefield") {
    c.tapped = false;
    c.flipped = false;
    c.counters = 0;
  }
  if (c.token && to !== "battlefield") {
    log(g, P.tokenGone(c.name));
    return;
  }
  if (to === "library") {
    if (bottom) g.zones.library.push(c);
    else g.zones.library.unshift(c);
  } else {
    g.zones[to].push(c);
  }
  const where = to === "library" ? (bottom ? P.libraryBottom : P.libraryTop) : P.zonesLower[to];
  log(g, P.moved(c.name, P.zonesLower[from], where));
}

/** Plays a card: permanents go onto the battlefield; instants and sorceries are cast and go to the
 *  graveyard once resolved. */
export function play(g: Game, id: number) {
  const c = card(g, id);
  if (!c) return;
  if (/\b(Instant|Sorcery)\b/.test(front(c.typeLine)) && !c.flipped) {
    const at = find(g, id)!;
    g.zones[at[0]].splice(at[1], 1);
    if (at[0] === "command") c.casts = (c.casts ?? 0) + 1;
    g.zones.graveyard.push(c);
    log(g, P.cast(c.name));
  } else move(g, id, "battlefield");
}

export function toggleTap(g: Game, id: number) {
  const c = card(g, id);
  if (c) c.tapped = !c.tapped;
}

export function untapAll(g: Game) {
  for (const c of g.zones.battlefield) c.tapped = false;
}

/** Next turn: untap everything and draw a card. */
export function nextTurn(g: Game) {
  g.turn++;
  untapAll(g);
  draw(g, 1, false);
  log(g, P.untapDraw(g.turn));
}

export function shuffleLibrary(g: Game) {
  shuffle(g.zones.library);
  log(g, P.shuffled);
}

export function mill(g: Game, n = 1) {
  const cards = g.zones.library.splice(0, n);
  g.zones.graveyard.push(...cards);
  log(g, P.milled(cards.length, cards.map((c) => c.name).join(", ")));
}

/** Commander tax: 2 more for each earlier cast from the command zone. */
export const tax = (c: PCard) => 2 * (c.casts ?? 0);

/** The battlefield in three rows: creatures (tokens included), other permanents, then mana: lands
 *  and what makes mana (rocks, not creatures). Same untapped/tapped lands without counters are
 *  stacked into one pile. */
export type Pile = { cards: PCard[]; key: string };
export function rows(g: Game): { creatures: Pile[]; others: Pile[]; mana: Pile[] } {
  const creatures: Pile[] = [];
  const others: Pile[] = [];
  const mana: Pile[] = [];
  const stacks = new Map<string, Pile>();
  for (const c of g.zones.battlefield) {
    const one = { cards: [c], key: String(c.id) };
    if (c.zombie || (isCreature(c) && !c.flipped)) creatures.push(one);
    else if (isLand(c)) {
      if (c.counters || c.token) {
        mana.push(one);
        continue;
      }
      const k = `${c.scryfallId}|${c.tapped}`;
      const pile = stacks.get(k);
      if (pile) pile.cards.push(c);
      else {
        const p = { cards: [c], key: `land-${k}` };
        stacks.set(k, p);
        mana.push(p);
      }
    } else if (c.makesMana && !isCreature(c)) mana.push(one);
    else others.push(one);
  }
  // Lands first (a card's untapped pile just before its tapped one, so tapping does not move it
  // around), then the rocks.
  const first = new Map<string, number>();
  g.zones.battlefield.forEach((c, i) => first.has(c.scryfallId) || first.set(c.scryfallId, i));
  const at = (p: Pile) => [Number(!isLand(p.cards[0])), first.get(p.cards[0].scryfallId)!, Number(p.cards[0].tapped)];
  mana.sort((a, b) => {
    const [x, y] = [at(a), at(b)];
    return x[0] - y[0] || x[1] - y[1] || x[2] - y[2];
  });
  return { creatures, others, mana };
}

/** Opening-hand figures: lands, and the hand's spells by mana value. */
export function handFacts(hand: PCard[]) {
  const lands = hand.filter(isLand).length;
  const rocks = hand.filter((c) => !isLand(c) && c.makesMana && (c.cmc ?? 9) <= 3).length;
  const cheap = hand.filter((c) => !isLand(c) && c.cmc != null).map((c) => c.cmc!).sort((a, b) => a - b);
  return { lands, rocks, cheap: cheap.slice(0, 3), spells: hand.length - lands };
}

/** A die (or a coin with 2 sides), told in the log. */
export function roll(g: Game, sides: number): number {
  const n = random(sides) + 1;
  log(g, sides === 2 ? P.coin(n === 1) : P.rolled(sides, n));
  return n;
}

/** A token onto the battlefield: an official token, or a copy of a card (Zombie for Ratadrabik). */
export function createToken(
  g: Game,
  t: { scryfallId: string; name: string; typeLine: string; hasBack?: boolean; cmc?: number; makesMana?: boolean; oracleId?: string },
  zombie = false,
) {
  g.zones.battlefield.push({
    id: g.nextId++,
    scryfallId: t.scryfallId,
    name: zombie ? P.zombieName(t.name) : t.name,
    typeLine: t.typeLine,
    hasBack: t.hasBack ?? false,
    commander: false,
    oracleId: t.oracleId,
    cmc: t.cmc,
    makesMana: t.makesMana,
    token: true,
    zombie,
    tapped: false,
    flipped: false,
    counters: 0,
  });
  log(g, P.created(t.name, zombie));
}

export function copyOf(g: Game, id: number, zombie: boolean) {
  const c = card(g, id);
  if (c) createToken(g, { scryfallId: c.scryfallId, name: c.name.replace(/ \(Zombie copy\)$/, ""), typeLine: c.typeLine, hasBack: c.hasBack, cmc: c.cmc, makesMana: c.makesMana, oracleId: c.oracleId }, zombie);
}
