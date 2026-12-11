// Two-finger pinch on an element: `onmove(scale, cx, cy)` while the fingers move (scale 1 = as they
// started; cx, cy = the point between them, in the element's own pixels), `onend(scale)` when one lifts.
// Single-finger gestures (swipes, scrolls, sheets) ignore touches with two fingers.
export function pinch(
  node: HTMLElement,
  opts: { onmove: (scale: number, cx: number, cy: number) => void; onend: (scale: number) => void },
) {
  let o = opts;
  let d0 = 0;
  let scale = 1;
  const dist = (t: TouchList) => Math.hypot(t[0].clientX - t[1].clientX, t[0].clientY - t[1].clientY);
  function onStart(e: TouchEvent) {
    if (e.touches.length === 2) {
      d0 = dist(e.touches);
      scale = 1;
    }
  }
  function onMove(e: TouchEvent) {
    if (!d0 || e.touches.length !== 2) return;
    e.preventDefault(); // not the browser's own zoom or a scroll
    scale = dist(e.touches) / d0;
    const r = node.getBoundingClientRect();
    o.onmove(scale, (e.touches[0].clientX + e.touches[1].clientX) / 2 - r.left, (e.touches[0].clientY + e.touches[1].clientY) / 2 - r.top);
  }
  function onEnd(e: TouchEvent) {
    if (!d0 || e.touches.length >= 2) return;
    d0 = 0;
    o.onend(scale);
  }
  node.addEventListener("touchstart", onStart, { passive: true });
  node.addEventListener("touchmove", onMove, { passive: false });
  node.addEventListener("touchend", onEnd, { passive: true });
  node.addEventListener("touchcancel", onEnd, { passive: true });
  return {
    update(n: typeof opts) {
      o = n;
    },
    destroy() {
      node.removeEventListener("touchstart", onStart);
      node.removeEventListener("touchmove", onMove);
      node.removeEventListener("touchend", onEnd);
      node.removeEventListener("touchcancel", onEnd);
    },
  };
}
