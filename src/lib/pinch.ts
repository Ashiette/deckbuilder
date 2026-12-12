// Two-finger pinch on an element: `onmove(scale, cx, cy, x0, y0)` while the fingers move (scale 1 = as
// they started; cx, cy = the point between them now, x0, y0 = where it started, in the element's own
// pixels), `onend(scale)` when one lifts.
// Single-finger gestures (swipes, scrolls, sheets) ignore touches with two fingers.
export function pinch(
  node: HTMLElement,
  opts: { onmove: (scale: number, cx: number, cy: number, x0: number, y0: number) => void; onend: (scale: number) => void },
) {
  let o = opts;
  let d0 = 0;
  let scale = 1;
  let c0 = { x: 0, y: 0 };
  const centre = (t: TouchList) => {
    const r = node.getBoundingClientRect();
    return { x: (t[0].clientX + t[1].clientX) / 2 - r.left, y: (t[0].clientY + t[1].clientY) / 2 - r.top };
  };
  const dist = (t: TouchList) => Math.hypot(t[0].clientX - t[1].clientX, t[0].clientY - t[1].clientY);
  function onStart(e: TouchEvent) {
    if (e.touches.length === 2) {
      d0 = dist(e.touches);
      scale = 1;
      c0 = centre(e.touches);
    }
  }
  function onMove(e: TouchEvent) {
    if (!d0 || e.touches.length !== 2) return;
    e.preventDefault(); // not the browser's own zoom or a scroll
    scale = dist(e.touches) / d0;
    const c = centre(e.touches);
    o.onmove(scale, c.x, c.y, c0.x, c0.y);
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
