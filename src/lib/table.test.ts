// @ts-nocheck: run by Node directly (npm test), outside the app's type check.
// Rules of Play a game. Run with `npm test` (Node's own test runner, no extra package).
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  addCast,
  addCounter,
  addDamage,
  addLife,
  alive,
  facingRows,
  lostBecause,
  newTable,
  nextTurn,
  outcome,
  restart,
  setClock,
  setHolder,
  tax,
  undo,
  worstDamage,
  damageTaken,
  opposingCommanders,
  UNNAMED,
  isActive,
  rollPlanar,
  roleOf,
  teammates,
  teamsChosen,
  teamsValid,
  type Seat,
} from "./table.ts";

const seat = (name: string, cmds: string[] = [], me = false): Seat => ({
  profile: null,
  name,
  me,
  deckId: null,
  commanders: cmds.map((c) => ({ oracle_id: c, name: c, scryfall_id: null })),
});
const four = () => newTable([seat("Warren", ["rata"], true), seat("Léo", ["atraxa"]), seat("Camille", ["thrasios", "tymna"]), seat("Hugo", ["elesh"])], 40, 0, 0);

test("commander damage also takes life, and 21 from one commander loses", () => {
  let t = four();
  t = addDamage(t, 3, 0, "rata", 18);
  assert.equal(t.players[3].life, 22);
  assert.equal(lostBecause(t, 3), null);
  t = addDamage(t, 3, 0, "rata", 3);
  assert.equal(lostBecause(t, 3), "21 damage from rata");
  assert.deepEqual(worstDamage(t, 3), { n: 21, from: "rata" });
});

test("partners count separately", () => {
  let t = four();
  t = addDamage(t, 0, 2, "thrasios", 12);
  t = addDamage(t, 0, 2, "tymna", 12);
  assert.equal(lostBecause(t, 0), null, "24 in all, but 12 from each");
  assert.equal(t.players[0].life, 16);
});

test("damage never goes below zero, and taking it back gives the life back", () => {
  let t = four();
  t = addDamage(t, 1, 0, "rata", 2);
  t = addDamage(t, 1, 0, "rata", -5);
  assert.equal(t.players[1].damage["0:rata"], 0);
  assert.equal(t.players[1].life, 40);
});

test("0 life and 10 poison lose", () => {
  let t = four();
  t = addLife(t, 1, -40);
  assert.equal(lostBecause(t, 1), "0 life");
  t = addCounter(t, 2, "poison", 10);
  assert.equal(lostBecause(t, 2), "10 poison counters");
  assert.deepEqual(alive(t), [0, 3]);
  t = addCounter(t, 2, "poison", -20);
  assert.equal(t.players[2].counters.poison, 0, "never below 0");
});

test("undo goes back one change at a time", () => {
  let t = four();
  t = addLife(t, 0, -3);
  t = addCounter(t, 0, "energy", 2);
  assert.equal(t.undo.at(-1)?.label, "Warren: +2 energy");
  t = undo(t);
  assert.equal(t.players[0].counters.energy, 0);
  assert.equal(t.players[0].life, 37);
  t = undo(t);
  assert.equal(t.players[0].life, 40);
  assert.equal(undo(t), t, "nothing left to undo");
});

test("turns skip players who lost, and a round ends back at the first player", () => {
  let t = four();
  t = addLife(t, 1, -40);
  t = nextTurn(t);
  assert.equal(t.active, 2, "Léo is out");
  t = nextTurn(t);
  t = nextTurn(t);
  assert.equal(t.active, 0);
  assert.equal(t.turn, 2);
});

test("tax, monarch, other counters, restart", () => {
  let t = four();
  t = addCast(t, 2, "thrasios", 2);
  t = addCast(t, 2, "tymna", 1);
  assert.equal(tax(t.players[2]), 6);
  t = setHolder(t, "monarch", 1);
  assert.equal(t.monarch, 1);
  t = setHolder(t, "monarch", 1);
  assert.equal(t.monarch, null);
  t = addCounter(t, 0, "Shield", 1, true);
  assert.equal(t.players[0].counters.other.Shield, 1);
  t = restart(t, 5);
  assert.equal(t.players[2].casts.thrasios, undefined);
  assert.equal(t.undo.length, 0);
});

test("outcome for the log", () => {
  let t = four();
  assert.deepEqual(outcome(t), { result: null, winner: null, winners: [] });
  t = addLife(t, 0, -40);
  assert.deepEqual(outcome(t), { result: "loss", winner: null, winners: [] });
  t = addLife(t, 1, -40);
  t = addLife(t, 2, -40);
  assert.deepEqual(outcome(t), { result: "loss", winner: 3, winners: [3] });
  let u = four();
  for (const s of [1, 2, 3]) u = addLife(u, s, -40);
  assert.deepEqual(outcome(u), { result: "win", winner: null, winners: [0] });
});

test("seats around the phone, clockwise", () => {
  assert.deepEqual(facingRows(2), { top: [1], bottom: [0] });
  assert.deepEqual(facingRows(3), { top: [1], bottom: [0, 2] });
  assert.deepEqual(facingRows(4), { top: [1, 2], bottom: [0, 3] });
  assert.deepEqual(facingRows(5), { top: [1, 2], bottom: [0, 4, 3] });
  assert.deepEqual(facingRows(6), { top: [1, 2, 3], bottom: [0, 5, 4] });
});

test("a quick game without commanders still counts commander damage, per player", () => {
  let t = newTable([seat("Warren", [], true), seat("Player 2"), seat("Player 3")], 40, 0, 0);
  assert.deepEqual(
    opposingCommanders(t, 0).map((o) => [o.seat, o.commander.name]),
    [[1, "Player 2's commander"], [2, "Player 3's commander"]],
  );
  t = addDamage(t, 0, 1, UNNAMED, 6);
  t = addDamage(t, 0, 2, UNNAMED, 9);
  assert.deepEqual(damageTaken(t, 0).map((d) => [d.seat, d.n]), [[2, 9], [1, 6]]);
  t = addDamage(t, 0, 1, UNNAMED, 15);
  assert.equal(lostBecause(t, 0), "21 damage from Player 2's commander");
});

test("game log: taps in a row merge, other counters and later taps do not", () => {
  let now = 1_000_000;
  setClock(() => now);
  let t = newTable([seat("Me", [], true), seat("Laura")], 40, 0);
  t = addLife(t, 1, -1);
  now += 500;
  t = addLife(t, 1, -1);
  now += 500;
  t = addLife(t, 1, -1);
  assert.equal(t.log.length, 1);
  assert.equal(t.log[0].text, "Laura: -3 life");
  assert.deepEqual(t.log[0].life, [{ seat: 1, from: 40, to: 37 }]);
  // Another player: a new entry.
  t = addLife(t, 0, 2);
  assert.equal(t.log.length, 2);
  // Back to Laura after more than a few seconds: a new entry too.
  now += 10_000;
  t = addLife(t, 1, -2);
  assert.equal(t.log.length, 3);
  assert.deepEqual(t.log[2].life, [{ seat: 1, from: 37, to: 35 }]);
  // +1 then -1 at once cancels out: no entry left.
  now += 10_000;
  t = addLife(t, 0, 1);
  t = addLife(t, 0, -1);
  assert.equal(t.log.length, 3);
  setClock(() => Date.now());
});

test("game log: undo adds an entry and leaves the log out of undo states", () => {
  let t = newTable([seat("Me", [], true), seat("Laura")], 40, 0);
  t = addLife(t, 1, -5);
  t = undo(t);
  assert.equal(t.players[1].life, 40);
  assert.equal(t.log.length, 2);
  assert.equal(t.log[1].undone, true);
  assert.equal(t.log[1].text, "Undone: Laura: -5 life");
  assert.deepEqual(t.log[1].life, [{ seat: 1, from: 35, to: 40 }]);
  assert.ok(!t.undo.some((u) => u.state.includes('"log"')));
});

test("game log: commander damage shows the life lost, a new turn is marked", () => {
  let t = newTable([seat("Me", ["Ratadrabik"], true), seat("Laura", ["Teysa"])], 40, 0);
  const teysa = t.seats[1].commanders[0].oracle_id;
  t = addDamage(t, 0, 1, teysa, 4);
  assert.match(t.log[0].text, /Me: \+4 commander damage from Teysa/);
  assert.deepEqual(t.log[0].life, [{ seat: 0, from: 40, to: 36 }]);
  t = nextTurn(t);
  assert.equal(t.log[1].turnStart, true);
});

// ---------- Modes ----------

const players = (n: number, cmds = true) =>
  Array.from({ length: n }, (_, i) => seat(["Warren", "Léo", "Camille", "Hugo", "Inès", "Jules"][i], cmds ? [`c${i}`] : [], i === 0));

test("Two-Headed Giant: shared life and poison, team turns, a teammate's loss is the team's", () => {
  let t = newTable(players(4), 60, 1, 0, "2hg");
  assert.deepEqual(t.team, [0, 0, 1, 1]);
  assert.equal(t.first, 0, "the team's first seat starts");
  t = addLife(t, 1, -5);
  assert.deepEqual(t.players.map((p) => p.life), [55, 55, 60, 60]);
  t = addCounter(t, 2, "poison", 3);
  assert.equal(t.players[3].counters.poison, 3);
  // Commander damage: counted on the player hit, life off the team.
  t = addDamage(t, 3, 0, "c0", 4);
  assert.equal(t.players[3].damage["0:c0"], 4);
  assert.equal(t.players[2].damage["0:c0"], undefined);
  assert.deepEqual([t.players[2].life, t.players[3].life], [56, 56]);
  assert.ok(isActive(t, 0) && isActive(t, 1) && !isActive(t, 2));
  t = nextTurn(t);
  assert.equal(t.active, 2);
  assert.ok(isActive(t, 3));
  t = nextTurn(t);
  assert.equal(t.active, 0);
  assert.equal(t.turn, 2);
  // Teammates' commanders don't count as opposing.
  assert.deepEqual(opposingCommanders(t, 0).map((x) => x.seat), [2, 3]);
  // 15 poison loses (not 10); 21 from one commander to one player and the team loses.
  t = addCounter(t, 2, "poison", 7);
  assert.equal(lostBecause(t, 2), null);
  t = addDamage(t, 2, 1, "c1", 21);
  assert.match(lostBecause(t, 2), /21 damage/);
  assert.match(lostBecause(t, 3), /^team: /);
  assert.deepEqual(outcome(t), { result: "win", winner: 1, winners: [0, 1] });
});

test("Teams: seated A B A B, a team wins when every opponent is out", () => {
  let t = newTable(players(4), 40, 0, 0, "teams");
  assert.deepEqual(t.team, [0, 1, 0, 1]);
  t = addLife(t, 0, -40);
  assert.equal(outcome(t).result, null, "my teammate is still in");
  t = addLife(t, 1, -40);
  t = addLife(t, 3, -40);
  assert.deepEqual(outcome(t), { result: "win", winner: 2, winners: [0, 2] });
  assert.equal(roleOf(t, 3), "Team B");
});

test("Chosen teams: kept when valid (and on restart), else the seats decide", () => {
  // Two-Headed Giant with teammates across the table: A B A B.
  let t = newTable(players(4), 60, 3, 0, "2hg", [0, 1, 0, 1]);
  assert.deepEqual(t.team, [0, 1, 0, 1]);
  assert.equal(t.first, 1, "seat 4's team starts from its first seat");
  assert.deepEqual(teammates(t, 0), [0, 2]);
  t = addLife(t, 2, -5);
  assert.deepEqual(t.players.map((p) => p.life), [55, 60, 55, 60]);
  t = nextTurn(t);
  assert.equal(t.active, 0, "seats 1 and 3 play together");
  t = nextTurn(t);
  assert.equal(t.active, 1);
  assert.deepEqual(restart(t, 5).team, [0, 1, 0, 1]);
  // Teams: A A B B instead of A B A B.
  assert.deepEqual(newTable(players(4), 40, 0, 0, "teams", [0, 0, 1, 1]).team, [0, 0, 1, 1]);
  // Uneven, or in a mode where the seats decide: the default.
  assert.deepEqual(newTable(players(4), 40, 0, 0, "teams", [0, 0, 0, 1]).team, [0, 1, 0, 1]);
  assert.deepEqual(newTable(players(6), 40, 0, 0, "emperor", [0, 1, 0, 1, 0, 1]).team, [0, 0, 0, 1, 1, 1]);
  assert.ok(teamsChosen("2hg") && teamsChosen("teams") && !teamsChosen("emperor") && !teamsChosen("archenemy"));
  assert.ok(teamsValid([1, 0, 0, 1]) && !teamsValid([0, 0, 0, 1]) && !teamsValid([]));
});

test("Emperor: the team falls with its emperor", () => {
  let t = newTable(players(6), 40, 0, 0, "emperor");
  assert.equal(roleOf(t, 1), "Emperor · Team A");
  assert.equal(roleOf(t, 3), "General · Team B");
  t = addLife(t, 3, -40);
  assert.equal(outcome(t).result, null);
  t = addLife(t, 4, -40);
  assert.equal(lostBecause(t, 5), "their emperor lost");
  assert.deepEqual(outcome(t).winners, [0, 1, 2]);
});

test("Star: you win when both players across the table are out", () => {
  let t = newTable(players(5), 40, 0, 0, "star");
  // Warren's enemies are Camille (2) and Hugo (3).
  t = addLife(t, 2, -40);
  assert.equal(outcome(t).result, null);
  t = addLife(t, 3, -40);
  const o = outcome(t);
  assert.equal(o.result, "win");
  assert.ok(o.winners.includes(0));
});

test("Archenemy: seat 1 against the rest, and starts", () => {
  let t = newTable(players(4), 40, 2, 0, "archenemy");
  assert.equal(t.first, 0);
  assert.equal(roleOf(t, 0), "Archenemy");
  t = addLife(t, 0, -40);
  assert.deepEqual(outcome(t), { result: "loss", winner: 1, winners: [1, 2, 3] });
});

test("Free-for-all is unchanged, and an old saved game (no mode) still works", () => {
  let t = four();
  assert.equal(t.mode, undefined);
  t = addLife(t, 1, -40);
  t = addLife(t, 2, -40);
  t = addLife(t, 3, -40);
  assert.deepEqual(outcome(t), { result: "win", winner: null, winners: [0] });
});

test("Planar die: each roll after the first in a turn costs one more", () => {
  let t = rollPlanar(four(), 0);
  assert.equal(t.lastRoll, "Planar die → Planeswalk");
  t = rollPlanar(t, 4);
  assert.equal(t.lastRoll, "Planar die → blank (cost 1)");
  t = nextTurn(t);
  t = rollPlanar(t, 1);
  assert.equal(t.lastRoll, "Planar die → Chaos");
});
