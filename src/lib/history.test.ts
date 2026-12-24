// @ts-nocheck: run by Node directly (npm test), outside the app's type check.
import { test } from "node:test";
import assert from "node:assert/strict";
import { byDeck, byMonth, byTableSize, filterGames, lastResults, nemesis, NO_FILTERS, people, totals } from "./history.ts";

const cmd = (id) => ({ oracle_id: id, name: id, scryfall_id: null, color_identity: "" });
const leo = (won = false, c = "atraxa") => ({ profile: "leo", name: "Léo", commanders: [cmd(c)], winner: won });
const guest = (won = false) => ({ profile: null, name: "Player 3", commanders: [], winner: won });
let id = 0;
const game = (deck, result, players, opponents, day) => ({
  id: ++id, deck_id: deck, deck_name: `Deck ${deck}`, commanders: [], result, players, opponents,
  played_at: Date.UTC(2026, 11, day) / 1000, turns: null, note: "",
});
// Newest first, as the app lists them.
const games = [
  game(1, "loss", 4, [leo(true), guest()], 10),
  game(2, "win", 3, [leo(false, "elesh"), guest()], 8),
  game(1, "loss", 4, [leo(true)], 5),
  game(1, "draw", 4, [guest()], 2),
  game(2, "loss", 4, [guest(true)], -20),
];

test("totals and filters", () => {
  assert.deepEqual(totals(games), { games: 5, wins: 1, losses: 3, draws: 1, rate: 20 });
  assert.equal(filterGames(games, { ...NO_FILTERS, deck: 1 }).length, 3);
  assert.equal(filterGames(games, { ...NO_FILTERS, result: "loss", players: 4 }).length, 3);
  assert.equal(filterGames(games, { ...NO_FILTERS, opponent: "p:leo" }).length, 3);
  assert.equal(totals([]).rate, null);
});

test("people, nemesis: profiles only, their most played commander", () => {
  const p = people(games);
  assert.equal(p.length, 1, "guests are not tracked");
  assert.deepEqual([p[0].games, p[0].wins, p[0].losses, p[0].theirWins, p[0].commander.oracle_id], [3, 1, 2, 2, "atraxa"]);
  assert.equal(nemesis(games)?.name, "Léo");
  assert.equal(nemesis(games.slice(1)), null, "one win is not enough");
});

test("a team win shared with someone is not a win against you", () => {
  const shared = [game(1, "win", 4, [leo(true), guest()], 9), game(1, "win", 4, [leo(true), guest()], 8), game(1, "loss", 4, [leo(true), guest(true)], 7)];
  const p = people(shared)[0];
  assert.deepEqual([p.games, p.wins, p.losses, p.theirWins], [3, 2, 1, 1]);
  assert.equal(nemesis(shared), null);
});

test("by table size, by deck, last results, months", () => {
  assert.deepEqual(byTableSize(games).map((r) => [r.label, r.games, r.rate]), [["3 players", 1, 100], ["4 players", 4, 0]]);
  assert.deepEqual(byDeck(games).map((r) => [r.label, r.wins, r.losses]), [["Deck 1", 0, 2], ["Deck 2", 1, 1]]);
  assert.deepEqual(lastResults(games, 3), ["loss", "win", "loss"]);
  const months = byMonth(games, new Date(Date.UTC(2026, 11, 11)));
  assert.deepEqual(months.map((m) => [m.label, m.games.length, m.wins]), [["December", 4, 1], ["November", 1, 0]]);
});
