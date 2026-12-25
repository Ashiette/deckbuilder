// Confluence: everything is a drop, and drops merge or split. Joining two things asks for both.
import type { OwnSet } from "../own.svelte";
import { play, tabSpot } from "../tools";
import Collection from "./Collection.svelte";
import Deck from "./Deck.svelte";
import Decks from "./Decks.svelte";
import Home from "./Home.svelte";
import Life from "./Life.svelte";
import Nav from "./Nav.svelte";
import Over from "./Over.svelte";

/** The page is poured out of the drop at the bottom. */
const change: OwnSet["change"] = (_, to, __, j) => {
  const top = tabSpot(j), at = top ? `${top.x}px ${top.y}px` : `50% ${window.innerHeight - 48}px`;
  return play(to, [{ clipPath: `circle(32px at ${at})` }, { clipPath: `circle(130vh at ${at})` }], 720, "cubic-bezier(.5,0,.2,1)");
};
export default { Nav, navHeight: 92, Home, Decks, Deck, Collection, Life, Over, pool: true, change } satisfies OwnSet;
