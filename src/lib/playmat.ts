// The playmat's game state: a solo goldfish table for one deck. Pure functions on plain data,
// so the screen can keep an undo history by copying the state.

export type Zone = "library" | "hand" | "battlefield" | "graveyard" | "exile" | "command";
export const ZONES: Zone[] = ["library", "hand", "battlefield", "graveyard", "exile", "command"];
export const ZONE_NAMES: Record<Zone, string> = {
  library: "Library",
  hand: "Hand",
  battlefield: "Battlefield",
  graveyard: "Graveyard",
  exile: "Exile",
  command: "Command zone",
};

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
  g.log.unshift(line);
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
      };
      (c.commander ? g.zones.command : g.zones.library).push(card);
    }
  }
  shuffle(g.zones.library);
  draw(g, 7, false);
  log(g, "New game: 7 cards drawn.");
  return g;
}

export function draw(g: Game, n = 1, say = true): number {
  let drawn = 0;
  for (; drawn < n && g.zones.library.length; drawn++) g.zones.hand.push(g.zones.library.shift()!);
  if (say) log(g, drawn === 1 ? "Drew a card." : `Drew ${drawn} cards.`);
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
  log(g, `Mulligan ${g.mulligans}: new hand of ${size}.`);
}

export function keepHand(g: Game) {
  g.kept = true;
  log(g, `Kept ${g.zones.hand.length} cards.`);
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
  if (from === "battlefield" && to !== "battlefield") {
    c.tapped = false;
    c.flipped = false;
    c.counters = 0;
  }
  if (c.token && to !== "battlefield") {
    log(g, `${c.name} (token) left the battlefield and is gone.`);
    return;
  }
  if (to === "library") {
    if (bottom) g.zones.library.push(c);
    else g.zones.library.unshift(c);
  } else {
    g.zones[to].push(c);
  }
  const where = to === "library" ? (bottom ? "the bottom of the library" : "the top of the library") : ZONE_NAMES[to].toLowerCase();
  log(g, `${c.name}: ${ZONE_NAMES[from].toLowerCase()} → ${where}.`);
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
  log(g, `Turn ${g.turn}: untapped, drew a card.`);
}

export function shuffleLibrary(g: Game) {
  shuffle(g.zones.library);
  log(g, "Library shuffled.");
}

export function mill(g: Game, n = 1) {
  const cards = g.zones.library.splice(0, n);
  g.zones.graveyard.push(...cards);
  log(g, `Milled ${cards.length}: ${cards.map((c) => c.name).join(", ")}.`);
}

/** A token onto the battlefield: an official token, or a copy of a card (Zombie for Ratadrabik). */
export function createToken(
  g: Game,
  t: { scryfallId: string; name: string; typeLine: string; hasBack?: boolean },
  zombie = false,
) {
  g.zones.battlefield.push({
    id: g.nextId++,
    scryfallId: t.scryfallId,
    name: zombie ? `${t.name} (Zombie copy)` : t.name,
    typeLine: t.typeLine,
    hasBack: t.hasBack ?? false,
    commander: false,
    token: true,
    zombie,
    tapped: false,
    flipped: false,
    counters: 0,
  });
  log(g, `Created ${zombie ? `a Zombie copy of ${t.name}` : `a ${t.name} token`}.`);
}

export function copyOf(g: Game, id: number, zombie: boolean) {
  const c = card(g, id);
  if (c) createToken(g, { scryfallId: c.scryfallId, name: c.name.replace(/ \(Zombie copy\)$/, ""), typeLine: c.typeLine, hasBack: c.hasBack }, zombie);
}
