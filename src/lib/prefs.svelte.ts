// Display preferences shared between screens (tabs stay open, so a change in Settings shows at once).
import { keep, remember } from "$lib/api";

class Prefs {
  #glow = $state(remember("rarityGlow", false));
  /** Collection: a glow around each card in its rarity's colour (round 38; off by default). */
  get rarityGlow() {
    return this.#glow;
  }
  set rarityGlow(v: boolean) {
    this.#glow = v;
    keep("rarityGlow", v);
  }
  #buildCard = $state<"details" | "picture">(remember("buildCard", "details"));
  /** Build: a tapped card opens with all its details, or only the whole card picture (round 40). */
  get buildCard() {
    return this.#buildCard;
  }
  set buildCard(v: "details" | "picture") {
    this.#buildCard = v;
    keep("buildCard", v);
  }
}
export const prefs = new Prefs();
