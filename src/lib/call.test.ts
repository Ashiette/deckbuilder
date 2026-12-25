// @ts-nocheck: runs in Node (npm test), whose types the interface does not have.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { registerHooks } from "node:module";
import test from "node:test";
import { windowScale } from "./scale.ts";

// Tauri itself is not needed here.
registerHooks({ resolve: (s, c, next) => (s === "@tauri-apps/api/core" ? { url: "data:text/javascript,export const invoke = () => {}", shortCircuit: true } : next(s, c)) });
const { CHANGES, inOrder } = await import("./call.ts");

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

test("changes run one after the other, and what reads waits for them", async () => {
  const log: string[] = [];
  const call = inOrder(async (cmd, args) => {
    log.push(`${cmd} starts`);
    await wait(args?.ms as number);
    log.push(`${cmd} ends`);
    if (cmd === "add_proxy") throw new Error("no");
  });
  const a = call("save_live_game", { ms: 20 }), b = call("add_proxy", { ms: 5 }), c = call("home", { ms: 1 });
  await a;
  await assert.rejects(b); // its caller hears of it, the others go on
  await c;
  assert.deepEqual(log, ["save_live_game starts", "save_live_game ends", "add_proxy starts", "add_proxy ends", "home starts", "home ends"]);
});

test("reads run side by side", async () => {
  const log: string[] = [];
  const call = inOrder(async (cmd) => (log.push(cmd), await wait(5), log.push("end")));
  await Promise.all([call("home"), call("deck_tiles")]);
  assert.deepEqual(log, ["home", "deck_tiles", "end", "end"]);
});

test("every command beside the window's thread is known as a change or as only reading", () => {
  const rust = readFileSync(new URL("../../src-tauri/src/commands.rs", import.meta.url), "utf8");
  const all = [...rust.matchAll(/#\[tauri::command\(async\)\](?:\s*(?:#\[[^\]]*\]|\/\/\/[^\n]*))*\s*pub fn (\w+)/g)].map((m) => m[1]);
  assert.ok(all.length > 80);
  const reads = new Set(
    ("library_stats storage_info can_pair list_locations shared_cards collection_entries card_detail deck_list deck_tiles deck_view places " +
      "french_names french_status scan_close deck_stats card_facts backup_json deck_txt proxy_list wishlist wishlist_text commander_candidates " +
      "owned_in_identity deck_notes is_ratadrabik_deck token_card sync_settings sync_conflicts profiles games game_defaults most_played_decks " +
      "live_game find_commanders home shopping_list card_market search_all undo_offer").split(" "),
  );
  assert.deepEqual(all.filter((c) => CHANGES.has(c) === reads.has(c)), []); // a new one: add it to CHANGES (call.ts) or here
  assert.deepEqual([...CHANGES].filter((c) => !all.includes(c)), []);
});

test("the interface grows with the window, never below its size", () => {
  assert.equal(windowScale(1280, 800), 1);
  assert.equal(windowScale(1480, 860), 1);
  assert.equal(windowScale(1920, 1080), 1.25);
  assert.equal(windowScale(2560, 1600), 1.75);
  assert.equal(windowScale(2560, 700), 1); // a low window
});
