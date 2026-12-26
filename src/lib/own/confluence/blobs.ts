// Drops that run together, as plain curves: round shapes and, between two that are close, a neck.
// The phone gets the same look from a filter (Goo.svelte); on the PC that filter is computed by the processor,
// again at every change, while curves are drawn by the graphics chip.
export type Blob = { /** Left, top and diameter. */ x: number; y: number; d: number; fill: string };
export type Neck = { path: string; a: Blob; b: Blob };

const REACH = 18; // px between two drops that still hold together
const f = (n: number) => n.toFixed(1);

/** The neck between two drops, or null when they are too far apart or one lies in the other. */
export function neck(a: Blob, b: Blob): string | null {
  const r1 = a.d / 2, r2 = b.d / 2, x1 = a.x + r1, y1 = a.y + r1, x2 = b.x + r2, y2 = b.y + r2;
  const d = Math.hypot(x2 - x1, y2 - y1), gap = d - r1 - r2, reach = Math.min(REACH, r1, r2);
  if (!r1 || !r2 || gap >= reach || d <= Math.abs(r1 - r2) + 1) return null;
  const u1 = gap < 0 ? Math.acos((r1 * r1 + d * d - r2 * r2) / (2 * r1 * d)) : 0;
  const u2 = gap < 0 ? Math.acos((r2 * r2 + d * d - r1 * r1) / (2 * r2 * d)) : 0;
  const line = Math.atan2(y2 - y1, x2 - x1), most = Math.acos((r1 - r2) / d);
  // Thinner as they part, so that it lets go gently.
  const v = 0.42 * (gap > 0 ? 1 - gap / reach : 1);
  const s1 = u1 + (most - u1) * v, s2 = Math.PI - u2 - (Math.PI - u2 - most) * v;
  const at = (x: number, y: number, r: number, t: number) => [x + r * Math.cos(t), y + r * Math.sin(t)] as const;
  const p1 = at(x1, y1, r1, line + s1), q1 = at(x1, y1, r1, line - s1), p2 = at(x2, y2, r2, line + s2), q2 = at(x2, y2, r2, line - s2);
  const pull = Math.min(v * 2.4, Math.hypot(p1[0] - p2[0], p1[1] - p2[1]) / (r1 + r2)) * Math.min(1, (d * 2) / (r1 + r2));
  const h = (p: readonly [number, number], t: number, r: number) => `${f(p[0] + r * pull * Math.cos(t))} ${f(p[1] + r * pull * Math.sin(t))}`;
  const P = Math.PI / 2, o = (p: readonly [number, number]) => `${f(p[0])} ${f(p[1])}`;
  return `M${o(p1)}C${h(p1, line + s1 - P, r1)} ${h(p2, line + s2 + P, r2)} ${o(p2)}L${o(q2)}C${h(q2, line - s2 - P, r2)} ${h(q1, line - s1 + P, r1)} ${o(q1)}Z`;
}
export function necks(all: Blob[]): Neck[] {
  const out: Neck[] = [];
  all.forEach((a, i) => {
    for (let j = i + 1; j < all.length; j++) {
      const path = neck(a, all[j]);
      if (path) out.push({ path, a, b: all[j] });
    }
  });
  return out;
}
