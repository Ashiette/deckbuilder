// @ts-nocheck
import test from "node:test";
import assert from "node:assert/strict";
import { flow, peaks, run, sink } from "./flow.ts";

const lines = (m) => m.match(/M-8 [^M']+/g).map((l) => l.split(/[ML]/).filter(Boolean).map((p) => p.trim().split(" ").map(Number)));
/** Highest point of any line near x (0 = top). */
const top = (m, x) => Math.min(...lines(m).map((l) => l.reduce((a, b) => (Math.abs(b[0] - x) < Math.abs(a[0] - x) ? b : a))[1]).filter((y) => y > 30));
const shift = (m, still, i, x) => lines(still)[i].find((p) => p[0] >= x)[1] - lines(m)[i].find((p) => p[0] >= x)[1];

test("every drawing is a usable mask, whatever the data", () => {
  for (const m of [peaks([]), peaks([0, 0]), peaks([310, 380, 420, 290, 360, 210, 164]), run([]), run(["win", "loss", "draw", "win"]), sink(0), sink(1), sink(3), sink(-1)]) {
    assert.ok(m.startsWith('url("data:image/svg+xml,') && m.endsWith('")') && !/NaN|Infinity|[<>#]/.test(m));
    assert.ok(m.length < 40000, String(m.length));
  }
});
test("the lines rise most where the number is largest", () => {
  const flat = flow(400, 120, 7, [], 1.4, true), m = peaks([1, 4, 2]);
  const at = (x) => shift(m, flat, 14, x);
  assert.ok(at(200) > at(333) && at(333) > at(66) && at(66) > 0);
});
test("the lines sink as life goes", () => {
  const i = 27;
  assert.ok(shift(sink(1), sink(0.5), i, 103) > 0 && shift(sink(0.5), sink(0.1), i, 103) > 0);
});
