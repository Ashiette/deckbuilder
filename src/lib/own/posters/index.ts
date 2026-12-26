// Signal, as a design of its own: each deck is a poster, each page asks one thing in very large letters.
// Its colours, and the screens it does not draw, are the simple Signal's (designs/signal.css).
import type { OwnSet } from "../own.svelte";
import { play } from "../tools";
import Collection from "./Collection.svelte";
import Deck from "./Deck.svelte";
import Decks from "./Decks.svelte";
import Digits from "./Digits.svelte";
import Home from "./Home.svelte";
import Life from "./Life.svelte";
import Nav from "./Nav.svelte";

const change: OwnSet["change"] = (from, to, i, j) => {
  const d = i < j ? 1 : -1;
  play(from, [{ transform: "none" }, { transform: `translateX(${-30 * d}%)` }], 460);
  return play(to, [{ transform: `translateX(${100 * d}%)` }, { transform: "none" }], 460, "cubic-bezier(.1,.8,.1,1)");
};
export default { Nav, navHeight: 88, Home, Decks, Deck, Collection, Life, Digits, change, turn: (a, b) => (a.y - b.y) / 24, pool: true } satisfies OwnSet;
