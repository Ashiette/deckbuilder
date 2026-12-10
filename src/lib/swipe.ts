// Sideways swipes on the phone: `use:swipe={{ left, right }}` calls `left` when the finger moves
// right-to-left quickly and mostly horizontally. Ignored where a swipe means something else:
// text fields, rows that scroll sideways, the playmat, open overlays, and the screen edges
// (Android's back gesture). An inner swipe area handles a swipe before an outer one, unless its
// handler returns false (e.g. already on its last sub-tab): then the outer area gets the swipe.

type Handlers = { left?: () => boolean | void; right?: () => boolean | void };

const handled = new WeakSet<TouchEvent>();
const EDGE = 28; // px from the screen edge left to the system
const MIN = 70; // px of horizontal travel
const MAX_TIME = 600; // ms

function ignored(target: EventTarget | null): boolean {
  let el = target instanceof Element ? target : null;
  for (; el && el !== document.body; el = el.parentElement) {
    if (el.matches("input, textarea, select, .overlay, [data-noswipe]")) return true;
    const s = getComputedStyle(el);
    if ((s.overflowX === "auto" || s.overflowX === "scroll") && el.scrollWidth > el.clientWidth + 2) return true;
  }
  return false;
}

export function swipe(node: HTMLElement, handlers: Handlers) {
  let h = handlers;
  let start: { x: number; y: number; t: number; skip: boolean } | null = null;

  const onStart = (e: TouchEvent) => {
    if (e.touches.length !== 1) return (start = null);
    const t = e.touches[0];
    const skip = t.clientX < EDGE || t.clientX > window.innerWidth - EDGE || ignored(e.target);
    start = { x: t.clientX, y: t.clientY, t: Date.now(), skip };
  };
  const onEnd = (e: TouchEvent) => {
    const s = start;
    start = null;
    if (!s || s.skip || handled.has(e)) return;
    const t = e.changedTouches[0];
    const dx = t.clientX - s.x;
    const dy = t.clientY - s.y;
    if (Date.now() - s.t > MAX_TIME || Math.abs(dx) < MIN || Math.abs(dx) < 2 * Math.abs(dy)) return;
    const f = dx < 0 ? h.left : h.right;
    if (f && f() !== false) handled.add(e);
  };
  node.addEventListener("touchstart", onStart, { passive: true });
  node.addEventListener("touchend", onEnd, { passive: true });
  return {
    update(n: Handlers) {
      h = n;
    },
    destroy() {
      node.removeEventListener("touchstart", onStart);
      node.removeEventListener("touchend", onEnd);
    },
  };
}
