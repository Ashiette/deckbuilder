// Theme (phase 13): dark / light / auto, and colours taken from the commander on screen.
// The palette (a tint hue and an accent hue) is computed in Rust from the art crop (palette.rs);
// here it becomes CSS variables on <html>. Bracket, win/loss and mana colours never follow it.
import { artPalette, deckTiles, keep, mostPlayedDecks, remember, type Palette } from "$lib/api";

export type Mode = "dark" | "light" | "auto";
/** What tabs without a deck (Collection, Lists, Build…) take their colours from. */
export type NoDeck = "last" | "most" | "chosen";

/** The design's own colours: used with dynamic colours off, or when there is no art. */
export const DEFAULT_PALETTE: Palette = { tint: 225, accent: 280, light: false };

class Theme {
  mode = $state<Mode>(remember("theme.mode", "dark"));
  dynamic = $state<boolean>(remember("theme.dynamic", true));
  noDeck = $state<NoDeck>(remember("theme.noDeck", "last"));
  /** Art crop (Scryfall id) of the commander chosen for tabs without a deck. */
  chosenArt = $state<string | null>(remember("theme.chosenArt", null));
  /** Art crop of the last deck viewed. */
  lastArt = $state<string | null>(remember("theme.lastArt", null));
  /** Art crop of the commander on screen now (a deck, Home's front panel); null elsewhere. */
  screenArt = $state<string | null>(null);
  /** The on-screen deck's accent hue chosen by hand (Deck colours), if any. */
  screenAccent = $state<number | null>(null);
  /** Art crop of the most played deck's commander (from the game log). */
  mostArt = $state<string | null>(null);
  palette = $state<Palette>(DEFAULT_PALETTE);
  systemDark = $state(true);
  get dark() {
    return this.mode === "auto" ? this.systemDark : this.mode === "dark";
  }
}
export const theme = new Theme();

/** Called by a screen showing a deck: its commander's art colours the app until the screen goes away. */
export function showCommander(art: string | null, accent: number | null = null) {
  theme.screenArt = art;
  theme.screenAccent = art ? accent : null;
  if (art) theme.lastArt = art;
}

/** A hue chosen by hand replaces the art's accent; warm hues get the lighter shade, as in the rule. */
export function withAccent(p: Palette, hue: number | null): Palette {
  if (hue === null) return p;
  return { tint: p.tint, accent: hue, light: hue >= 330 || hue <= 75 };
}

/** Looks up the most played deck's commander again (after a game is logged). */
export async function refreshMostPlayed() {
  try {
    const [most, tiles] = await Promise.all([mostPlayedDecks(), deckTiles()]);
    const art = (id: number) => tiles.find((t) => t.id === id)?.commanders[0]?.scryfall_id ?? null;
    theme.mostArt = most.map(([id]) => art(id)).find((a) => a) ?? null;
  } catch {
    theme.mostArt = null;
  }
}

const cache = new Map<string, Palette>();

/** Relative luminance (WCAG) of an HSL colour, to choose dark or white text on it. */
function luminance(h: number, s: number, l: number): number {
  s /= 100;
  l /= 100;
  const k = (n: number) => (n + h / 30) % 12;
  const a = s * Math.min(l, 1 - l);
  const f = (n: number) => l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)));
  const lin = (c: number) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  return 0.2126 * lin(f(0)) + 0.7152 * lin(f(8)) + 0.0722 * lin(f(4));
}

/** The CSS variables of a palette in dark or light mode (values agreed on the mock-ups, rounds 10–31). */
export function themeVars(p: Palette, dark: boolean): Record<string, string> {
  const t = p.tint,
    a = p.accent,
    up = p.light ? 8 : 0;
  const S = dark ? 80 : 70,
    L1 = (dark ? 66 : 44) + up,
    L2 = (dark ? 46 : 32) + up;
  const onAccent = luminance(a, S, L1) > 0.4 ? `hsl(${a}, 60%, 10%)` : "#fff";
  const common = {
    "--a1": `hsl(${a}, ${S}%, ${L1}%)`,
    "--a2": `hsl(${(a + 18) % 360}, ${S}%, ${L2}%)`,
    "--on-accent": onAccent,
  };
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
      "--glow": `hsla(${a}, ${S}%, 60%, 0.45)`,
      "--win": "#3ddc97",
      "--danger": "#ff6b74",
      "--info": "#6fb6e8",
      "--st-box": "#5aa6cf",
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
    "--glow": `hsla(${a}, ${S}%, 45%, 0.28)`,
    "--win": "hsl(152, 70%, 30%)",
    "--danger": "hsl(352, 65%, 44%)",
    "--info": "#2f7bab",
    "--st-box": "#2f7bab",
    "--st-other": "#93702a",
    "--shadow": `0 6px 18px hsla(${t}, 40%, 25%, 0.1), 0 1px 2px hsla(${t}, 40%, 25%, 0.08)`,
  };
}

/** Starts the theme: call once from the app's root component (it sets up effects). */
export function startTheme() {
  const media = window.matchMedia("(prefers-color-scheme: dark)");
  theme.systemDark = media.matches;
  media.addEventListener("change", (e) => (theme.systemDark = e.matches));

  $effect(() => keep("theme.mode", theme.mode));
  $effect(() => keep("theme.dynamic", theme.dynamic));
  $effect(() => keep("theme.noDeck", theme.noDeck));
  $effect(() => keep("theme.chosenArt", theme.chosenArt));
  $effect(() => keep("theme.lastArt", theme.lastArt));

  refreshMostPlayed();

  // Which art colours the app now. "Most played" falls back to the last deck viewed until a game is logged.
  $effect(() => {
    const fallback =
      theme.noDeck === "chosen" ? theme.chosenArt : theme.noDeck === "most" ? (theme.mostArt ?? theme.lastArt) : theme.lastArt;
    const art = !theme.dynamic ? null : (theme.screenArt ?? fallback);
    const hue = theme.screenArt ? theme.screenAccent : null;
    if (!art) {
      theme.palette = DEFAULT_PALETTE;
      return;
    }
    const known = cache.get(art);
    if (known) {
      theme.palette = withAccent(known, hue);
      return;
    }
    let current = true;
    artPalette(art)
      .then((p) => {
        cache.set(art, p);
        if (current) theme.palette = withAccent(p, hue);
      })
      .catch(() => {
        if (current) theme.palette = DEFAULT_PALETTE;
      });
    return () => (current = false);
  });

  $effect(() => {
    const root = document.documentElement;
    for (const [k, v] of Object.entries(themeVars(theme.palette, theme.dark))) root.style.setProperty(k, v);
    root.dataset.theme = theme.dark ? "dark" : "light";
    root.style.colorScheme = theme.dark ? "dark" : "light";
  });
}
