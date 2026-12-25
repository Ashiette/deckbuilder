// @ts-nocheck
import test from "node:test";
import assert from "node:assert/strict";
import { moon, moonStep, readiness } from "./moon.ts";

test("a deck is a full moon only when nothing is missing", () => {
  const d = { cards: 100, in_box: 0, other_deck: 0, missing: 0 };
  assert.equal(moonStep(readiness(d)), 1);
  assert.equal(moonStep(readiness({ ...d, missing: 1 })), 0.95);
  assert.equal(moonStep(readiness({ ...d, in_box: 30, other_deck: 5, missing: 5 })), 0.6);
  assert.equal(moonStep(readiness({ ...d, cards: 61 })), 0.6);
});
test("a planned deck counts the cards owned, wherever they are", () => {
  assert.equal(moonStep(readiness({ cards: 100, in_box: 60, other_deck: 10, missing: 30, planned: true })), 0.7);
});
test("every phase draws a mask: full without dots, new with dots only", () => {
  for (let f = -0.1; f <= 1.2; f += 0.05) {
    const m = moon(f);
    assert.ok(m.startsWith('url("data:image/svg+xml,') && m.endsWith('")') && !/NaN|Infinity|[<>#]/.test(m), String(f));
    assert.ok(m.length < 16000, `${f}: ${m.length}`);
  }
  assert.ok(!moon(1).includes("stroke") && !moon(0).includes("A50"));
});
