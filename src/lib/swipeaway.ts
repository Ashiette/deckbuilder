// Swipe a row away (wishlist, shopping list): it follows the finger sideways and fades; past 40 % of
// its width (or a flick) it slides out, its height folds, then `onaway()` runs (the screen removes it
// and offers Undo). Otherwise it springs back. The tab pager around leaves these drags to the row.
import { claimable, EASE, ignored } from "$lib/pager";
import { buzz } from "$lib/prefs.svelte";

export function swipeAway(node: HTMLElement, onaway: () => unknown) {
  let away = onaway;
  let start: { x: number; y: number } | null = null;
  let mode: "undecided" | "drag" | "none" = "none";
  let dx = 0;
  let trail: { x: number; t: number }[] = [];
  const unclaim = claimable(node, () => true);
  const set = (x: number, animate: boolean) => {
    node.style.transition = animate ? `transform 220ms ${EASE}, opacity 220ms` : "none";
    node.style.transform = x ? `translate3d(${x}px, 0, 0)` : "";
    node.style.opacity = x ? String(Math.max(0.2, 1 - Math.abs(x) / node.clientWidth)) : "";
  };
  function onStart(e: TouchEvent) {
    mode = "none";
    if (e.touches.length !== 1 || ignored(e.target, node)) return;
    const t = e.touches[0];
    if (t.clientX < 24 || t.clientX > window.innerWidth - 24) return;
    start = { x: t.clientX, y: t.clientY };
    trail = [{ x: t.clientX, t: e.timeStamp }];
    mode = "undecided";
    dx = 0;
  }
  function onMove(e: TouchEvent) {
    if (mode === "none" || !start) return;
    const t = e.touches[0];
    const x = t.clientX - start.x;
    const y = t.clientY - start.y;
    if (mode === "undecided") {
      if (Math.abs(x) < 10 && Math.abs(y) < 10) return;
      if (Math.abs(x) < Math.abs(y) * 1.2) return (mode = "none");
      mode = "drag";
      start.x = t.clientX;
    }
    e.preventDefault();
    trail.push({ x: t.clientX, t: e.timeStamp });
    if (trail.length > 6) trail.shift();
    dx = t.clientX - start.x;
    set(dx, false);
  }
  function onEnd() {
    if (mode !== "drag") return (mode = "none");
    mode = "none";
    const w = node.clientWidth;
    const first = trail[0];
    const last = trail[trail.length - 1];
    const v = last.t > first.t ? (last.x - first.x) / (last.t - first.t) : 0;
    if (!(Math.abs(dx) > w * 0.4 || (Math.abs(v) > 0.5 && Math.sign(v) === Math.sign(dx) && Math.abs(dx) > 30))) return set(0, true);
    buzz(10);
    const h = node.offsetHeight;
    node.style.transition = `transform 200ms ${EASE}, opacity 200ms`;
    node.style.transform = `translate3d(${Math.sign(dx) * w}px, 0, 0)`;
    node.style.opacity = "0";
    setTimeout(() => {
      // Fold the space it took, then let the screen remove it.
      node.style.overflow = "hidden";
      node.style.height = `${h}px`;
      node.getBoundingClientRect();
      node.style.transition = `height 180ms ${EASE}, margin 180ms ${EASE}, padding 180ms ${EASE}`;
      node.style.height = "0px";
      node.style.marginTop = node.style.marginBottom = "0px";
      node.style.paddingTop = node.style.paddingBottom = "0px";
      setTimeout(() => {
        away();
        // Still there (the removal failed, or it was undone at once): show it again.
        setTimeout(() => {
          if (node.isConnected) {
            for (const p of ["transition", "transform", "opacity", "overflow", "height", "marginTop", "marginBottom", "paddingTop", "paddingBottom"] as const)
              node.style[p] = "";
          }
        }, 400);
      }, 190);
    }, 200);
  }
  node.addEventListener("touchstart", onStart, { passive: true });
  node.addEventListener("touchmove", onMove, { passive: false });
  node.addEventListener("touchend", onEnd, { passive: true });
  node.addEventListener("touchcancel", onEnd, { passive: true });
  return {
    update(n: () => unknown) {
      away = n;
    },
    destroy() {
      unclaim();
      node.removeEventListener("touchstart", onStart);
      node.removeEventListener("touchmove", onMove);
      node.removeEventListener("touchend", onEnd);
      node.removeEventListener("touchcancel", onEnd);
    },
  };
}
