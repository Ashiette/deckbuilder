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
}
export const prefs = new Prefs();
