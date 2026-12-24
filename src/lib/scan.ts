// The scanner's rules, apart from the camera: when a card seen in the camera's pictures is counted, and
// the list of scanned cards. Pure: tested by `npm test`.
import type { Scanned, ScanPrinting } from "$lib/api";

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

/** Pictures in a row that must show the same card before it counts. */
const AGREE = 2;
/** More pictures given to read the exact printing, when the card itself is known. */
const PATIENCE = 4;
/** Thorough looks without the card before the same card is read again (`already` then decides). */
const GONE = 3;

/** Watches the camera's pictures one after the other: feed it each answer, it says when a card counts. */
export class Watcher {
  #name = "";
  #seen: Scanned[] = [];
  /** The card just counted, still under the camera. */
  #done = "";
  #away = 0;

  /** The next picture deserves a thorough look: the quick one found nothing. */
  deep = false;
  /** What the screen says: nothing seen, a card being read, or waiting for the next one. */
  state: "empty" | "reading" | "counted" = "empty";

  /** The first picture of a card only has to say which one it is: the next ones read its small print. */
  get glance(): boolean {
    return !this.#seen.length;
  }

  /** The card already counted: the scanner only has to say if it is still there. */
  get known(): string | null {
    return this.#done || null;
  }

  /** One picture's answer (`deep` still says how it was looked at). Returns the card when it counts. */
  see(found: Scanned | null): Scanned | null {
    const thorough = this.deep;
    this.deep = !found && !thorough;
    // A quick look that finds nothing means nothing: the thorough one follows.
    if (!found && !thorough) return null;
    const name = found?.printings[0]?.name ?? "";
    if (this.#done) {
      if (name === this.#done) {
        this.#away = 0;
        return null;
      }
      if (++this.#away < (found ? 2 : GONE)) return null;
      this.#done = "";
      this.#start();
    }
    if (!found) {
      // One blurred picture does not lose the card being read.
      if (this.#seen.length && ++this.#away < 2) return null;
      this.#start();
      this.state = "empty";
      return null;
    }
    this.#away = 0;
    if (name !== this.#name) {
      this.#start();
      this.#name = name;
    }
    this.#seen.push(found);
    this.state = "reading";
    if (this.#seen.length < AGREE) return null;
    const best = settle(this.#seen);
    if (!best.exact && this.#seen.length < PATIENCE) return null;
    this.#start();
    this.#done = name;
    this.state = "counted";
    return best;
  }

  /** The list changed by hand: the card under the camera may count again. */
  forget() {
    this.#done = "";
    this.#start();
    this.state = "empty";
  }

  #start() {
    this.#name = "";
    this.#seen = [];
    this.#away = 0;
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

/** Where to cut the camera's picture so it shows the frame on the screen with a margin around it.
 *  `video`: the camera's picture; `box`: the video element, which it covers (object-fit: cover);
 *  `frame`: the frame on the screen, relative to the video element. All in pixels. */
export function cut(
  video: { w: number; h: number },
  box: { w: number; h: number },
  frame: { x: number; y: number; w: number; h: number },
): { x: number; y: number; w: number; h: number; guide: [number, number, number, number] } {
  const scale = Math.max(box.w / video.w, box.h / video.h);
  const [dx, dy] = [(video.w * scale - box.w) / 2, (video.h * scale - box.h) / 2];
  const [mx, my] = [frame.w * 0.125, frame.h * 0.095];
  const x0 = Math.max(0, (frame.x - mx + dx) / scale);
  const y0 = Math.max(0, (frame.y - my + dy) / scale);
  const x1 = Math.min(video.w, (frame.x + frame.w + mx + dx) / scale);
  const y1 = Math.min(video.h, (frame.y + frame.h + my + dy) / scale);
  const [w, h] = [x1 - x0, y1 - y0];
  const at = (v: number, d: number, from: number, size: number) => ((v + d) / scale - from) / size;
  return {
    x: x0,
    y: y0,
    w,
    h,
    guide: [at(frame.x, dx, x0, w), at(frame.y, dy, y0, h), at(frame.x + frame.w, dx, x0, w), at(frame.y + frame.h, dy, y0, h)],
  };
}
