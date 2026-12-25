// Orbit: everything turns. What is under the red mark at the top is what you are reading.
import type { OwnSet } from "../own.svelte";
import { play, TAU, turned } from "../tools";
import Collection from "./Collection.svelte";
import Deck from "./Deck.svelte";
import Decks from "./Decks.svelte";
import Home from "./Home.svelte";
import Life from "./Life.svelte";
import Nav from "./Nav.svelte";

/** Pages turn round the dial's centre, far below the screen. */
const change: OwnSet["change"] = (from, to, i, j) => {
  const d = i < j ? 1 : -1, at = "50% 165%";
  play(from, [{ transformOrigin: at, transform: "none", opacity: 1 }, { transformOrigin: at, transform: `rotate(${-30 * d}deg)`, opacity: 0.4 }], 560);
  return play(to, [{ transformOrigin: at, transform: `rotate(${36 * d}deg)` }, { transformOrigin: at, transform: "none" }], 560);
};
export default { Nav, navHeight: 112, ring: true, Home, Decks, Deck, Collection, Life, change, turn: (a, b) => (turned(a, b) / TAU) * 40 } satisfies OwnSet;
