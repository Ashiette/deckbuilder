// How a deck's card stands: the short status ("Here", "In a box", "In Teysa"…) and the sentence
// saying where its copies are. Used by the card list and the deck's card pane.
import type { SlotView } from "$lib/api";
import { t } from "$lib/i18n";
const tsl = t.slots;

export function slotPill(s: SlotView): string {
  switch (s.status) {
    case "here":
      return tsl.here;
    case "proxy":
      return tsl.proxy;
    case "in_box":
      return tsl.inABox;
    case "other_deck":
      return tsl.inDeck(s.elsewhere.find((e) => e.kind === "deck")?.name ?? tsl.aDeck);
    case "missing":
      return tsl.missing;
  }
}

export function slotWhere(s: SlotView): string {
  const boxes = s.elsewhere.filter((e) => e.kind === "box");
  const decks = s.elsewhere.filter((e) => e.kind === "deck");
  const names = (l: typeof s.elsewhere) => l.map((e) => `${e.name}${e.qty > 1 ? ` (${e.qty})` : ""}`).join(", ");
  switch (s.status) {
    case "here":
      return s.qty > 1 ? tsl.allHere(s.qty) : tsl.yoursHere;
    case "proxy":
      return tsl.proxyHere(boxes.length || decks.length ? names([...boxes, ...decks]) : "");
    case "in_box":
      return tsl.inBox(names(boxes), decks.length ? names(decks) : "");
    case "other_deck":
      return decks.length === 1 && decks[0].qty === 1 ? tsl.onlyIn(decks[0].name) : tsl.inPlaces(names(decks));
    case "missing":
      return tsl.notOwned;
  }
}
