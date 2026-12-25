// Phases' moon: a round picture, full where the deck is ready and dissolving into dots for the part that
// is not (cards missing or elsewhere, life lost). Drawn as a mask, so any picture can wear it: the
// screens set `--moon` (theme.svelte.ts deckStyle, PlayTable) and designs/phases.css cuts the picture.

/** Shares are drawn by steps of 5 %; anything less than all is never drawn full. */
export const moonStep = (ready: number) => (ready >= 1 ? 1 : Math.max(0, Math.floor(ready * 20 + 1e-9) / 20));

const drawn = new Map<number, string>();

/** The mask for a share from 0 (only dots) to 1 (full), as a CSS image. */
export function moon(ready: number): string {
  const f = moonStep(ready);
  const known = drawn.get(f);
  if (known) return known;
  // The lit part: the left edge of the circle, and an ellipse for the line between light and dark.
  const k = 50 * (1 - 2 * f);
  let shape = f === 1 ? "<circle cx='50' cy='50' r='50'/>" : f === 0 ? "" : `<path d='M50 0A50 50 0 0 0 50 100A${Math.abs(k)} 50 0 0 ${k > 0 ? 1 : 0} 50 0'/>`;
  if (f < 1) {
    // Dots on a honeycomb, smaller and smaller away from that line; one path per size.
    const step = 4.2, sizes = new Map<string, string>();
    for (let y = step / 2, row = 0; y < 100; y += step * 0.87, row++)
      for (let x = row % 2 ? step : step / 2; x < 100; x += step) {
        if ((x - 50) ** 2 + (y - 50) ** 2 > 2450) continue;
        const half = Math.sqrt(Math.max(0, 1 - ((y - 50) / 50) ** 2));
        const from = 50 - k * half, far = (x - from) / (50 + 50 * half - from + 0.01);
        if (far <= 0) continue;
        const width = Math.max(0.6, step * 0.98 * (1 - far)).toFixed(1);
        sizes.set(width, (sizes.get(width) ?? "") + `M${x.toFixed(1)} ${y.toFixed(1)}h.01`);
      }
    shape += [...sizes].map(([w, d]) => `<path d='${d}' stroke='black' stroke-linecap='round' stroke-width='${w}'/>`).join("");
  }
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'>${shape}</svg>`;
  const image = `url("data:image/svg+xml,${svg.replaceAll("<", "%3C").replaceAll(">", "%3E")}")`;
  drawn.set(f, image);
  return image;
}

type Counts = { cards: number; in_box: number; other_deck: number; missing: number; planned?: boolean };
/** How ready a deck is: its cards already in it, out of 100. A planned deck: the cards owned, wherever they are. */
export const readiness = (d: Counts) => (d.cards - d.missing - (d.planned ? 0 : d.in_box + d.other_deck)) / 100;
