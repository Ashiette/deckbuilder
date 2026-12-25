// @ts-nocheck
import test from "node:test";
import assert from "node:assert/strict";
import { addLine, already, cut, settle, Watcher } from "./scan.ts";

const card = (name, id = name, more = {}) => ({
  printings: [{ scryfall_id: id, name, has_normal: true, has_foil: true }, { scryfall_id: id + "-other", name, has_normal: true, has_foil: true }],
  exact: true, lang: null, foil: null, difference: 50, read: [], ...more,
});

const at = (x, y, found, more = {}) => ({ corners: [[x, y], [x + 0.2, y], [x + 0.2, y + 0.3], [x, y + 0.3]], sure: 0.9, shows: 1, found, ...more });
const names = (marks) => marks.map((m) => m.found.printings[0].name);

test("a card counts once, after two pictures that agree", () => {
  const w = new Watcher();
  const sol = () => [at(0.1, 0.1, card("Sol Ring"))];
  assert.deepEqual(w.see(sol()), []);
  assert.equal(w.marks[0].state, "reading");
  assert.deepEqual(names(w.see(sol())), ["Sol Ring"]);
  for (let i = 0; i < 10; i++) assert.deepEqual(w.see(sol()), [], "still under the camera");
  assert.equal(w.marks[0].state, "counted");
  assert.deepEqual(w.known, ["Sol Ring"]);
});

test("several cards at once are followed apart, also while the camera moves", () => {
  const w = new Watcher();
  w.see([at(0.1, 0.1, card("Fog")), at(0.4, 0.1, card("Opt"))]);
  assert.deepEqual(names(w.see([at(0.6, 0.3, card("Opt")), at(0.3, 0.3, card("Fog"))])).sort(), ["Fog", "Opt"]);
  assert.deepEqual(names(w.see([at(0.6, 0.3, card("Opt")), at(0.3, 0.3, card("Fog")), at(0.1, 0.6, card("Duress"))])), []);
  assert.deepEqual(names(w.see([at(0.1, 0.6, card("Duress")), at(0.3, 0.3, card("Fog"))])), ["Duress"]);
});

test("a card seen but not recognised is outlined and never counts", () => {
  const w = new Watcher();
  for (let i = 0; i < 6; i++) assert.deepEqual(w.see([at(0.1, 0.1, null)]), []);
  assert.deepEqual(w.marks.map((m) => m.state), ["seen"]);
  assert.deepEqual(w.see([]), []);
  assert.deepEqual(w.marks, []);
});

test("glare for a moment is not another card, a card taken away may come back", () => {
  const w = new Watcher();
  const opt = () => [at(0.1, 0.1, card("Opt"))];
  w.see(opt()), w.see(opt());
  w.see([at(0.1, 0.1, null)]);
  assert.equal(w.marks[0].state, "counted", "same place: the same card");
  for (let i = 0; i < 4; i++) w.see([]);
  assert.deepEqual(w.known, ["Opt"]);
  w.see([]);
  assert.deepEqual(w.known, []);
  w.see(opt());
  assert.deepEqual(names(w.see(opt())), ["Opt"], "the list then says it is there already");
});

test("two copies side by side are two marks; the list decides", () => {
  const w = new Watcher();
  const both = () => [at(0.1, 0.1, card("Opt", "a")), at(0.6, 0.1, card("Opt", "b"))];
  w.see(both());
  const counted = w.see(both());
  assert.deepEqual(counted.map((m) => m.found.printings[0].scryfall_id), ["a", "b"], "two printings stay apart");
  assert.equal(new Set(counted.map((m) => m.key)).size, 2);
});

test("one wrong picture between two cards does not count", () => {
  const w = new Watcher();
  w.see([at(0.1, 0.1, card("Fog"))]), w.see([at(0.1, 0.1, card("Fog"))]);
  assert.deepEqual(w.see([at(0.1, 0.1, card("Wrong"))]), []);
  assert.deepEqual(w.see([at(0.1, 0.1, card("Opt"))]), []);
  assert.deepEqual(w.see([at(0.1, 0.1, card("Opt"))]).length, 1);
});

test("an uncertain printing is given more pictures, and waits while another card is read", () => {
  const w = new Watcher();
  const doubt = { exact: false, read: ["blur"] };
  for (let i = 0; i < 3; i++) assert.deepEqual(w.see([at(0.1, 0.1, card("Forest", "a", doubt))]), []);
  assert.equal(w.see([at(0.1, 0.1, card("Forest", "a", doubt))])[0].found.exact, false);

  const v = new Watcher();
  const turn = (own, other) => v.see([at(0.1, 0.1, card("Forest", "a", { exact: false, read: own })), at(0.6, 0.1, card("Swamp", "b", { exact: false, read: other }))]);
  for (let i = 0; i < 3; i++) assert.deepEqual(turn([], ["blur"]), []);
  assert.deepEqual(names(turn([], ["blur"])), ["Swamp"], "the other one was not read yet: it waits");
  assert.equal(v.marks.find((m) => m.found.printings[0].name === "Forest").state, "reading");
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

test("the cut is what the screen shows of the camera's picture", () => {
  assert.deepEqual(cut({ w: 1080, h: 1920 }, { w: 360, h: 640 }), { x: 0, y: 0, w: 1080, h: 1920 });
  assert.deepEqual(cut({ w: 1080, h: 1920 }, { w: 360, h: 400 }), { x: 0, y: 360, w: 1080, h: 1200 });
  assert.deepEqual(cut({ w: 1920, h: 1080 }, { w: 400, h: 400 }), { x: 420, y: 0, w: 1080, h: 1080 });
});

test("the sound of added cards goes up, and stays short with many cards", async () => {
  const { addedNotes, AGAIN } = await import("./sound.ts");
  const one = addedNotes(1);
  assert.equal(one.length, 2);
  assert.ok(one[1].hz > one[0].hz && AGAIN[0].hz < one[0].hz);
  assert.deepEqual(addedNotes(9), addedNotes(4));
  assert.ok(Math.max(...addedNotes(9).map((n) => n.at + n.long)) < 1);
});
