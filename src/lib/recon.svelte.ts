// Recon is a deck's Stats sub-tab (DeckStatsView.svelte); it also opens over everything, larger (+page.svelte).
// What is being looked at and tried is kept here, so that both show the same.
import * as R from "$lib/recon";

export const recon = $state<{
  /** The deck on the full-screen radar, or null: closed. */
  deck: number | null;
  /** "Play a game" from Recon: the deck to sit down with; the table then wears Recon's look. */
  play: number | null;
  /** The deck the rest speaks of. */
  of: number | null;
  trial: R.Trial;
  lens: R.LensId;
  /** What is lit: a figure or finding ("f-…") or a sector ("s-…"). */
  lit: string;
}>({ deck: null, play: null, of: null, trial: R.NO_TRIAL, lens: "cards", lit: "" });
export const openRecon = (deckId: number) => void (recon.deck = deckId);
/** From now on it is about this deck: what was tried on another is dropped. */
export function aim(deckId: number) {
  if (recon.of === deckId) return;
  recon.of = deckId;
  recon.trial = R.NO_TRIAL;
  recon.lit = "";
}
/** A finding tapped elsewhere (the deck's Cards): lit on the radar, in the lens that shows it best. */
export function aimAt(deckId: number, f: R.Finding) {
  aim(deckId);
  recon.lens = f.key === "short" || f.key === "lands" || f.key === "wipes" ? "roles" : "cards";
  recon.lit = f.key === "size" ? "" : R.findingKey(f);
}
