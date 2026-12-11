// Swaps to consider in a deck: cards EDHREC's players run often with this commander that you own in a
// box, each next to the deck card of the same kind (creature, instant, land…) that they run the least.
// A swap is proposed only when the card in is clearly more played (15 points of inclusion or more).

export type SwapSlot = { oracle_id: string; name: string; type_line: string; board: string; scryfall_id: string };
export type SwapCard = { oracle_id: string | null; name: string; type_line: string; inclusion: number; in_deck: boolean; in_boxes: number; scryfall_id: string | null };
export type Swap = {
  out: { oracle_id: string; name: string; scryfall_id: string; inclusion: number | null };
  in: SwapCard & { oracle_id: string };
};

const KINDS = ["Land", "Creature", "Planeswalker", "Battle", "Instant", "Sorcery", "Artifact", "Enchantment"];
/** A card's kind, from its front face: an artifact creature is a creature. */
export const kind = (typeLine: string) => {
  const front = typeLine.split(" // ")[0];
  return KINDS.find((k) => front.includes(k)) ?? "Other";
};

export function swaps(slots: SwapSlot[], cards: SwapCard[], max = 8, gap = 15): Swap[] {
  const inclusion = new Map(cards.filter((c) => c.oracle_id).map((c) => [c.oracle_id!, c.inclusion]));
  const outs = slots
    .filter((s) => s.board === "main" && !/^Basic /.test(s.type_line))
    .map((s) => ({ ...s, inclusion: inclusion.get(s.oracle_id) ?? null }))
    .sort((a, b) => (a.inclusion ?? 0) - (b.inclusion ?? 0));
  const ins = cards
    .filter((c): c is SwapCard & { oracle_id: string } => !!c.oracle_id && !c.in_deck && c.in_boxes > 0)
    .sort((a, b) => b.inclusion - a.inclusion);
  const used = new Set<string>();
  const out: Swap[] = [];
  for (const c of ins) {
    if (out.length >= max) break;
    const o = outs.find((s) => !used.has(s.oracle_id) && kind(s.type_line) === kind(c.type_line) && (s.inclusion ?? 0) + gap <= c.inclusion);
    if (!o) continue;
    used.add(o.oracle_id);
    out.push({ out: { oracle_id: o.oracle_id, name: o.name, scryfall_id: o.scryfall_id, inclusion: o.inclusion }, in: c });
  }
  return out;
}
