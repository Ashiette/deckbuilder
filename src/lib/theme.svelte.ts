// Theme (phase 13): dark / light / auto, and colours taken from the commander on screen.
// The palette (a tint hue and an accent hue) is computed in Rust from the art crop (palette.rs);
// here it becomes CSS variables on <html> (palette.ts). Bracket, win/loss and mana colours never follow it.
import { artPalette, deckTiles, keep, mostPlayedDecks, remember, type Palette } from "$lib/api";
import { designStyle, designVars, hasLight, isDesign, isKit, isOwn, lookOf, type Design } from "$lib/designs";
import { untrack } from "svelte";
import { moon } from "$lib/moon";
import { screen } from "$lib/size.svelte";

export type Mode = "dark" | "light" | "auto";
/** What tabs without a deck (Collection, Lists, Build…) take their colours from. */
export type NoDeck = "last" | "most" | "chosen";

/** The design's own colours: used with dynamic colours off, or when there is no art. */
export const DEFAULT_PALETTE: Palette = { tint: 225, accent: 280, light: false };

const savedDesign = (): Design => {
  const d = remember<unknown>("theme.design", "khonsu");
  return isDesign(d) ? d : "khonsu";
};

class Theme {
  /** The app's design (Settings › Look and feel): today's look unless another is chosen. */
  design = $state<Design>(savedDesign());
  /** The table opened from Recon: its look, whatever the design. */
  skin = $state<"recon" | null>(null);
  /** The look worn now: its stylesheet and its colours. */
  get look(): Design {
    return this.skin ?? lookOf(this.design);
  }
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
    return this.darkIn(this.design);
  }
  /** Dark in this design? (The choice is kept while a design without a light look is worn.) */
  darkIn(d: Design) {
    return !hasLight(d) || this.chosenDark;
  }
  private get chosenDark() {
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

/** Palettes of the decks in lists, filled in as they come (`deckStyle`). */
const known = $state<Record<string, Palette>>({});
const asked = new Set<string>();
/** What a deck wears wherever it is shown: its own colours in Strata (once the art's are known), in Phases
 *  its moon, as full as the deck is ready (`ready`, 0 to 1), in the kits that share as a number (`--ready`);
 *  nothing in the other designs. */
export function deckStyle(art: string | null | undefined, accent: number | null = null, ready = 1): string | undefined {
  if (theme.design === "phases") return `--moon:${moon(ready)}`;
  if (isKit(theme.look)) return `--ready:${ready}`;
  if (theme.design !== "strata" || !art) return undefined;
  if (!asked.has(art)) {
    asked.add(art);
    artPalette(art)
      .then((p) => {
        cache.set(art, p);
        known[art] = p;
      })
      .catch(() => asked.delete(art));
  }
  const p = known[art];
  // A colour chosen by hand for the deck is the colour of its sheet.
  return p && designStyle(theme.design, accent === null ? p : { tint: accent, accent, light: false }, theme.dark);
}

/** Starts the theme: call once from the app's root component (it sets up effects). */
export function startTheme() {
  const media = window.matchMedia("(prefers-color-scheme: dark)");
  theme.systemDark = media.matches;
  media.addEventListener("change", (e) => (theme.systemDark = e.matches));

  $effect(() => keep("theme.design", theme.design));
  $effect(() => keep("theme.mode", theme.mode));
  $effect(() => keep("theme.dynamic", theme.dynamic));
  $effect(() => keep("theme.noDeck", theme.noDeck));
  $effect(() => keep("theme.chosenArt", theme.chosenArt));
  $effect(() => keep("theme.lastArt", theme.lastArt));

  refreshMostPlayed();

  let first = true;
  // Which art colours the app now. "Most played" falls back to the last deck viewed until a game is logged.
  $effect(() => {
    const fallback =
      theme.noDeck === "chosen" ? theme.chosenArt : theme.noDeck === "most" ? (theme.mostArt ?? theme.lastArt) : theme.lastArt;
    const art = !theme.dynamic ? null : (theme.screenArt ?? fallback);
    const hue = theme.screenArt ? theme.screenAccent : null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    // New colours draw the whole window again. On the PC, where the mouse goes over one deck after another, the
    // app takes a deck's colours once one stays on it.
    const wear = (p: Palette) => {
      if (first || untrack(() => screen.size) !== "pc") theme.palette = p;
      else timer = setTimeout(() => (theme.palette = p), 220);
      first = false;
    };
    if (!art) {
      wear(DEFAULT_PALETTE);
      return () => clearTimeout(timer);
    }
    const known = cache.get(art);
    if (known) {
      wear(withAccent(known, hue));
      return () => clearTimeout(timer);
    }
    let current = true;
    artPalette(art)
      .then((p) => {
        cache.set(art, p);
        if (current) wear(withAccent(p, hue));
      })
      .catch(() => {
        if (current) wear(DEFAULT_PALETTE);
      });
    return () => ((current = false), clearTimeout(timer));
  });

  // Windows: the window's title bar follows the app, not the system (null: the system's, as "Auto" asks).
  if (/Windows NT/.test(navigator.userAgent) && "__TAURI_INTERNALS__" in window)
    $effect(() => {
      const bar = theme.mode === "auto" && hasLight(theme.design) ? null : theme.dark ? "dark" : "light";
      import("@tauri-apps/api/window").then((w) => w.getCurrentWindow().setTheme(bar)).catch(() => {});
    });

  $effect(() => {
    const root = document.documentElement;
    for (const [k, v] of Object.entries(designVars(theme.look, theme.palette, theme.dark))) root.style.setProperty(k, v);
    root.dataset.design = theme.look;
    if (!theme.skin && isOwn(theme.design)) root.dataset.own = theme.design;
    else delete root.dataset.own;
    root.toggleAttribute("data-kit", isKit(theme.look));
    root.dataset.theme = theme.dark ? "dark" : "light";
    root.style.colorScheme = theme.dark ? "dark" : "light";
  });
}
