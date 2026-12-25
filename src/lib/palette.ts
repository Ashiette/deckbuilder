// The CSS variables of a palette, readable with every commander (WCAG AA: 4.5:1 for text).
// The hues always come from the art. The lightness agreed on the mock-ups (rounds 10-31) is kept when
// its text can be read, and moved just enough when it cannot. Pure: tested by `npm test` on every hue.
import type { Palette } from "$lib/api";

export type Rgb = [number, number, number];
/** The contrast text must reach, with a little room for the browser's rounding. */
export const AA = 4.5;
export const GOAL = 4.6;

/** An HSL colour as red, green, blue from 0 to 1. */
export function hsl(h: number, s: number, l: number): Rgb {
  s /= 100;
  l /= 100;
  const a = s * Math.min(l, 1 - l);
  const f = (n: number) => {
    const k = (n + (((h % 360) + 360) % 360) / 30) % 12;
    return l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
  };
  return [f(0), f(8), f(4)];
}
/** `top` drawn over `under` with this opacity (also what CSS color-mix does in srgb). */
export const over = (top: Rgb, opacity: number, under: Rgb) => top.map((c, i) => c * opacity + under[i] * (1 - opacity)) as Rgb;

/** Relative luminance (WCAG). */
function luminance(c: Rgb): number {
  const [r, g, b] = c.map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
export function contrast(a: Rgb, b: Rgb): number {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

/** What text can lie on: the ground's two shades, and both kinds of glass over them. */
export function grounds(tint: number, dark: boolean): Rgb[] {
  const bg = dark ? hsl(tint, 45, 5) : hsl(tint, 40, 94);
  const bg2 = dark ? hsl(tint, 50, 13) : hsl(tint, 45, 86);
  const glass = (under: Rgb) => (dark ? over(hsl(tint, 50, 22), 0.42, under) : over(hsl(tint, 70, 98), 0.78, under));
  const strong = (under: Rgb) => (dark ? over(hsl(tint, 50, 16), 0.74, under) : over(hsl(tint, 55, 93), 0.92, under));
  return [bg, bg2, glass(bg), glass(bg2), strong(bg), strong(bg2)];
}

/** The lightness nearest to `l`, going `step` by `step`, that `ok` accepts. */
export function fit(l: number, step: 1 | -1, ok: (l: number) => boolean): number {
  while (!ok(l) && l + step >= 0 && l + step <= 100) l += step;
  return l;
}

/** The accent's colours: for text and marks, for text on its own tint, and to fill with text on top. */
export function accents(p: Palette, dark: boolean, all: Rgb[] = grounds(p.tint, dark)) {
  const a = p.accent,
    a2 = (a + 18) % 360,
    up = p.light ? 8 : 0,
    s = dark ? 80 : 70,
    l1 = (dark ? 66 : 44) + up,
    l2 = (dark ? 46 : 32) + up;
  const away = dark ? 1 : -1; // away from the ground: lighter in the dark theme, darker in the light one

  const text = fit(l1, away, (l) => all.every((g) => contrast(hsl(a, s, l), g) >= GOAL));
  // Selected chips: the accent on a tint of itself (24 % at most).
  const tinted = all.map((g) => over(hsl(a, s, text), 0.24, g));
  const soft = fit(dark ? text : Math.min(text, Math.round(l1 * 0.55)), away, (l) => tinted.every((g) => contrast(hsl(a, s, l), g) >= GOAL));

  // Filled parts: white or very dark text, whichever moves the colours less. `mix`: the main button is
  // softened with 20 % of the ground.
  const bg = all[0];
  const filled = (ink: Rgb, step: 1 | -1) => {
    const ok = (h: number, mix: number) => (l: number) => contrast(ink, over(hsl(h, s, l), mix, bg)) >= GOAL;
    const l = [fit(l1, step, ok(a, 1)), fit(l2, step, ok(a2, 1)), fit(l1, step, ok(a, 0.8)), fit(l2, step, ok(a2, 0.8))];
    return { l, moved: Math.abs(l[0] - l1) + Math.abs(l[1] - l2) + Math.abs(l[2] - l1) + Math.abs(l[3] - l2) };
  };
  const white = filled([1, 1, 1], -1);
  const ink = filled(hsl(a, 60, 10), 1);
  const useWhite = white.moved <= ink.moved;
  const [f1, f2, b1, b2] = (useWhite ? white : ink).l;
  return { a, a2, s, l2, text, soft, white: useWhite, f1, f2, b1, b2 };
}

/** The accent's variables alone (for a screen that stays dark in the light theme). */
export function accentVars(p: Palette, dark: boolean): Record<string, string> {
  const c = accents(p, dark);
  return {
    "--a1": `hsl(${c.a}, ${c.s}%, ${c.text}%)`,
    "--a2": `hsl(${c.a2}, ${c.s}%, ${c.l2}%)`,
    "--soft-text": `hsl(${c.a}, ${c.s}%, ${c.soft}%)`,
    // Under text: --f1 and --f2 filled, --b1 and --b2 for the main button.
    "--f1": `hsl(${c.a}, ${c.s}%, ${c.f1}%)`,
    "--f2": `hsl(${c.a2}, ${c.s}%, ${c.f2}%)`,
    "--b1": `hsl(${c.a}, ${c.s}%, ${c.b1}%)`,
    "--b2": `hsl(${c.a2}, ${c.s}%, ${c.b2}%)`,
    // What filled parts, the main button and switches are painted with.
    "--fill": `linear-gradient(135deg, hsl(${c.a}, ${c.s}%, ${c.f1}%), hsl(${c.a2}, ${c.s}%, ${c.f2}%))`,
    "--main": `linear-gradient(135deg, color-mix(in srgb, hsl(${c.a}, ${c.s}%, ${c.b1}%) 80%, var(--bg)), color-mix(in srgb, hsl(${c.a2}, ${c.s}%, ${c.b2}%) 80%, var(--bg)))`,
    "--accent-fill": `linear-gradient(135deg, hsl(${c.a}, ${c.s}%, ${c.text}%), hsl(${c.a2}, ${c.s}%, ${c.l2}%))`,
    "--on-accent": c.white ? "#fff" : `hsl(${c.a}, 60%, 10%)`,
    "--glow": dark ? `hsla(${c.a}, ${c.s}%, 60%, 0.45)` : `hsla(${c.a}, ${c.s}%, 45%, 0.28)`,
  };
}

/** The light theme's status colours (hue, saturation, lightness), readable on every panel. */
export const DAY_STATUS = {
  green: [152, 70, 24],
  blue: [204, 60, 34],
  gold: [41, 60, 28],
  red: [352, 65, 42],
} as const;
const day = (c: keyof typeof DAY_STATUS) => `hsl(${DAY_STATUS[c][0]}, ${DAY_STATUS[c][1]}%, ${DAY_STATUS[c][2]}%)`;

/** Every CSS variable of a palette in dark or light mode. */
export function themeVars(p: Palette, dark: boolean): Record<string, string> {
  const t = p.tint;
  const common = accentVars(p, dark);
  if (dark)
    return {
      ...common,
      "--bg": `hsl(${t}, 45%, 5%)`,
      "--bg2": `hsl(${t}, 50%, 13%)`,
      "--glass": `hsla(${t}, 50%, 22%, 0.42)`,
      "--glass-strong": `hsla(${t}, 50%, 16%, 0.74)`,
      "--edge": `hsla(${t}, 60%, 78%, 0.16)`,
      "--text": `hsl(${t}, 30%, 95%)`,
      "--text-soft": `hsl(${t}, 18%, 78%)`,
      "--muted": `hsl(${t}, 14%, 62%)`,
      "--faint": `hsl(${t}, 14%, 36%)`,
      "--scrim1": `hsla(${t}, 60%, 6%, 0.55)`,
      "--scrim2": `hsla(${t}, 55%, 9%, 0.86)`,
      "--surface": `hsla(${t}, 45%, 14%, 0.72)`,
      "--surface-2": `hsla(${t}, 45%, 19%, 0.78)`,
      "--line": `hsla(${t}, 60%, 78%, 0.14)`,
      "--line-strong": `hsla(${t}, 60%, 78%, 0.24)`,
      "--win": "#3ddc97",
      "--danger": "#ff8a90",
      "--info": "#6fb6e8",
      "--good": "#4cc38a",
      "--warn": "#e0b04f",
      "--st-here": "#3ccf9a",
      "--st-box": "#6cb4db",
      "--st-other": "#c9a95e",
      "--shadow": "0 10px 30px rgba(0, 0, 0, 0.4)",
    };
  return {
    ...common,
    "--bg": `hsl(${t}, 40%, 94%)`,
    "--bg2": `hsl(${t}, 45%, 86%)`,
    "--glass": `hsla(${t}, 70%, 98%, 0.78)`,
    "--glass-strong": `hsla(${t}, 55%, 93%, 0.92)`,
    "--edge": `hsla(${t}, 45%, 35%, 0.14)`,
    "--text": `hsl(${t}, 45%, 11%)`,
    "--text-soft": `hsl(${t}, 30%, 24%)`,
    "--muted": `hsl(${t}, 18%, 36%)`,
    "--faint": `hsl(${t}, 18%, 70%)`,
    "--scrim1": `hsla(${t}, 45%, 95%, 0.66)`,
    "--scrim2": `hsla(${t}, 45%, 94%, 0.93)`,
    "--surface": `hsla(${t}, 60%, 98%, 0.85)`,
    "--surface-2": `hsla(${t}, 50%, 92%, 0.9)`,
    "--line": `hsla(${t}, 45%, 35%, 0.14)`,
    "--line-strong": `hsla(${t}, 45%, 35%, 0.26)`,
    "--win": day("green"),
    "--danger": day("red"),
    "--info": day("blue"),
    "--good": day("green"),
    "--warn": day("gold"),
    "--st-here": day("green"),
    "--st-box": day("blue"),
    "--st-other": day("gold"),
    "--shadow": `0 6px 18px hsla(${t}, 40%, 25%, 0.1), 0 1px 2px hsla(${t}, 40%, 25%, 0.08)`,
  };
}
