// The designs that are more than a look (rounds 44 and 45): each brings its own navigation, Home, Decks, deck,
// Collection and life totals, as components in own/<id>/. They take the place of the usual parts
// of those screens; everything around them (search, filters, sheets, the plain lists) is the app's, and so are
// the other screens and the larger layouts, which wear the design's colours and shapes (designs/<id>.css).
import type { Component, Snippet } from "svelte";
import type { CollectionEntry, DeckView, GameResult, HomeDeck, SlotView } from "$lib/api";
import type { OwnDesign } from "$lib/designs";
import type { Divider } from "$lib/grouping";
import type { Spot } from "./tools";

export type NavProps = {
  tabs: readonly { id: string; label: string; icon: Component<{ size?: number }> }[];
  /** Where the pages are, with a fraction while a finger moves them; past the last tab in Settings. */
  at: number;
  /** A finger moves them: follow it at once. */
  dragging: boolean;
  go: (id: string) => void;
  /** Every page at once (Construct). */
  whole: boolean;
  sheet: () => void;
};
export type HomeProps = {
  /** The real decks, the most played first. */
  decks: HomeDeck[];
  sel: number;
  select: (id: number) => void;
  open: (id: number) => void;
  hold: (d: HomeDeck) => void;
  play: () => void;
  live: boolean;
  scan: () => void;
  log: () => void;
  history: () => void;
  /** A deck's games, the latest first. */
  results: (id: number) => GameResult[];
};
export type DecksProps = { decks: HomeDeck[]; open: (id: number) => void; hold: (d: HomeDeck) => void; /** The deck whose picture grows into its screen, or shrinks back. */ named: number | null; results: (id: number) => GameResult[] };
export type Counts = { cards: number; here: number; proxy: number; in_box: number; other_deck: number; missing: number };
export type DeckProps = {
  deck: DeckView;
  counts: Counts;
  record: { wins: number; losses: number; games: number };
  results: GameResult[];
  /** Cards short here with a copy in a box. */
  pullable: number;
  open: (s: SlotView) => void;
  gather: () => void;
  history: () => void;
  /** The deck's actions (add, select, Recon…), to be put where they fit. */
  tools: Snippet;
  /** The app's own list of the cards (types, status, a card's menu, Select…), under the drawing and outside `.own`;
   * with a rule, only the cards that fit it. */
  cards: Snippet<[((s: SlotView) => boolean) | null]>;
  /** The list shows only what is not here. */
  onlyAway: boolean;
  setAway: (on: boolean) => void;
};
/** A part of a pile: a guild, a shard… or the pile's one colour; by type, then rarity. */
export type Part = { key: string; label: string; symbols: string[]; dividers: Divider<CollectionEntry>[]; count: number };
/** `cards`: every card, in the order of the parts. */
export type ColourPile = { key: string; name: string; colour: string; on: string; n: number; parts: Part[]; cards: CollectionEntry[] };
export type CollectionProps = { piles: ColourPile[]; open: (oracle: string, list: string[]) => void; hold: (e: CollectionEntry) => void };
export type LifeProps = {
  life: number;
  start: number;
  /** Art crop of the player's commander. */
  art: string | null;
  colour: string;
  active: boolean;
  out: boolean;
  seat: number;
};
export type OverProps = { hit: (from: number, to: number, n: number) => void; colour: (seat: number) => string };

export type OwnSet = {
  Nav: Component<NavProps>;
  /** The room the navigation takes at the bottom, in px. */
  navHeight: number;
  Home: Component<HomeProps>;
  Decks: Component<DecksProps>;
  Deck: Component<DeckProps>;
  Collection: Component<CollectionProps>;
  Life: Component<LifeProps>;
  /** A finger moved on a player's part from `a` to `b` (from its middle, as that player sees it): the life it changes. */
  turn?: (a: Spot, b: Spot) => number;
  /** From one page to another when a tab is tapped; the pages slide without it. */
  change?: (from: HTMLElement, to: HTMLElement, i: number, j: number) => Promise<unknown>;
  /** Its deck screen shows the cards its own way, without the app's list (Orbit). */
  ring?: boolean;
  /** Its Home shows every deck already: no names under it on a tablet or PC. */
  pool?: boolean;
  /** A deck's small picture in the names under Home; its commander's art without it. */
  Thumb?: Component<{ deck: HomeDeck }>;
  /** The number itself, where it moves in its own way. */
  Digits?: Component<{ value: number }>;
  /** Something over the whole table. */
  Over?: Component<OverProps>;
};

const LOAD: Record<OwnDesign, () => Promise<{ default: OwnSet }>> = {
  phases: () => import("./phases"),
  confluence: () => import("./confluence"),
  construct: () => import("./construct"),
  posters: () => import("./posters"),
  orbit: () => import("./orbit"),
};

class Own {
  /** Tablet, PC: the card shown beside the drawing (a deck's slot; a card of the collection), marked in its rows. */
  slot = $state<number | null>(null);
  // On the phone: the card the details were swiped to.
  card = $state<string | null>(null);
  id = $state<OwnDesign | null>(null);
  set = $state.raw<OwnSet | null>(null);
  /** Loads a design's parts; the usual ones show until they are there. */
  async use(id: OwnDesign | null) {
    if (id === this.id) return;
    this.id = id;
    this.set = null;
    if (!id) return;
    const found = (await LOAD[id]()).default;
    if (this.id === id) this.set = found;
  }
}
export const own = new Own();
