// The app's designs (Settings › Look and feel). A design changes colours, type, shapes and a few pieces of
// the screens; what the app does, and where things are, stays the same.
// Colours: here, as the CSS variables every screen already uses (palette.ts gives today's look, "khonsu").
// Pieces: src/lib/designs/<id>.css, for html[data-design="<id>"].
// Every design must be readable with every commander: `npm test` tries all the hues (designs.test.ts).
import type { Palette } from "$lib/api";
import { accents, contrast, fit, GOAL, hsl, themeVars, type Rgb } from "./palette.ts";

export type Design = "khonsu" | "strata" | "phases" | "current" | "confluence" | "material";
export const DESIGNS: { id: Design; name: string }[] = [
  { id: "khonsu", name: "Khonsu" },
  { id: "strata", name: "Strata" },
  { id: "phases", name: "Phases" },
  { id: "current", name: "Current" },
  { id: "confluence", name: "Confluence" },
  { id: "material", name: "Material" },
];
export const isDesign = (d: unknown): d is Design => DESIGNS.some((x) => x.id === d);

type C = [h: number, s: number, l: number];
const css = ([h, s, l]: C) => `hsl(${h}, ${s}%, ${l}%)`;
const rgb = ([h, s, l]: C) => hsl(h, s, l);

/** Shapes and type of today's look; the other designs start from these. */
const SHAPE = { "--rs": "1", "--rp": "1", "--r-pill": "999px", "--font": '"Mulish Variable", Mulish, system-ui, sans-serif' };

/** Nearest lightness at which a colour can be read on every ground. */
const readable = (h: number, s: number, l: number, on: Rgb[], dark: boolean) => css([h, s, fit(l, dark ? 1 : -1, (x) => on.every((g) => contrast(hsl(h, s, x), g) >= GOAL))]);

type Solid = {
  muted: C;
  /** The page; `light`: the lighter part of it, when it has one; `low`, `high`: what lies on it, solid. */
  ground: C;
  light?: C;
  low: C;
  high: C;
  text: C;
  soft: C;
  faint: C;
  /** Filled parts (main button, what is chosen) and the text on them. */
  fill: C;
  on: C;
  line: string;
  strong: string;
  more: Record<string, string>;
};
/** The variables of a design without glass: solid grounds, one fill, the accent only as a pale mark. */
function solid(p: Palette, dark: boolean, d: Solid): Record<string, string> {
  const all = [d.ground, d.low, d.high, ...(d.light ? [d.light] : [])].map(rgb);
  // The accent only marks small things here: a pale shade of it, at ease on any ground.
  const a = accents(p, dark, all);
  const mark: C = dark ? [a.a, 70, Math.max(a.text, 84)] : [a.a, 50, Math.min(a.text, 30)];
  const st = (h: number, s: number, l: number) => readable(h, s, l, all, dark);
  const green = dark ? st(152, 62, 62) : st(152, 70, 24);
  const blue = dark ? st(206, 80, 76) : st(204, 60, 34);
  const gold = dark ? st(42, 78, 68) : st(41, 60, 28);
  const red = dark ? st(8, 100, 82) : st(352, 65, 42);
  return {
    ...themeVars(p, dark),
    ...SHAPE,
    "--bg": css(d.ground),
    "--bg2": css(d.light ?? d.ground),
    "--glass": css(d.low),
    "--glass-strong": css(d.high),
    "--edge": d.line,
    "--text": css(d.text),
    "--text-soft": css(d.soft),
    "--muted": css(d.muted),
    "--faint": css(d.faint),
    "--surface": css(d.low),
    "--surface-2": css(d.high),
    "--line": d.line,
    "--line-strong": d.strong,
    "--shadow": "none",
    "--a1": css(mark),
    "--a2": css(mark),
    "--soft-text": css(d.text),
    "--fill": css(d.fill),
    "--main": css(d.fill),
    "--accent-fill": css(d.fill),
    "--on-accent": css(d.on),
    "--glow": "transparent",
    "--win": green,
    "--good": green,
    "--st-here": green,
    "--info": blue,
    "--st-box": blue,
    "--warn": gold,
    "--st-other": gold,
    "--danger": red,
    ...d.more,
  };
}
const veil = (dark: boolean, opacity: number) => (dark ? `rgba(255, 255, 255, ${opacity})` : `rgba(0, 0, 0, ${opacity})`);

/** Strata: solid coloured sheets, one on the other. Each hue is as deep as its text needs. */
function strata(p: Palette, dark: boolean) {
  const t = p.tint;
  const muted: C = dark ? [t, 24, 84] : [t, 34, 25];
  const step = dark ? -1 : 1;
  // Room under the muted text for tints of the accent laid over the sheets.
  const sheet = (s: number, l: number): C => [t, s, fit(l, step, (x) => contrast(rgb(muted), hsl(t, s, x)) >= (dark ? 6.2 : 5.4))];
  const low = dark ? sheet(44, 20) : sheet(48, 90);
  const high = dark ? sheet(42, 27) : sheet(44, 95);
  return solid(p, dark, {
    muted,
    ground: dark ? [t, 46, 9] : [t, 34, 84],
    low,
    high,
    text: dark ? [t, 40, 98] : [t, 50, 9],
    soft: dark ? [t, 30, 92] : [t, 40, 16],
    faint: dark ? [t, 22, 52] : [t, 22, 58],
    fill: dark ? [t, 40, 95] : [t, 48, 18],
    on: dark ? [t, 60, 11] : [t, 40, 97],
    line: veil(dark, 0.13),
    strong: veil(dark, 0.26),
    more: {
      "--rp": "1.15",
      "--r-pill": "13px",
      "--font": '"Geologica Variable", Geologica, system-ui, sans-serif',
      // The sheet's lighter level (life totals, a sheet's edge).
      "--level": css(dark ? [t, 42, Math.min(high[2] + 5, 36)] : [t, 44, 97]),
    },
  });
}

/** Phases: one night sky (by day, a pale one) with the moon's light in a corner; the moon is what is chosen. */
function phases(p: Palette, dark: boolean) {
  const t = p.tint;
  const muted: C = dark ? [t, 32, 83] : [t, 34, 27];
  const sky = (s: number, l: number): C => [t, s, fit(l, dark ? -1 : 1, (x) => contrast(rgb(muted), hsl(t, s, x)) >= (dark ? 6.6 : 5.6))];
  return solid(p, dark, {
    muted,
    ground: dark ? sky(44, 14) : sky(42, 89),
    light: dark ? sky(38, 33) : sky(70, 97),
    low: dark ? sky(42, 19) : sky(50, 93),
    high: dark ? sky(38, 27) : sky(55, 97),
    text: dark ? [t, 50, 97] : [t, 50, 12],
    soft: dark ? [t, 34, 90] : [t, 40, 18],
    faint: dark ? [t, 24, 56] : [t, 24, 56],
    fill: dark ? [t, 38, 94] : [t, 48, 20],
    on: dark ? [t, 45, 16] : [t, 50, 97],
    line: veil(dark, 0.14),
    strong: veil(dark, 0.28),
    more: { "--rp": "1.1", "--font": '"Kumbh Sans Variable", "Kumbh Sans", system-ui, sans-serif' },
  });
}

/** Current: ink on paper (or the other way round), whatever the deck: only the art and the statuses have colour. */
function current(p: Palette, dark: boolean) {
  const ink: C = dark ? [220, 14, 96] : [220, 20, 6];
  const paper: C = dark ? [220, 14, 6] : [220, 16, 94];
  return solid(p, dark, {
    muted: dark ? [220, 9, 72] : [220, 10, 33],
    ground: paper,
    low: dark ? [220, 12, 10] : [220, 24, 98],
    high: dark ? [220, 10, 16] : [220, 16, 89],
    text: ink,
    soft: dark ? [220, 10, 86] : [220, 14, 16],
    faint: dark ? [220, 6, 48] : [220, 6, 55],
    fill: ink,
    on: paper,
    line: veil(dark, 0.18),
    strong: css(ink),
    more: { "--a1": css(ink), "--a2": css(ink), "--rs": "0.3", "--rp": "0.2", "--r-pill": "4px", "--font": '"Hanken Grotesk Variable", "Hanken Grotesk", system-ui, sans-serif' },
  });
}

/** Confluence: rose, indigo and lime, whatever the deck. */
function confluence(p: Palette, dark: boolean) {
  const ink: C = [234, 58, 26], lime: C = [71, 79, 65];
  const text: C = dark ? [345, 60, 96] : ink;
  return solid(p, dark, {
    muted: dark ? [234, 48, 83] : [234, 34, 38],
    ground: dark ? [234, 58, 17] : [345, 56, 93],
    low: dark ? [234, 48, 25] : [348, 100, 99],
    high: dark ? [234, 42, 32] : [345, 62, 95],
    text,
    soft: dark ? [345, 40, 91] : [234, 50, 30],
    faint: dark ? [234, 30, 60] : [234, 22, 60],
    fill: dark ? lime : ink,
    on: dark ? ink : [348, 100, 99],
    line: dark ? "rgba(255, 255, 255, 0.1)" : "rgba(28, 36, 104, 0.1)",
    strong: dark ? "rgba(255, 255, 255, 0.24)" : "rgba(28, 36, 104, 0.24)",
    more: { "--a1": css(dark ? lime : ink), "--a2": css(dark ? lime : ink), "--rs": "1.5", "--rp": "1.35", "--font": '"Figtree Variable", Figtree, system-ui, sans-serif' },
  });
}

/** Material 3: tonal colours made from the commander's art, surfaces by level, the primary only for main actions. */
function material(p: Palette, dark: boolean) {
  const a = p.accent, t = p.tint;
  return solid(p, dark, {
    muted: dark ? [t, 14, 79] : [t, 16, 27],
    ground: dark ? [t, 18, 8] : [t, 60, 98],
    low: dark ? [t, 16, 13] : [t, 42, 94.5],
    high: dark ? [t, 14, 20] : [t, 34, 90],
    text: dark ? [t, 22, 92] : [t, 20, 11],
    soft: dark ? [t, 18, 86] : [t, 18, 18],
    faint: dark ? [t, 10, 58] : [t, 10, 50],
    fill: dark ? [a, 72, Math.max(80, accents(p, dark).text)] : [a, 48, 30],
    on: dark ? [a, 70, 14] : [a, 60, 98],
    line: dark ? "rgba(255, 255, 255, 0.14)" : "rgba(0, 0, 0, 0.14)",
    strong: dark ? "rgba(255, 255, 255, 0.4)" : "rgba(0, 0, 0, 0.42)",
    more: { "--rs": "1", "--rp": "1", "--font": '"Roboto Flex Variable", "Roboto Flex", Roboto, system-ui, sans-serif' },
  });
}

/** Every CSS variable of a design with this palette. */
export function designVars(design: Design, p: Palette, dark: boolean): Record<string, string> {
  if (design === "strata") return strata(p, dark);
  if (design === "phases") return phases(p, dark);
  if (design === "current") return current(p, dark);
  if (design === "confluence") return confluence(p, dark);
  if (design === "material") return material(p, dark);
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
