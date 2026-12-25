import { buzz } from "$lib/prefs.svelte";
import { wrap, type FingerOptions, type Spot } from "../tools";

/** Turning something round a centre: the angle turned since the start, then what the last speed would add. */
export function turner(cx: number, cy: number, o: { start: () => void; turn: (sum: number) => void; end: (sum: number, more: number) => void; tap?: FingerOptions["tap"]; hold?: FingerOptions["hold"] }): FingerOptions {
  let last = 0, sum = 0, speed = 0;
  const angle = (p: Spot) => Math.atan2(p.y - cy, p.x - cx);
  return {
    start: (p) => ((last = angle(p)), (sum = speed = 0), o.start()),
    move: (p) => {
      const d = wrap(angle(p) - last);
      last = angle(p);
      sum += d;
      speed = speed * 0.6 + d * 0.4;
      o.turn(sum);
    },
    end: () => o.end(sum, speed * 9),
    tap: o.tap,
    hold: o.hold,
  };
}
export const click = () => buzz(4);
/** An arc from angle a to b (0 at the top, clockwise) as an SVG path. */
export function arc(cx: number, cy: number, r: number, a: number, b: number) {
  const p = (x: number) => `${(cx + Math.sin(x) * r).toFixed(2)} ${(cy - Math.cos(x) * r).toFixed(2)}`;
  const e = Math.min(b, a + 2 * Math.PI - 0.001);
  return `M${p(a)}A${r} ${r} 0 ${e - a > Math.PI ? 1 : 0} 1 ${p(e)}`;
}
/** A line across a ring. */
export const tick = (cx: number, cy: number, a: number, r0: number, r1: number) => ({ x1: cx + Math.sin(a) * r0, y1: cy - Math.cos(a) * r0, x2: cx + Math.sin(a) * r1, y2: cy - Math.cos(a) * r1 });
