// Game history (rounds 26-29): filters and stats worked out from the logged games, kept apart from
// the screen (GameHistory.svelte) so they can be tested (`npm test`).
import { en } from "./i18n/en.ts";
import type { Game, GameResult } from "./api";

/** "No deck", "4 players" and month names, in the language shown (set at startup by i18n; English for the tests). */
export const HISTORY_TEXT = { ...en.historyRules, locale: en.language.locale };

export type Filters = { deck: number | null; result: GameResult | null; players: number | null; opponent: string | null };
export const NO_FILTERS: Filters = { deck: null, result: null, players: null, opponent: null };

/** A person at the table: their profile, else nobody (guests "Player N" are not tracked). */
export const personKey = (o: Game["opponents"][number]) => (o.profile ? `p:${o.profile}` : null);

export function filterGames(games: Game[], f: Filters): Game[] {
  return games.filter(
    (g) =>
      (f.deck === null || g.deck_id === f.deck) &&
      (f.result === null || g.result === f.result) &&
      (f.players === null || g.players === f.players) &&
      (f.opponent === null || g.opponents.some((o) => personKey(o) === f.opponent)),
  );
}

export type Totals = { games: number; wins: number; losses: number; draws: number; rate: number | null };
export function totals(games: Game[]): Totals {
  const wins = games.filter((g) => g.result === "win").length;
  const losses = games.filter((g) => g.result === "loss").length;
  return { games: games.length, wins, losses, draws: games.length - wins - losses, rate: games.length ? Math.round((100 * wins) / games.length) : null };
}

export type Person = {
  key: string;
  name: string;
  /** The commander they played most, for their face. */
  commander: Game["opponents"][number]["commanders"][number] | null;
  games: number;
  /** Your record against them, and how often they beat you (a team win you shared is not one). */
  wins: number;
  losses: number;
  theirWins: number;
};

/** Everyone you played against (profiles only), most games first. */
export function people(games: Game[]): Person[] {
  const map = new Map<string, Person & { cmdCount: Map<string, number> }>();
  for (const g of games) {
    for (const o of g.opponents) {
      const key = personKey(o);
      if (!key) continue;
      let p = map.get(key);
      if (!p) map.set(key, (p = { key, name: o.name, commander: null, games: 0, wins: 0, losses: 0, theirWins: 0, cmdCount: new Map() }));
      p.games++;
      if (g.result === "win") p.wins++;
      if (g.result === "loss") p.losses++;
      if (o.winner && g.result === "loss") p.theirWins++;
      for (const c of o.commanders) {
        const n = (p.cmdCount.get(c.oracle_id) ?? 0) + 1;
        p.cmdCount.set(c.oracle_id, n);
        if (!p.commander || n > (p.cmdCount.get(p.commander.oracle_id) ?? 0)) p.commander = c;
      }
    }
  }
  return [...map.values()].map(({ cmdCount: _c, ...p }) => p).sort((a, b) => b.games - a.games || a.name.localeCompare(b.name));
}

/** The person who beat you most often (at least twice). */
export function nemesis(games: Game[]): Person | null {
  return people(games)
    .filter((p) => p.theirWins >= 2)
    .sort((a, b) => b.theirWins - a.theirWins || a.games - b.games)[0] ?? null;
}

export type Row = { key: string; label: string; games: number; wins: number; losses: number; rate: number };
const row = (key: string, label: string, list: Game[]): Row => {
  const t = totals(list);
  return { key, label, games: t.games, wins: t.wins, losses: t.losses, rate: t.rate ?? 0 };
};

export function byTableSize(games: Game[]): Row[] {
  const sizes = [...new Set(games.map((g) => g.players))].sort((a, b) => a - b);
  return sizes.map((n) => row(String(n), HISTORY_TEXT.players(n), games.filter((g) => g.players === n)));
}

export function byDeck(games: Game[]): (Row & { art: string | null })[] {
  const names = new Map<string, { label: string; art: string | null }>();
  for (const g of games) {
    const k = g.deck_id === null ? `n:${g.deck_name}` : String(g.deck_id);
    if (!names.has(k)) names.set(k, { label: g.deck_name || HISTORY_TEXT.noDeck, art: g.commanders[0]?.scryfall_id ?? null });
  }
  return [...names.entries()]
    .map(([k, v]) => ({ ...row(k, v.label, games.filter((g) => (g.deck_id === null ? `n:${g.deck_name}` : String(g.deck_id)) === k)), art: v.art }))
    .sort((a, b) => b.games - a.games || a.label.localeCompare(b.label));
}

/** The last n results, oldest first (games come newest first). */
export const lastResults = (games: Game[], n = 10): GameResult[] => games.slice(0, n).map((g) => g.result).reverse();

/** Games by month, newest first, with each month's wins. */
export function byMonth(games: Game[], now = new Date()): { key: string; label: string; games: Game[]; wins: number }[] {
  const out: { key: string; label: string; games: Game[]; wins: number }[] = [];
  for (const g of games) {
    const d = new Date(g.played_at * 1000);
    const key = `${d.getFullYear()}-${d.getMonth()}`;
    let m = out.find((x) => x.key === key);
    if (!m) {
      const label = d.toLocaleDateString(HISTORY_TEXT.locale, { month: "long", ...(d.getFullYear() === now.getFullYear() ? {} : { year: "numeric" }) });
      out.push((m = { key, label: label.charAt(0).toUpperCase() + label.slice(1), games: [], wins: 0 }));
    }
    m.games.push(g);
    if (g.result === "win") m.wins++;
  }
  return out;
}
