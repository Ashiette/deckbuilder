// @ts-nocheck: run by Node directly (npm test), outside the app's type check.
import assert from "node:assert/strict";
import test from "node:test";
import { neck, necks } from "./own/confluence/blobs.ts";

const drop = (x, y, d) => ({ x, y, d, fill: "red" });
test("two drops hold together only while they are close", () => {
  assert.ok(neck(drop(0, 0, 60), drop(50, 0, 60))); // over each other
  assert.ok(neck(drop(0, 0, 60), drop(66, 0, 60))); // nearly touching
  assert.equal(neck(drop(0, 0, 60), drop(90, 0, 60)), null); // apart
  assert.equal(neck(drop(0, 0, 100), drop(40, 40, 20)), null); // one in the other
  assert.equal(neck(drop(0, 0, 0), drop(0, 0, 0)), null);
});
test("never a number missing, wherever they are", () => {
  for (let x = -120; x <= 120; x += 3) for (const d of [4, 48, 116]) {
    const p = neck(drop(0, 0, 60), drop(x, x / 3, d));
    assert.ok(!p || !/NaN|Infinity/.test(p), `${x} ${d}`);
  }
  assert.equal(necks([drop(0, 0, 60), drop(62, 0, 60), drop(124, 0, 60)]).length, 2);
});
