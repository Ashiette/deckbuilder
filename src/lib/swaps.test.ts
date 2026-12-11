// @ts-nocheck: run by Node directly (npm test), outside the app's type check.
import { test } from "node:test";
import assert from "node:assert/strict";
import { swaps, kind } from "./swaps.ts";

const slot = (name, type_line, board = "main") => ({ oracle_id: name, name, type_line, board, scryfall_id: "x" });
const card = (name, type_line, inclusion, in_deck = false, in_boxes = 1) => ({ oracle_id: name, name, type_line, inclusion, in_deck, in_boxes, scryfall_id: "x" });

test("kinds come from the front face", () => {
  assert.equal(kind("Artifact Creature — Golem"), "Creature");
  assert.equal(kind("Instant // Sorcery"), "Instant");
  assert.equal(kind("Legendary Land"), "Land");
});

test("the most played card in a box replaces the least played of its kind", () => {
  const slots = [
    slot("Weak Bear", "Creature — Bear"), // not on EDHREC: 0 %
    slot("Okay Elf", "Creature — Elf"),
    slot("Shock", "Instant"),
    slot("Forest", "Basic Land — Forest"),
    slot("Rata", "Legendary Creature", "commander"),
  ];
  const cards = [
    card("Okay Elf", "Creature — Elf", 30, true),
    card("Shock", "Instant", 40, true),
    card("Great Zombie", "Creature — Zombie", 50),
    card("Good Wizard", "Creature — Wizard", 40),
    card("Bolt", "Instant", 50), // only 10 points over Shock: not worth it
    card("Not Owned", "Creature", 90, false, 0),
    card("Forest Two", "Land", 60), // the only land is basic: nothing to swap out
  ];
  const r = swaps(slots, cards);
  assert.deepEqual(r.map((s) => [s.out.name, s.in.name]), [["Weak Bear", "Great Zombie"]]);
  // Good Wizard (40) over Okay Elf (30) is only 10 points; with a gap of 10 it is proposed.
  assert.deepEqual(swaps(slots, cards, 8, 10).map((s) => s.in.name), ["Great Zombie", "Bolt", "Good Wizard"]);
});
