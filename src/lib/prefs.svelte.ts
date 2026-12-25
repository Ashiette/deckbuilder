// Preferences from Settings, shared between screens (tabs stay open, so a change shows at once).
// Each is remembered on this device (localStorage, prefix "deckbuilder.").
import { keep, remember } from "$lib/api";

/** The pages a card's details open from; each can have its own way of showing a card. */
export type CardPage = "collection" | "decks" | "build" | "lists" | "search";
export const CARD_PAGES: [CardPage, string][] = [
  ["collection", "Collection"],
  ["decks", "Decks"],
  ["build", "Build"],
  ["lists", "Lists"],
  ["search", "Search"],
];
/** picture: the art (cropped, with the name over it) or the whole card. details: all of them (text,
 *  copies, prices, printings, rulings…) or only the picture, with "All the details" to open the rest. */
export type CardLook = { picture: "art" | "card"; details: "all" | "brief" };
const DEFAULT_LOOK: CardLook = { picture: "art", details: "all" };

// Before Settings › Cards, Build had its own choice (round 40): "picture" = whole card, brief.
const oldBuild = remember<"details" | "picture">("buildCard", "details");

class Prefs {
  #s = $state({
    rarityGlow: remember("rarityGlow", false),
    cardScope: remember<"global" | "page">("cardScope", "global"),
    cardGlobal: remember<CardLook>("cardGlobal", DEFAULT_LOOK),
    cardPages: remember<Record<CardPage, CardLook>>("cardPages", {
      collection: DEFAULT_LOOK,
      decks: DEFAULT_LOOK,
      build: oldBuild === "picture" ? { picture: "card", details: "brief" } : DEFAULT_LOOK,
      lists: DEFAULT_LOOK,
      search: DEFAULT_LOOK,
    }),
    uiScale: remember("uiScale", 1),
    motion: remember<"system" | "off">("motion", "system"),
    haptics: remember("haptics", true),
    scanSound: remember("scanSound", true),
    openOn: remember<"home" | "last">("openOn", "last"),
    startLife: remember("startLife", 40),
    keepAwake: remember("keepAwake", true),
    proxyLang: remember("proxyLang", "en"),
  });
  #set<K extends keyof Prefs["values"]>(k: K, v: Prefs["values"][K]) {
    this.#s[k] = v;
    keep(k, $state.snapshot(v));
  }
  get values() {
    return this.#s;
  }

  /** Collection: a glow around each card in its rarity's colour (round 38; off by default). */
  get rarityGlow() { return this.#s.rarityGlow; }
  set rarityGlow(v) { this.#set("rarityGlow", v); }

  /** Cards: one way for every page, or one per page. */
  get cardScope() { return this.#s.cardScope; }
  set cardScope(v) { this.#set("cardScope", v); }
  /** How a card's details open on a page. */
  card(page: CardPage): CardLook {
    return this.#s.cardScope === "global" ? this.#s.cardGlobal : (this.#s.cardPages[page] ?? DEFAULT_LOOK);
  }
  /** Changes it for that page, or for every page when they share one (Settings, and the picture
   *  button in a card, which is remembered the same way). */
  setCard(page: CardPage | "global", change: Partial<CardLook>) {
    if (page === "global" || this.#s.cardScope === "global") this.#set("cardGlobal", { ...this.#s.cardGlobal, ...change });
    else this.#set("cardPages", { ...this.#s.cardPages, [page]: { ...this.card(page), ...change } });
  }
  pageCard(page: CardPage): CardLook {
    return this.#s.cardPages[page] ?? DEFAULT_LOOK;
  }
  setPageCard(page: CardPage, change: Partial<CardLook>) {
    this.#set("cardPages", { ...this.#s.cardPages, [page]: { ...this.pageCard(page), ...change } });
  }

  /** Interface size (1 = as designed). */
  get uiScale() { return this.#s.uiScale; }
  set uiScale(v) { this.#set("uiScale", v); }
  /** Animations: as the system asks (reduced motion), or off. */
  get motion() { return this.#s.motion; }
  set motion(v) { this.#set("motion", v); }
  /** A short vibration on long presses, swipes and the life counter. */
  get haptics() { return this.#s.haptics; }
  set haptics(v) { this.#set("haptics", v); }
  /** Scan cards: a sound when a card is added, another when it was already in the list. */
  get scanSound() { return this.#s.scanSound; }
  set scanSound(v) { this.#set("scanSound", v); }
  /** The tab the app opens on: Home, or the one left last time. */
  get openOn() { return this.#s.openOn; }
  set openOn(v) { this.#set("openOn", v); }
  /** Play a game: the starting life offered first. */
  get startLife() { return this.#s.startLife; }
  set startLife(v) { this.#set("startLife", v); }
  /** Play a game: the screen stays on while the table is open. */
  get keepAwake() { return this.#s.keepAwake; }
  set keepAwake(v) { this.#set("keepAwake", v); }
  /** Proxies: the language a new proxy is printed in (when Scryfall has it). */
  get proxyLang() { return this.#s.proxyLang; }
  set proxyLang(v) { this.#set("proxyLang", v); }
}
export const prefs = new Prefs();

/** No animations: the system asks for reduced motion, or Settings › Animations is off. */
export function stillMotion(): boolean {
  return prefs.motion === "off" || (typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches);
}

/** A short vibration, unless Settings › Vibration is off. */
export function buzz(ms: number) {
  if (prefs.haptics) navigator.vibrate?.(ms);
}
