// @ts-nocheck: run by Node directly (npm test), outside the app's type check.
import { test } from "node:test";
import assert from "node:assert/strict";
import { symbolClass } from "./mana.ts";

test("Scryfall symbols map to Mana font classes the font has", () => {
  // {T} in Treasure's reminder text drew an empty grey square ("ms-t" does not exist).
  assert.equal(symbolClass("{T}"), "tap");
  assert.equal(symbolClass("Q"), "untap");
  assert.equal(symbolClass("{2/W}"), "2w");
  assert.equal(symbolClass("{W/U/P}"), "wup");
  assert.equal(symbolClass("{½}"), "1-2");
  assert.equal(symbolClass("{G}"), "g");
});
