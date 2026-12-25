// The app's designs (Settings › Look and feel). A design changes colours, type, shapes and a few pieces of
// the screens; what the app does, and where things are, stays the same.
// Colours: here, as the CSS variables every screen already uses (palette.ts gives today's look, "khonsu").
// Pieces: src/lib/designs/<id>.css, for html[data-design="<id>"].
// Every design must be readable with every commander: `npm test` tries all the hues (designs.test.ts).
import type { Palette } from "$lib/api";
import { accents, contrast, fit, GOAL, hsl, themeVars, type Rgb } from "./palette.ts";

export type Design = "khonsu" | "strata";
export const DESIGNS: { id: Design; name: string }[] = [
  { id: "khonsu", name: "Khonsu" },
  { id: "strata", name: "Strata" },
];
export const isDesign = (d: unknown): d is Design => DESIGNS.some((x) => x.id === d);

type C = [h: number, s: number, l: number];
const css = ([h, s, l]: C) => `hsl(${h}, ${s}%, ${l}%)`;
const rgb = ([h, s, l]: C) => hsl(h, s, l);

/** Shapes and type of today's look; the other designs start from these. */
const SHAPE = { "--rs": "1", "--rp": "1", "--r-pill": "999px", "--font": '"Mulish Variable", Mulish, system-ui, sans-serif' };

/** Strata: solid coloured sheets, one on the other. Each hue is as deep as its text needs. */
export function strata(p: Palette, dark: boolean) {
  const t = p.tint;
  const muted: C = dark ? [t, 24, 84] : [t, 34, 25];
  const step = dark ? -1 : 1;
  // Room under the muted text for tints of the accent laid over the sheets.
  const sheet = (s: number, l: number): C => [t, s, fit(l, step, (x) => contrast(rgb(muted), hsl(t, s, x)) >= (dark ? 6.2 : 5.4))];
  const ground: C = dark ? [t, 46, 9] : [t, 34, 84];
  const low = dark ? sheet(44, 20) : sheet(48, 90);
  const high = dark ? sheet(42, 27) : sheet(44, 95);
  return { muted, ground, low, high, all: [ground, low, high].map(rgb) };
}

/** Nearest lightness at which a status colour can be read on every sheet. */
const status = (h: number, s: number, l: number, on: Rgb[], dark: boolean) => css([h, s, fit(l, dark ? 1 : -1, (x) => on.every((g) => contrast(hsl(h, s, x), g) >= GOAL))]);

function strataVars(p: Palette, dark: boolean): Record<string, string> {
  const t = p.tint;
  const { muted, ground, low, high, all } = strata(p, dark);
  // The accent only marks small things here: a pale shade of it, at ease on any sheet.
  const a = accents(p, dark, all);
  const mark: C = dark ? [a.a, 70, Math.max(a.text, 84)] : [a.a, 50, Math.min(a.text, 30)];
  const fill: C = dark ? [t, 40, 95] : [t, 48, 18];
  const st = (h: number, s: number, l: number) => status(h, s, l, all, dark);
  const green = dark ? st(152, 62, 62) : st(152, 70, 24);
  const blue = dark ? st(206, 80, 76) : st(204, 60, 34);
  const gold = dark ? st(42, 78, 68) : st(41, 60, 28);
  const red = dark ? st(8, 100, 82) : st(352, 65, 42);
  const line = dark ? "rgba(255, 255, 255, 0.13)" : "rgba(0, 0, 0, 0.13)";
  return {
    ...themeVars(p, dark),
    ...SHAPE,
    "--rp": "1.15",
    "--r-pill": "13px",
    "--font": '"Geologica Variable", Geologica, system-ui, sans-serif',
    "--bg": css(ground),
    "--bg2": css(ground),
    "--glass": css(low),
    "--glass-strong": css(high),
    "--edge": line,
    "--text": css(dark ? [t, 40, 98] : [t, 50, 9]),
    "--text-soft": css(dark ? [t, 30, 92] : [t, 40, 16]),
    "--muted": css(muted),
    "--faint": css(dark ? [t, 22, 52] : [t, 22, 58]),
    "--surface": css(low),
    "--surface-2": css(high),
    "--line": line,
    "--line-strong": dark ? "rgba(255, 255, 255, 0.26)" : "rgba(0, 0, 0, 0.26)",
    "--shadow": "none",
    "--a1": css(mark),
    "--a2": css(mark),
    "--soft-text": css(dark ? [t, 40, 98] : [t, 50, 9]),
    "--fill": css(fill),
    "--main": css(fill),
    "--accent-fill": css(fill),
    "--on-accent": css(dark ? [t, 60, 11] : [t, 40, 97]),
    "--glow": "transparent",
    "--win": green,
    "--good": green,
    "--st-here": green,
    "--info": blue,
    "--st-box": blue,
    "--warn": gold,
    "--st-other": gold,
    "--danger": red,
    // The sheet's lighter level (life totals, a sheet's edge).
    "--level": css(dark ? [t, 42, Math.min(high[2] + 5, 36)] : [t, 44, 97]),
  };
}

/** Every CSS variable of a design with this palette. */
export function designVars(design: Design, p: Palette, dark: boolean): Record<string, string> {
  if (design === "strata") return strataVars(p, dark);
  return { ...themeVars(p, dark), ...SHAPE };
}
/** The same, as a style attribute: for a part of a screen that wears another deck's colours. */
export const designStyle = (design: Design, p: Palette, dark: boolean) =>
  Object.entries(designVars(design, p, dark))
    .map(([k, v]) => `${k}:${v}`)
    .join(";");

/** Strata: the collection's groups in the colours of mana (white is a light sheet, as the card is). */
const MANA: Record<string, [tint: number, light: boolean]> = { W: [46, true], U: [206, false], B: [282, false], R: [6, false], G: [146, false], M: [41, false], C: [215, false], L: [28, false] };
export function manaStyle(design: Design, key: string, dark: boolean): string | undefined {
  if (design !== "strata") return undefined;
  const [tint, light] = MANA[/^[WUBRG]{2,}$/.test(key) ? "M" : key] ?? [];
  return tint === undefined ? undefined : designStyle(design, { tint, accent: tint, light: false }, dark && !light);
}
