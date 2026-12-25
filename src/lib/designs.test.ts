// @ts-nocheck
// Every design can be read with every commander: its text, statuses, chips and filled parts, on all its sheets.
import test from "node:test";
import assert from "node:assert/strict";
import { AA, contrast, hsl, over, themeVars } from "./palette.ts";
import { DESIGNS, designVars } from "./designs.ts";

const parse = (v) => hsl(...v.match(/[\d.]+/g).slice(0, 3).map(Number));

test("the look of today is left as it was", () => {
  const p = { tint: 222, accent: 302, light: false };
  for (const dark of [true, false]) {
    const v = designVars("khonsu", p, dark);
    for (const [k, x] of Object.entries(themeVars(p, dark))) assert.equal(v[k], x, k);
  }
});

test("a design sets every variable the others set, so that switching leaves nothing behind", () => {
  const p = { tint: 10, accent: 40, light: false };
  const keys = (d) => Object.keys(designVars(d, p, true)).filter((k) => k !== "--level").sort();
  for (const d of DESIGNS) assert.deepEqual(keys(d.id), keys("khonsu"), d.id);
});

for (const { id } of DESIGNS.filter((d) => d.id !== "khonsu"))
  test(`${id}: every text can be read on every sheet, with every commander`, () => {
    for (const dark of [true, false])
      for (let tint = 0; tint < 360; tint += 5)
        for (let accent = 0; accent < 360; accent += 15) {
          const v = designVars(id, { tint, accent, light: accent < 75 }, dark), at = `tint ${tint} accent ${accent} dark ${dark}`;
          const sheets = ["--bg", "--bg2", "--glass", "--glass-strong"].map((k) => parse(v[k]));
          for (const k of ["--text", "--text-soft", "--muted", "--a1", "--win", "--good", "--danger", "--info", "--warn", "--st-here", "--st-box", "--st-other"])
            for (const g of sheets) assert.ok(contrast(parse(v[k]), g) >= AA, `${k}: ${at}`);
          for (const g of sheets) assert.ok(contrast(parse(v["--soft-text"]), over(parse(v["--a1"]), 0.24, g)) >= AA, `chip: ${at}`);
          for (const k of ["--fill", "--main", "--accent-fill"]) assert.ok(contrast(parse(v["--on-accent"]), parse(v[k])) >= AA, `${k}: ${at}`);
          // Icons without a border must show on their sheet; filled parts too.
          for (const g of sheets) assert.ok(contrast(parse(v["--fill"]), g) >= 3, `fill on sheet: ${at}`);
        }
  });
