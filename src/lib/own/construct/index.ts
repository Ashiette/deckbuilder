// Construct: the app is one large drawing. A name is drawn in outline and filled as far as the deck is ready.
import type { OwnSet } from "../own.svelte";
import { play } from "../tools";
import Collection from "./Collection.svelte";
import Deck from "./Deck.svelte";
import Decks from "./Decks.svelte";
import Home from "./Home.svelte";
import Life from "./Life.svelte";
import Nav from "./Nav.svelte";

/** The view draws back, crosses the sheet, and comes closer. */
const change: OwnSet["change"] = (from, to, i, j) => {
  const d = i < j ? 1 : -1, cut = "cubic-bezier(.75,0,.1,1)";
  play(from, [{ transform: "none" }, { transform: `translateX(${-54 * d}%) scale(.7)` }, { transform: `translateX(${-104 * d}%)` }], 760, cut);
  return play(to, [{ transform: `translateX(${104 * d}%)` }, { transform: `translateX(${54 * d}%) scale(.7)` }, { transform: "none" }], 760, cut);
};
export default { Nav, navHeight: 80, Home, Decks, Deck, Collection, Life, change, turn: (a, b) => (a.y - b.y) / 8 } satisfies OwnSet;
