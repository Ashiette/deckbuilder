// @ts-nocheck: run by Node directly (npm test), outside the app's type check.
import { test } from "node:test";
import assert from "node:assert/strict";
import { bracketOf, chart, deal, figures, findings, findingKey, pressing, LENSES, NO_TRIAL, points, putIn, sevenOf, split, takeOut, tradeBasics } from "./recon.ts";

const card = (name, over = {}) => ({ oracle: name, name, art: name, kind: "Creature", commander: false, basic: false, cmc: 3, cost: "{2}{B}", pips: [0, 0, 1, 0, 0], mana: "", roles: [], gc: false, price: 2, played: 40, qty: 1, here: 1, proxies: 0, status: "here", place: null, ...over });
const land = (name, mana, qty, over = {}) => card(name, { kind: "Land", cmc: 0, cost: null, pips: [0, 0, 0, 0, 0], mana, qty, here: qty, played: null, ...over });
const boss = card("Boss", { commander: true, cmc: 4, pips: [1, 0, 1, 0, 0] });
const deck = [
  boss,
  ...Array.from({ length: 40 }, (_, i) => card("B" + i, { cmc: 1 + (i % 6), roles: i < 8 ? ["ramp"] : i < 12 ? ["removal", "board-wipe"] : [], gc: i < 5 })),
  ...Array.from({ length: 20 }, (_, i) => card("W" + i, { pips: [1, 0, 0, 0, 0], kind: "Instant", played: i ? 30 : null, here: i > 2 ? 1 : 0, status: ["missing", "in_box", "other_deck"][i] ?? "here" })),
  land("Plains", "W", 18, { basic: true }),
  land("Swamp", "B", 18, { basic: true }),
  land("Tower", "WB", 3),
];
const F = figures(points(deck), "WB");

test("one point per card, and the figures of the deck", () => {
  assert.equal(F.points.length, 100);
  assert.equal(new Set(F.points.map((p) => p.id)).size, 100);
  assert.equal(F.lands, 39);
  assert.equal(F.here, 97);
  assert.equal(F.toBuy, 2);
  assert.equal(F.role.wipe.length, 4);
  assert.equal(F.role.removal.length, 0, "a board wipe is not removal too");
  assert.equal(F.rare.length, 1, "basic lands are not unusual cards");
  assert.deepEqual(F.colours.map((c) => [c.pips, c.lands, c.advised]), [[21, 21, 12], [41, 21, 24]]);
});

test("every lens places every card once, inside the rim", () => {
  for (const lens of LENSES) {
    const c = chart(lens, F);
    assert.equal(new Set(c.places.map((p) => p.point.id)).size, 100, lens);
    assert.equal(c.places.length, 100, lens);
    for (const p of c.places) assert.ok(p.r >= 0 && p.r <= 1 && Number.isFinite(p.a), `${lens} ${p.point.id} ${p.r}`);
  }
  assert.equal(chart("roles", F).gaps.length, 2 + 10 + 9 + Math.max(0, F.want - 39));
});

test("a deck of one colour, a five-colour one and an empty one have a radar too", () => {
  for (const [cards, id] of [[deck, "B"], [deck, "WUBRG"], [[], ""], [[boss], "WB"]])
    for (const lens of LENSES) assert.equal(chart(lens, figures(points(cards), id)).places.length, points(cards).length);
  assert.equal(deal([], null).hand.length, 8);
});

test("the odds agree with the exact ones", () => {
  const O = deal(F.points, boss);
  // Hypergeometric: 39 lands in 99 cards, seven drawn.
  const c = (n, k) => { let x = 1; for (let i = 0; i < k; i++) x = (x * (n - i)) / (i + 1); return x; };
  for (let k = 0; k < 8; k++) assert.ok(Math.abs(O.hand[k] - (100 * c(39, k) * c(60, 7 - k)) / c(99, 7)) < 2.5, `${k} lands`);
  for (let t = 2; t <= 10; t++) assert.ok(O.cast[t] >= O.cast[t - 1] && O.stuck[t] <= O.stuck[t - 1]);
  assert.ok(O.cast[3] > 0 && O.cast[4] < O.drop[4] + 1, "four lands, and both colours among them");
});

test("a change is tried, dropped card by card, and leaves the deck as it was", () => {
  let t = takeOut(NO_TRIAL, deck[1]);
  t = putIn(t, card("New", { here: 0, status: "in_box" }));
  const p = points(deck, t);
  assert.equal(p.length, 100);
  assert.equal(p.find((x) => x.card.name === "New").status, "in_box");
  assert.equal(points(deck).length, 100);
  t = takeOut(t, t.in[0].card);
  t = putIn(t, deck[1]);
  assert.deepEqual(t, NO_TRIAL);
  assert.equal(takeOut(takeOut(NO_TRIAL, deck[1]), deck[1]).out.B0, 1, "no more copies out than there are");
});

test("basic lands are traded as the symbols ask", () => {
  const g = figures(points(deck, tradeBasics(NO_TRIAL, F)), "WB");
  assert.deepEqual(g.colours.map((c) => c.basics), [12, 24]);
  assert.equal(g.points.length, 100);
  assert.equal(new Set(g.points.map((p) => p.id)).size, 100);
  assert.deepEqual(split(7, [1, 1, 1]).reduce((a, b) => a + b), 7);
});

test("the bracket follows the Game Changers, the rest of the deck and the aim", () => {
  assert.equal(bracketOf(5, 1, 3), 3); // set by hand: it stays
  assert.equal(bracketOf(5, 1, null), 4);
  assert.equal(bracketOf(3, 1, 3), 3);
  assert.equal(bracketOf(0, 1, 2), 2);
  assert.equal(bracketOf(0, 4, null), 4);
  const keys = findings(F, 3, true).map((x) => x.key);
  assert.deepEqual(keys.slice(0, 2), ["gc", "away"]);
  assert.ok(!findings(F, 4, false).some((x) => x.key === "gc" || x.key === "short"));
});

test("a hand is seven cards without the commander", () => {
  const h = sevenOf(F.points, () => 0);
  assert.equal(h.length, 7);
  assert.ok(h.every((c) => !c.commander));
});

test("beside the cards: two real gaps at most, and none for a deck barely started", () => {
  const all = [{ key: "away", n: 5, missing: 2, cost: 1, box: 2, other: 1 }, { key: "short", role: "ramp", n: 7, want: 10 }, { key: "lands", n: 36, want: 38, far: false }, { key: "short", role: "draw", n: 8, want: 10 }, { key: "short", role: "wipe", n: 0, want: 2 }];
  assert.deepEqual(pressing(all, 100).map(findingKey), ["f-ramp", "f-draw"]);
  assert.deepEqual(pressing(all, 20), []);
});
