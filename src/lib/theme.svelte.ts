// Theme (phase 13): dark / light / auto, and colours taken from the commander on screen.
// The palette (a tint hue and an accent hue) is computed in Rust from the art crop (palette.rs);
// here it becomes CSS variables on <html> (palette.ts). Bracket, win/loss and mana colours never follow it.
import { artPalette, deckTiles, keep, mostPlayedDecks, remember, type Palette } from "$lib/api";
import { themeVars } from "$lib/palette";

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
