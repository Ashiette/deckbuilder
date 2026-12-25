// Recon opens over everything, from any deck and in any design (+page.svelte shows it).
export const recon = $state<{
  /** The deck on the radar, or null: closed. */
  deck: number | null;
  /** "Play a game" from Recon: the deck to sit down with; the table then wears Recon's look. */
  play: number | null;
}>({ deck: null, play: null });
export const openRecon = (deckId: number) => void (recon.deck = deckId);
