// The sheet draws itself: its lines, its marks, then the names, cut into strips (Fit.svelte).
import { animate } from "../tools";

const CUT = "cubic-bezier(.75,0,.1,1)";
export function draw(z: HTMLElement | undefined) {
  if (!z) return;
  const each = (q: string, f: (e: Element, i: number) => void, most = 14) => [...z.querySelectorAll(q)].slice(0, most).forEach(f);
  each(".hl", (e, i) => animate(e, [{ transform: "scaleX(0)" }, {}], { duration: 620, delay: 120 + i * 40, easing: CUT }));
  each(".vl", (e, i) => animate(e, [{ transform: "scaleY(0)" }, {}], { duration: 700, delay: 160 + i * 50, easing: CUT }));
  each(".bar", (e, i) => animate(e, [{ clipPath: "inset(-4px 100% -4px 0)" }, { clipPath: "inset(-4px 0 -4px 0)" }], { duration: 560, delay: 320 + i * 50, easing: CUT }));
  each(".nd", (e, i) => animate(e, [{ opacity: 0, transform: "scale(3)" }, {}], { duration: 240, delay: 420 + i * 40 }));
  each("[data-fit]", (e, i) => e.dispatchEvent(new CustomEvent("strips", { detail: i * 50 })), 9);
}
