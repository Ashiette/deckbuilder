// @ts-nocheck: run by Node directly (npm test), outside the app's type check.
// Playmat rules: commander tax, the battlefield's rows and stacked lands, opening-hand figures.
import { test } from "node:test";
import assert from "node:assert/strict";
import { copyOf, handFacts, move, newGame, play, rows, tax, toggleTap } from "./playmat.ts";

const deck = [
  { scryfall_id: "teysa", name: "Teysa Karlov", type_line: "Legendary Creature — Human Advisor", has_back: false, commander: true, qty: 1, cmc: 4 },
  { scryfall_id: "plains", name: "Plains", type_line: "Basic Land — Plains", has_back: false, commander: false, qty: 30, cmc: 0, makes_mana: true },
  { scryfall_id: "ring", name: "Sol Ring", type_line: "Artifact", has_back: false, commander: false, qty: 1, cmc: 1, makes_mana: true },
  { scryfall_id: "pact", name: "Grave Pact", type_line: "Enchantment", has_back: false, commander: false, qty: 1, cmc: 4 },
  { scryfall_id: "liesa", name: "Liesa", type_line: "Legendary Creature — Angel", has_back: false, commander: false, qty: 1, cmc: 5 },
];

function onField(g, name) {
  const all = Object.values(g.zones).flat();
  const c = all.find((c) => c.name === name && !g.zones.battlefield.includes(c));
  move(g, c.id, "battlefield");
  return c;
}

test("commander tax grows by 2 with each cast from the command zone", () => {
  const g = newGame(deck);
  const t = g.zones.command[0];
  assert.equal(tax(t), 0);
  move(g, t.id, "battlefield");
  move(g, t.id, "command");
  assert.equal(tax(t), 2);
  move(g, t.id, "battlefield");
  assert.equal(tax(t), 4);
});

test("rows: creatures, other permanents, then lands stacked and rocks", () => {
  const g = newGame(deck);
  for (let i = 0; i < 3; i++) onField(g, "Plains");
  const ring = onField(g, "Sol Ring");
  onField(g, "Grave Pact");
  const liesa = onField(g, "Liesa");
  const r = rows(g);
  assert.deepEqual(r.creatures.map((p) => p.cards[0].name), ["Liesa"]);
  assert.deepEqual(r.others.map((p) => p.cards[0].name), ["Grave Pact"]);
  assert.deepEqual(r.mana.map((p) => [p.cards[0].name, p.cards.length]), [["Plains", 3], ["Sol Ring", 1]]);
  // A tapped Plains leaves the untapped pile.
  toggleTap(g, r.mana[0].cards[0].id);
  assert.deepEqual(rows(g).mana.map((p) => p.cards.length), [2, 1, 1]);
  // A Ratadrabik Zombie copy is a creature even of a non-creature card.
  copyOf(g, ring.id, true);
  assert.equal(rows(g).creatures.length, 2);
  void liesa;
});

test("playing an instant or a sorcery casts it into the graveyard", () => {
  const g = newGame([...deck, { scryfall_id: "bolt", name: "Swords", type_line: "Instant", has_back: false, commander: false, qty: 1, cmc: 1 }]);
  const all = Object.values(g.zones).flat();
  play(g, all.find((c) => c.name === "Swords").id);
  play(g, all.find((c) => c.name === "Grave Pact").id);
  assert.deepEqual(g.zones.graveyard.map((c) => c.name), ["Swords"]);
  assert.deepEqual(g.zones.battlefield.map((c) => c.name), ["Grave Pact"]);
});

test("opening-hand figures", () => {
  const hand = [
    { name: "Plains", typeLine: "Basic Land — Plains", cmc: 0, makesMana: true },
    { name: "Sol Ring", typeLine: "Artifact", cmc: 1, makesMana: true },
    { name: "Grave Pact", typeLine: "Enchantment", cmc: 4 },
    { name: "Liesa", typeLine: "Legendary Creature — Angel", cmc: 5 },
  ];
  assert.deepEqual(handFacts(hand), { lands: 1, rocks: 1, cheap: [1, 4, 5], spells: 3 });
});
