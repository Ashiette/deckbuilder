// Recon's card facts and findings as the screens use them: the radar (ReconView) and the buttons over a deck's cards.
import type { CardFacts, SlotView } from "$lib/api";
import { euros } from "$lib/euros";
import { t } from "$lib/i18n";
import * as R from "$lib/recon";

export const NO_FACTS: CardFacts = { oracle_id: "", pips: [0, 0, 0, 0, 0], land_mana: "", gives: null, roles: [], game_changer: false, price_eur: null };
export function fromSlot(s: SlotView, f: CardFacts, played: number | null): R.Card {
  const at = s.elsewhere.find((e) => e.kind === "box") ?? s.elsewhere[0];
  return {
    oracle: s.oracle_id, name: s.name, art: s.scryfall_id, kind: R.cardKind(s.type_line), commander: s.board === "commander", basic: s.type_line.startsWith("Basic "),
    cmc: s.cmc, cost: s.mana_cost, pips: f.pips, mana: f.land_mana, gives: f.gives, roles: f.roles, gc: f.game_changer, price: f.price_eur, played,
    qty: s.qty, here: s.here, proxies: s.proxies, status: s.status, place: at?.name ?? null,
  };
}
/** Title, detail, and whether it is a real gap. */
export function findingText(f: R.Finding): [string, string, boolean] {
  const tr = t.recon;
  if (f.key === "gc") return [tr.gc(f.n), tr.gcSub(f.bracket, f.allowed), true];
  if (f.key === "size") return [tr.size(f.n), tr.sizeSub, true];
  if (f.key === "away") return [tr.notHere(f.n), [f.missing ? tr.toBuy(f.missing, euros(f.cost)) : "", f.box ? tr.inBox(f.box) : "", f.other ? tr.inDecks(f.other) : ""].filter(Boolean).join(", "), true];
  if (f.key === "short") return [tr.short(tr.roles[f.role], f.want - f.n), tr.usually(f.n, f.want), true];
  if (f.key === "lands") return [tr.nLands(f.n), tr.landsAsk(f.want), f.far];
  if (f.key === "wipes") return [tr.wipes(f.n), tr.wipesSub, false];
  return [tr.rare(f.n), tr.rareSub, false];
}
