// How many lands a Commander deck wants, from its curve: Frank Karsten's rule of thumb for 99-card
// decks ("How many lands do you need in your Commander deck?", 2022):
//   lands ≈ 31.42 + 3.13 × average mana value − 0.28 × cheap ramp and card draw (mana value 2 or less)
// kept between 30 and 40. Until a few spells are picked, the usual 36.

export type Spell = { cmc: number; ramp: boolean; draw: boolean };

export type LandAdvice = { lands: number; avg: number; cheap: number; fromCurve: boolean };

export function landCount(spells: Spell[]): LandAdvice {
  if (spells.length < 15) return { lands: 36, avg: 0, cheap: 0, fromCurve: false };
  const avg = spells.reduce((n, s) => n + s.cmc, 0) / spells.length;
  const cheap = spells.filter((s) => s.cmc <= 2 && (s.ramp || s.draw)).length;
  const lands = Math.min(40, Math.max(30, Math.round(31.42 + 3.13 * avg - 0.28 * cheap)));
  return { lands, avg: Math.round(avg * 100) / 100, cheap, fromCurve: true };
}
