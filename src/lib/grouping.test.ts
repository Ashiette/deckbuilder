// @ts-nocheck: run by Node directly (npm test), outside the app's type check.
// Collection grouping (round 38). Run with `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { buildGroups, colorGroups } from "./grouping.ts";

const card = (name, colors, type_line, rarity = "common", extra = {}) => ({
  name, colors, type_line, rarity, qty: 1, price_eur: 1, sets: [["one", "Set One"]], boxes: ["Blanc"], in_decks: [], ...extra,
});

test("split multicolour: each colour and still its own group", () => {
  assert.deepEqual(colorGroups("WB", "Legendary Creature", true), ["W", "B", "WB"]);
  assert.deepEqual(colorGroups("WB", "Legendary Creature", false), ["WB"]);
  assert.deepEqual(colorGroups("WB", "Land", true), ["lands"]);
  const g = buildGroups([card("Teysa Karlov", "WB", "Legendary Creature — Human Advisor")], "colour", true);
  assert.deepEqual(g.map((x) => x.label), ["White", "Black", "Orzhov"]);
});

test("inside a type: mythic first, then by name; lands get their own divider", () => {
  const g = buildGroups(
    [card("Brainstorm", "U", "Instant"), card("Cyclonic Rift", "U", "Instant", "mythic"), card("Arcane Denial", "U", "Instant"), card("Island", "", "Basic Land — Island")],
    "colour",
    false,
  );
  assert.deepEqual(g[0].dividers[0].cards.map((c) => c.name), ["Cyclonic Rift", "Arcane Denial", "Brainstorm"]);
  assert.equal(g[1].key, "lands");
  assert.equal(g[1].dividers[0].label, "Lands");
});

test("by set: newest first, with the year", () => {
  const g = buildGroups(
    [card("A", "U", "Instant", "common", { sets: [["lea", "Alpha", "1993-08-05"], ["mh3", "Modern Horizons 3", "2024-06-14"]] }), card("B", "U", "Instant", "common", { sets: [["xxx", "Unknown"]] })],
    "set",
    false,
  );
  assert.deepEqual(g.map((x) => x.label), ["Modern Horizons 3", "Alpha", "Unknown"]);
  assert.equal(g[0].detail, "2024");
});

test("by type: dividers by colour; by box: boxes then decks; count and value", () => {
  const cards = [
    card("Sol Ring", "", "Artifact", "uncommon", { qty: 2, price_eur: 1.5, boxes: [], in_decks: [["Spock", 1], ["Atraxa", 1]] }),
    card("Counterspell", "U", "Instant", "uncommon", { qty: 3, price_eur: 1 }),
  ];
  const t = buildGroups(cards, "type", false);
  assert.deepEqual(t.map((x) => x.label), ["Instants", "Artifacts"]);
  assert.equal(t[1].dividers[0].label, "Colourless");
  const b = buildGroups(cards, "box", false);
  assert.deepEqual(b.map((x) => x.key), ["box:Blanc", "deck:Atraxa", "deck:Spock"]);
  assert.equal(b[0].count, 3);
  assert.equal(b[0].value, 3);
});
