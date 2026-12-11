// @ts-nocheck: run by Node directly (npm test), outside the app's type check.
import { test } from "node:test";
import assert from "node:assert/strict";
import { landCount } from "./lands.ts";

const spells = (n, cmc, ramp = false) => Array.from({ length: n }, () => ({ cmc, ramp, draw: false }));

test("few spells picked: the usual 36", () => {
  assert.deepEqual(landCount(spells(5, 3)), { lands: 36, avg: 0, cheap: 0, fromCurve: false });
});

test("the curve sets the count", () => {
  // Average 3, no cheap ramp: 31.42 + 9.39 = 40.81 → capped at 40.
  assert.equal(landCount(spells(60, 3)).lands, 40);
  // Average 2.5 with 10 cheap ramp pieces (mana value 1): 50 at 3 + 10 at 1 → avg 2.67;
  // 31.42 + 8.35 − 2.8 = 36.97 → 37.
  const r = landCount([...spells(50, 3), ...spells(10, 1, true)]);
  assert.deepEqual([r.lands, r.cheap], [37, 10]);
  // A low curve: average 2 → 37.68 − 0 → 38; with 20 cheap ramp → 32.
  assert.equal(landCount([...spells(40, 2), ...spells(20, 2, true)]).lands, 32);
  // Never below 30.
  assert.equal(landCount(spells(40, 1, true)).lands, 30);
});
