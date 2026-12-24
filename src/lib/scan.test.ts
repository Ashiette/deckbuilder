// @ts-nocheck
import test from "node:test";
import assert from "node:assert/strict";
import { addLine, already, cut, settle, Watcher } from "./scan.ts";

const card = (name, id = name, more = {}) => ({
  printings: [{ scryfall_id: id, name, has_normal: true, has_foil: true }, { scryfall_id: id + "-other", name, has_normal: true, has_foil: true }],
  exact: true, lang: null, foil: null, difference: 50, ...more,
});

test("a card counts once, after two pictures that agree", () => {
  const w = new Watcher();
  assert.equal(w.see(card("Sol Ring")), null);
  assert.equal(w.see(card("Sol Ring")).printings[0].name, "Sol Ring");
  for (let i = 0; i < 10; i++) assert.equal(w.see(card("Sol Ring")), null, "still under the camera");
  assert.equal(w.state, "counted");
});

const none = (w) => (w.see(null), w.see(null)); // a quick look, then a thorough one

test("the next copy of the same card counts once the first is gone", () => {
  const w = new Watcher();
  w.see(card("Sol Ring"));
  assert.ok(w.see(card("Sol Ring")));
  assert.equal(w.known, "Sol Ring");
  none(w), none(w);
  assert.equal(w.see(card("Sol Ring")), null, "glare for a moment is not a card taken away");
  none(w), none(w), none(w);
  assert.equal(w.known, null);
  w.see(card("Sol Ring"));
  assert.ok(w.see(card("Sol Ring")));
});

test("a quick look that finds nothing is followed by a thorough one, and does not count", () => {
  const w = new Watcher();
  assert.equal(w.deep, false);
  w.see(null);
  assert.equal(w.deep, true);
  w.see(card("Fog"));
  assert.equal(w.deep, false);
  w.see(null); // a tilted card: only the thorough looks see it
  assert.ok(w.see(card("Fog")));
});

test("the first picture is a glance, the next one reads the printing", () => {
  const w = new Watcher();
  assert.equal(w.glance, true);
  w.see(card("Fog", "a", { exact: false }));
  assert.equal(w.glance, false);
  assert.equal(w.see(card("Fog", "b")).printings[0].scryfall_id, "b", "what was read wins over the glance");
  assert.equal(w.glance, true);
});

test("one wrong picture between two cards does not count", () => {
  const w = new Watcher();
  w.see(card("Sol Ring"));
  assert.ok(w.see(card("Sol Ring")));
  assert.equal(w.see(card("Fog")), null);
  assert.equal(w.see(card("Forest")), null);
  assert.equal(w.see(card("Arcane Signet")), null);
  assert.equal(w.see(card("Arcane Signet")).printings[0].name, "Arcane Signet");
});

test("an uncertain printing is given more pictures, then counts as uncertain", () => {
  const w = new Watcher();
  const vague = card("Hill Giant", "a", { exact: false });
  for (let i = 0; i < 3; i++) assert.equal(w.see(vague), null);
  assert.equal(w.see(vague).exact, false);
  const v = new Watcher();
  v.see(vague);
  v.see(vague);
  assert.equal(v.see(card("Hill Giant", "b")).printings[0].scryfall_id, "b", "the exact one wins as soon as it is read");
});

test("readings that disagree are not certain; language and foil are kept from any of them", () => {
  assert.equal(settle([card("X", "a"), card("X", "b")]).exact, false);
  const s = settle([card("X", "a", { lang: "fr" }), card("X", "a", { foil: true }), card("X", "b")]);
  assert.deepEqual([s.printings[0].scryfall_id, s.exact, s.lang, s.foil], ["a", true, "fr", true]);
});

test("the list: same printing, foil and language on one line", () => {
  const lines = [];
  addLine(lines, card("Sol Ring", "a"));
  addLine(lines, card("Fog", "b", { exact: false }));
  addLine(lines, card("Sol Ring", "a", { lang: "en" }));
  addLine(lines, card("Sol Ring", "a", { lang: "fr" }));
  assert.deepEqual(lines.map((l) => [l.printing.scryfall_id, l.lang, l.qty]), [["a", "fr", 1], ["a", null, 2], ["b", null, 1]]);
  assert.equal(lines[2].others.length, 1);
  const only = card("Foil", "f");
  only.printings[0].has_normal = false;
  assert.equal(addLine(lines, only).foil, true, "a printing that only exists in foil");
});

test("a card already in the list is not counted again by itself", () => {
  const lines = [];
  addLine(lines, card("Sol Ring", "a"));
  assert.equal(already(lines, card("Sol Ring", "a", { foil: true, lang: "fr" }))?.printing.scryfall_id, "a");
  assert.equal(already(lines, card("Sol Ring", "b")), undefined, "another printing for certain is another card");
  assert.ok(already(lines, card("Sol Ring", "b", { exact: false })), "perhaps the same one: a tap decides");
  assert.equal(already(lines, card("Fog", "c")), undefined);
});

test("the cut shows the frame with its margin, whatever the screen's shape", () => {
  const near = (a, b) => assert.ok(Math.abs(a - b) < 0.002, `${a} ${b}`);
  // An upright phone: the camera's picture is wider than the screen, its sides are hidden.
  const c = cut({ w: 1080, h: 1920 }, { w: 400, h: 850 }, { x: 60, y: 200, w: 280, h: 391 });
  [0.1, 0.08, 0.9, 0.92].forEach((v, i) => near(c.guide[i], v));
  near((c.w / c.h) * (391 / 280) * (1.19 / 1.25), 1);
  assert.ok(c.x >= 0 && c.x + c.w <= 1080);
  // A frame at the picture's edge: the margin stops there, and the guide still points at the frame.
  const e = cut({ w: 1000, h: 1000 }, { w: 500, h: 500 }, { x: 0, y: 0, w: 250, h: 349 });
  near(e.guide[0], 0);
  near(e.guide[2] * e.w, 500);
});
