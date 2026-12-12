// How a deck's card stands: the short status ("Here", "In a box", "In Teysa"…) and the sentence
// saying where its copies are. Used by the card list and the deck's card pane.
import type { SlotView } from "$lib/api";

export function slotPill(s: SlotView): string {
  switch (s.status) {
    case "here":
      return "Here";
    case "proxy":
      return "Proxy";
    case "in_box":
      return "In a box";
    case "other_deck":
      return `In ${s.elsewhere.find((e) => e.kind === "deck")?.name ?? "a deck"}`;
    case "missing":
      return "Missing";
  }
}

export function slotWhere(s: SlotView): string {
  const boxes = s.elsewhere.filter((e) => e.kind === "box");
  const decks = s.elsewhere.filter((e) => e.kind === "deck");
  const names = (l: typeof s.elsewhere) => l.map((e) => `${e.name}${e.qty > 1 ? ` (${e.qty})` : ""}`).join(", ");
  switch (s.status) {
    case "here":
      return s.qty > 1 ? `All ${s.qty} copies are in this deck` : "Your copy is in this deck";
    case "proxy":
      return `A proxy stands in here${boxes.length || decks.length ? ` · real copy in ${names([...boxes, ...decks])}` : ""}`;
    case "in_box":
      return `In box ${names(boxes)}${decks.length ? ` · also in ${names(decks)}` : ""}`;
    case "other_deck":
      return decks.length === 1 && decks[0].qty === 1 ? `Your only copy is in the ${decks[0].name} deck` : `In ${names(decks)}`;
    case "missing":
      return "Not in your collection";
  }
}
