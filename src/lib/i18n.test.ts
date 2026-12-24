// @ts-nocheck: run by Node directly (npm test), outside the app's type check.
// Languages: the messages written by the Rust side are all listed in en.ts (which every other file
// follows), and each translation keeps the values the app fills in ({n}, {name}…).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { en } from "./i18n/en.ts";

const RUST = new URL("../../src-tauri/src/", import.meta.url);
const I18N = new URL("./i18n/", import.meta.url);

/** The English texts given to tr("…") and trf("…") in the Rust code. */
function used(): Set<string> {
  const out = new Set<string>();
  for (const f of readdirSync(RUST).filter((f) => f.endsWith(".rs") && f !== "i18n.rs")) {
    const code = readFileSync(new URL(f, RUST), "utf8");
    const calls = code.match(/\btrf?\(/g)?.length ?? 0;
    const texts = [...code.matchAll(/\btrf?\(\s*("(?:[^"\\]|\\.)*")/g)];
    assert.equal(texts.length, calls, `${f}: tr() and trf() take the English text itself, not a variable`);
    for (const [, s] of texts) out.add(JSON.parse(s));
  }
  return out;
}

test("en.ts lists every message of the Rust side, and nothing else", () => {
  const inCode = used();
  const listed = new Set(Object.keys(en.engine));
  assert.deepEqual([...inCode].filter((x) => !listed.has(x)), [], "used in Rust, missing from `engine` in en.ts");
  assert.deepEqual([...listed].filter((x) => !inCode.has(x)), [], "in `engine` in en.ts, no longer used in Rust");
  for (const [k, v] of Object.entries(en.engine)) assert.equal(v, k);
});

test("translated messages keep the values to fill in", async () => {
  const values = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort();
  for (const f of readdirSync(I18N).filter((f) => f.endsWith(".ts") && f !== "index.ts")) {
    const language = (await import(new URL(f, I18N).href)).default;
    assert.ok(language.language?.name && language.language?.locale, `${f}: language { name, locale }`);
    for (const [k, v] of Object.entries((language.engine ?? {}) as Record<string, string>)) assert.deepEqual(values(v), values(k), `${f}: ${k}`);
  }
});
