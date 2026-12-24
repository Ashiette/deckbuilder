// @ts-nocheck
// Every commander's colours can be read: text on the accent, accent text, selected chips and statuses.
import test from "node:test";
import assert from "node:assert/strict";
import { AA, accents, contrast, DAY_STATUS, grounds, hsl, over, themeVars } from "./palette.ts";

const every = (f) => {
  for (const dark of [true, false])
    for (let tint = 0; tint < 360; tint += 10)
      for (let accent = 0; accent < 360; accent += 5) for (const light of [false, true]) f({ tint, accent, light }, dark, `tint ${tint} accent ${accent} light ${light} dark ${dark}`);
};

test("accent text can be read on the ground, on glass and on its own tint", () => {
  every((p, dark, at) => {
    const c = accents(p, dark);
    const text = hsl(c.a, c.s, c.text);
    for (const g of grounds(p.tint, dark)) {
      assert.ok(contrast(text, g) >= AA, `text: ${at}`);
      for (const tint of [0.12, 0.24]) assert.ok(contrast(hsl(c.a, c.s, c.soft), over(text, tint, g)) >= AA, `chip: ${at}`);
    }
  });
});

test("text on filled parts can be read from one end to the other", () => {
  every((p, dark, at) => {
    const c = accents(p, dark);
    const ink = c.white ? [1, 1, 1] : hsl(c.a, 60, 10);
    const bg = grounds(p.tint, dark)[0];
    for (const k of [0, 0.25, 0.5, 0.75, 1]) {
      assert.ok(contrast(ink, over(hsl(c.a2, c.s, c.f2), k, hsl(c.a, c.s, c.f1))) >= AA, `filled ${k}: ${at}`);
      assert.ok(contrast(ink, over(over(hsl(c.a2, c.s, c.b2), k, hsl(c.a, c.s, c.b1)), 0.8, bg)) >= AA, `button ${k}: ${at}`);
    }
  });
});

test("colours that could be read already are left alone", () => {
  // The app's own purple: text and main button as drawn on the mock-ups.
  const c = accents({ tint: 225, accent: 280, light: false }, true);
  assert.deepEqual([c.text, c.b1, c.b2, c.white], [66, 66, 46, true]);
});

test("the light theme's statuses can be read on every panel", () => {
  for (const [name, c] of Object.entries(DAY_STATUS))
    for (let tint = 0; tint < 360; tint += 5) for (const g of grounds(tint, false).slice(2)) assert.ok(contrast(hsl(...c), g) >= AA, `${name} on tint ${tint}`);
  const v = themeVars({ tint: 225, accent: 280, light: false }, false);
  for (const k of ["--st-here", "--st-box", "--st-other", "--danger", "--win", "--info", "--good", "--warn"]) assert.match(v[k], /^hsl/);
});
