// The scanner's rules, apart from the camera: when a card seen in the camera's pictures is counted, and
// the list of scanned cards. Pure: tested by `npm test`.
import type { Scanned, ScanPrinting, SeenCard } from "$lib/api";

/** A line of the list: copies of one printing, foil or not, in one language. */
export type ScanLine = {
  key: number;
  printing: ScanPrinting;
  /** The other printings it could be, when the exact one is not certain. */
  others: ScanPrinting[];
  certain: boolean;
  foil: boolean;
  lang: string | null;
  qty: number;
};

/** Pictures that must show the same card before it counts. */
const AGREE = 2;
/** More pictures given to read the exact printing, when the card itself is known. */
const PATIENCE = 4;
/** Pictures without a card before it is taken for gone (`already` then decides if it comes back). */
const GONE = 5;
/** How far a card can move between two pictures and be the same one, as a part of the picture. */
const NEAR = 0.08;

/** A card on the camera's picture: its outline, and how far it is. */
export type Mark = {
  key: number;
  corners: [number, number][];
  /** A card not recognised yet, one being read, or one that counted. */
  state: "seen" | "reading" | "counted";
  /** What it is, once known; for a card that counted, the answer that counted. */
  found: Scanned | null;
};

type Track = Mark & { name: string; seen: Scanned[]; tries: number; away: number };

const middle = (c: [number, number][]) => [c.reduce((n, p) => n + p[0], 0) / 4, c.reduce((n, p) => n + p[1], 0) / 4];
const apart = (a: Mark, c: SeenCard) => {
  const [m, n] = [middle(a.corners), middle(c.corners)];
  return Math.hypot(m[0] - n[0], m[1] - n[1]);
};

/** Follows every card under the camera from one picture to the next: feed it each answer, it says which cards
 *  count. A card counts once for as long as it stays in view. */
export class Watcher {
  #tracks: Track[] = [];
  #next = 1;
  /** What the screen draws. */
  marks: Mark[] = [];

  /** The cards already counted: the scanner only has to say where they are. */
  get known(): string[] {
    const open = new Set(this.#tracks.filter((k) => k.state !== "counted").map((k) => k.name));
    return [...new Set(this.#tracks.filter((k) => k.state === "counted" && !open.has(k.name)).map((k) => k.name))];
  }

  /** One picture's cards. Returns the marks of those that count now. */
  see(cards: SeenCard[]): Mark[] {
    const free = new Set(this.#tracks);
    const nearest = (c: SeenCard, from: Track[], most: number) => {
      const best = from.filter((k) => free.has(k)).sort((a, b) => apart(a, c) - apart(b, c))[0];
      return best && apart(best, c) <= most ? best : undefined;
    };
    const now: Mark[] = [];
    const counted: Mark[] = [];
    // The recognised cards first: a card with glare on it must not take the place of another.
    for (const c of [...cards].sort((a, b) => Number(!!b.found) - Number(!!a.found))) {
      const name = c.found?.printings[0]?.name;
      // Alone with its name, it is the same card wherever the camera moved.
      const same = this.#tracks.filter((k) => k.name === name);
      let k = name ? nearest(c, same, same.length > 1 ? NEAR * 2 : 9) : nearest(c, this.#tracks, NEAR);
      if (!k) {
        if (!c.found || !name) {
          now.push({ key: -1 - now.length, corners: c.corners, state: "seen", found: null });
          continue;
        }
        k = { key: this.#next++, name, corners: c.corners, state: "reading", found: null, seen: [], tries: 0, away: 0 };
        this.#tracks.push(k);
      }
      free.delete(k);
      k.corners = c.corners;
      k.away = 0;
      if (c.found && k.state !== "counted") {
        k.seen.push(c.found);
        k.found = c.found;
        // While another card is being read, this one waits for its turn.
        if (c.found.read.length || c.found.exact || !cards.some((o) => o.found?.read.length)) k.tries++;
        const best = settle(k.seen);
        if (k.seen.length >= AGREE && (best.exact || k.tries >= PATIENCE)) {
          k.found = best;
          k.state = "counted";
          k.seen = [];
          counted.push(k);
        }
      }
      now.push(k);
    }
    for (const k of free) k.away++;
    // A card named by one picture alone was a mistake: it goes at once.
    this.#tracks = this.#tracks.filter((k) => k.away < (k.state === "counted" ? GONE : 2));
    this.marks = now.map(({ key, corners, state, found }) => ({ key, corners, state, found }));
    return counted;
  }

  /** The list changed by hand: the cards under the camera may count again. */
  forget() {
    this.#tracks = [];
    this.marks = [];
  }
}

/** Several answers about one card made into one: the exact printing named most often; if none is exact,
 *  the first choice named most often. The language counts if read at least once; foil or not, by the majority of those that could tell. */
export function settle(seen: Scanned[]): Scanned {
  const exact = seen.filter((s) => s.exact);
  const from = exact.length ? exact : seen;
  const votes = new Map<string, number>();
  for (const s of from) votes.set(s.printings[0].scryfall_id, (votes.get(s.printings[0].scryfall_id) ?? 0) + 1);
  const [id, n] = [...votes].sort((a, b) => b[1] - a[1])[0];
  const best = from.filter((s) => s.printings[0].scryfall_id === id).sort((a, b) => a.difference - b.difference)[0];
  // Two exact readings that disagree: not certain after all.
  const split = [...votes].some(([other, m]) => other !== id && m === n);
  const langs = seen.map((s) => s.lang).filter((l): l is string => !!l);
  const lang = langs.sort((a, b) => langs.filter((x) => x === b).length - langs.filter((x) => x === a).length)[0] ?? null;
  const foils = seen.filter((s) => s.foil === true).length;
  const plain = seen.filter((s) => s.foil === false).length;
  return { ...best, exact: best.exact && !split, lang, foil: foils + plain ? foils > plain : null };
}

let next = Date.now();

/** The line of a card already in the list: the camera never counts it again by itself, only a tap does.
 *  The same card in another printing is another card, unless one of the two printings is not certain. */
export function already(lines: ScanLine[], found: Scanned): ScanLine | undefined {
  const p = found.printings[0];
  return lines.find((l) => l.printing.scryfall_id === p.scryfall_id || (l.printing.name === p.name && !(l.certain && found.exact)));
}

/** Adds a counted card: one more copy of a line already there, or a new line at the top. */
export function addLine(lines: ScanLine[], found: Scanned): ScanLine {
  const p = found.printings[0];
  const foil = p.has_foil && (found.foil === true || !p.has_normal);
  const lang = found.lang === "en" ? null : found.lang;
  const same = lines.findIndex((l) => l.printing.scryfall_id === p.scryfall_id && l.foil === foil && l.lang === lang);
  if (same >= 0) {
    const [l] = lines.splice(same, 1);
    l.qty++;
    lines.unshift(l);
    return lines[0];
  }
  lines.unshift({ key: next++, printing: p, others: found.exact ? [] : found.printings.slice(1), certain: found.exact, foil, lang, qty: 1 });
  return lines[0];
}

/** The part of the camera's picture that can be seen on the screen. `video`: the camera's picture; `box`: the video
 *  element, which it covers (object-fit: cover). All in pixels. */
export function cut(video: { w: number; h: number }, box: { w: number; h: number }): { x: number; y: number; w: number; h: number } {
  const scale = Math.max(box.w / video.w, box.h / video.h);
  const [w, h] = [Math.min(video.w, box.w / scale), Math.min(video.h, box.h / scale)];
  return { x: (video.w - w) / 2, y: (video.h - h) / 2, w, h };
}
