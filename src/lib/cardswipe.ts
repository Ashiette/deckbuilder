// Swipe a card pane for the next or previous card (deck and Collection panes): up or down
// (`vertical`, tablet), left or right (`horizontal`, Collection; a deck's pane swipes right to go
// back instead). It follows the finger, then the next card comes in from the other side. Up or down
// only when the pane's scrolling parent has nothing more to scroll that way; buttons, links and
// fields are left alone.
export type CardSwipeOptions = {
  vertical: boolean;
  horizontal?: boolean;
  /** There is a card that way (1 = next). */
  can: (dir: 1 | -1) => boolean;
  step: (dir: 1 | -1) => void;
};

const EASE = "cubic-bezier(0.2, 0.8, 0.2, 1)";

export function cardSwipe(el: HTMLElement, options: CardSwipeOptions) {
  let o = options;
  let start: { x: number; y: number; t: number } | null = null;
  let mode: "undecided" | "drag" | "none" = "none";
  let axis: "x" | "y" = "y";
  let d = 0;
  let busy = false;
  const set = (v: number, animate: boolean, fade = false) => {
    el.style.transition = animate ? `transform 220ms ${EASE}, opacity 220ms` : "none";
    el.style.transform = v ? (axis === "x" ? `translate3d(${v}px, 0, 0)` : `translate3d(0, ${v}px, 0)`) : "";
    el.style.opacity = fade ? "0" : "";
  };
  function down(e: TouchEvent) {
    mode = "none";
    if (!(o.vertical || o.horizontal) || busy || e.touches.length !== 1) return;
    if ((e.target as Element).closest("button, a, input")) return;
    start = { x: e.touches[0].clientX, y: e.touches[0].clientY, t: e.timeStamp };
    mode = "undecided";
    d = 0;
  }
  function move(e: TouchEvent) {
    if (mode === "none" || !start) return;
    const t = e.touches[0];
    const x = t.clientX - start.x;
    const y = t.clientY - start.y;
    if (mode === "undecided") {
      if (Math.abs(x) < 10 && Math.abs(y) < 10) return;
      if (o.horizontal && Math.abs(x) > Math.abs(y) * 1.2) {
        axis = "x";
        start.x = t.clientX;
      } else if (o.vertical && Math.abs(y) > Math.abs(x) * 1.2) {
        const sc = el.parentElement;
        if (sc && ((y < 0 && sc.scrollTop + sc.clientHeight < sc.scrollHeight - 2) || (y > 0 && sc.scrollTop > 0))) return (mode = "none");
        axis = "y";
        start.y = t.clientY;
      } else return (mode = "none");
      mode = "drag";
    }
    e.preventDefault();
    const raw = axis === "x" ? t.clientX - start.x : t.clientY - start.y;
    d = o.can(raw < 0 ? 1 : -1) ? raw : raw * 0.3;
    set(d, false);
  }
  async function up(e: TouchEvent) {
    if (mode !== "drag" || !start) return (mode = "none");
    mode = "none";
    const h = axis === "x" ? el.clientWidth : el.clientHeight;
    const v = d / Math.max(1, e.timeStamp - start.t);
    const dir: 1 | -1 = d < 0 ? 1 : -1;
    if (!o.can(dir) || !(Math.abs(d) > h / 4 || (Math.abs(v) > 0.4 && Math.abs(d) > 30))) return set(0, true);
    busy = true;
    set(-dir * h * 0.5, true, true);
    await new Promise((r) => setTimeout(r, 200));
    o.step(dir);
    set(dir * h * 0.5, false, true);
    el.getBoundingClientRect();
    set(0, true);
    setTimeout(() => (busy = false), 230);
  }
  el.addEventListener("touchstart", down, { passive: true });
  el.addEventListener("touchmove", move, { passive: false });
  el.addEventListener("touchend", up);
  el.addEventListener("touchcancel", up);
  return {
    update: (n: CardSwipeOptions) => (o = n),
    destroy() {
      el.removeEventListener("touchstart", down);
      el.removeEventListener("touchmove", move);
      el.removeEventListener("touchend", up);
      el.removeEventListener("touchcancel", up);
    },
  };
}
