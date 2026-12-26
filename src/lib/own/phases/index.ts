// Phases: everything is a moon, and everything goes round. A deck is a moon, lit as far as it is ready.
import Collection from "./Collection.svelte";
import Deck from "./Deck.svelte";
import Decks from "./Decks.svelte";
import Home from "./Home.svelte";
import Thumb from "./Thumb.svelte";
import Life from "./Life.svelte";
import Nav from "./Nav.svelte";
import type { OwnSet } from "../own.svelte";
import { play, tabSpot, TAU, turned } from "../tools";

/** The page opens as a circle, from its moon. */
const change: OwnSet["change"] = (from, to, i, j) => {
  const top = tabSpot(j), k = window.innerWidth / 412, a = (j - 2) * 0.2, at = top ? `${top.x}px ${top.y}px` : `${(206 + Math.sin(a) * 420) * k}px ${window.innerHeight - (118 - 452 + Math.cos(a) * 420) * k}px`;
  play(from, [{ transform: "none" }, { transform: `scale(.92) rotate(${i < j ? -5 : 5}deg)` }], 640);
  return play(to, [{ clipPath: `circle(26px at ${at})` }, { clipPath: `circle(150vh at ${at})` }], 680, "cubic-bezier(.5,0,.2,1)");
};
export default { Nav, navHeight: 118, Home, Decks, Deck, Collection, Life, change, turn: (a, b) => (turned(a, b) / TAU) * 40, Thumb } satisfies OwnSet;
