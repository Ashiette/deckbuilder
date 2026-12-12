// Swipe a bottom sheet down to close it (phone). The drag starts on the sheet's top strip (the grab bar
// and title, 72 px) or anywhere once what is under the finger is scrolled to its top and the finger moves
// down. Past 110 px (or a quick flick) it closes; otherwise it springs back.
//
// Touch events, not pointer events: the web view takes a vertical move for scrolling and cancels the
// pointer (which is why the card details would not swipe); a touchmove listener that is not passive can
// keep the move for the sheet.
//
// It moves the sheet with the `translate` property, not `transform`: on wide screens the dialog is
// centred with its own transform, which a drag must not replace (it jumped to the right).

/** Something between the touched element and the sheet is scrolled down (then a downward move scrolls it). */
function scrolled(from: Element, sheet: HTMLElement): boolean {
  for (let el: Element | null = from; el && el !== sheet.parentElement; el = el.parentElement) {
    if (el.scrollTop > 0) return true;
  }
  return false;
}

export function dragClose(node: HTMLElement, onclose: () => void) {
  let close = onclose;
  let start: { x: number; y: number; t: number } | null = null;
  let dragging = false;
  let dy = 0;

  const begin = (e: TouchEvent) => {
    if (e.touches.length !== 1) {
      // A second finger: a pinch, not a drag. The sheet goes back in place.
      if (start) {
        start = null;
        dragging = false;
        node.style.transition = "translate 180ms ease";
        node.style.translate = "";
      }
      return;
    }
    const target = e.target as Element;
    // Controls keep their own gestures (sliders, text fields, lists to pick from).
    if (target.closest("input, textarea, select")) return;
    const onStrip = e.touches[0].clientY - node.getBoundingClientRect().top < 72;
    if (!onStrip && scrolled(target, node)) return;
    start = { x: e.touches[0].clientX, y: e.touches[0].clientY, t: performance.now() };
    dragging = false;
    dy = 0;
  };
  const move = (e: TouchEvent) => {
    if (!start) return;
    dy = e.touches[0].clientY - start.y;
    const dx = Math.abs(e.touches[0].clientX - start.x);
    if (!dragging) {
      if (dy < -4 || (dx > 8 && dx > dy)) {
        start = null; // moving up (an ordinary scroll) or sideways (a row of chips)
        return;
      }
      // Downward from the top: keep it from becoming a scroll from the very first move, or the web view
      // takes the gesture and stops telling us about it.
      if (dy > 0 && e.cancelable) e.preventDefault();
      if (dy < 6) return;
      dragging = true;
    }
    e.preventDefault(); // the move is the sheet's, not a scroll
    node.style.transition = "none";
    node.style.translate = `0 ${Math.max(0, dy)}px`;
  };
  const end = () => {
    if (!start) return;
    const wasDragging = dragging;
    const fast = dy > 40 && dy / (performance.now() - start.t) > 0.6;
    start = null;
    dragging = false;
    if (!wasDragging) return;
    node.style.transition = "translate 180ms ease";
    if (dy > 110 || fast) {
      node.style.translate = "0 100vh";
      setTimeout(() => {
        close();
        // Still open (e.g. it asks "Discard?" first): bring it back.
        setTimeout(() => node.isConnected && (node.style.translate = ""), 50);
      }, 170);
    } else {
      node.style.translate = "";
    }
  };
  node.addEventListener("touchstart", begin, { passive: true });
  node.addEventListener("touchmove", move, { passive: false });
  node.addEventListener("touchend", end);
  node.addEventListener("touchcancel", end);
  return {
    update(next: () => void) {
      close = next;
    },
    destroy() {
      node.removeEventListener("touchstart", begin);
      node.removeEventListener("touchmove", move);
      node.removeEventListener("touchend", end);
      node.removeEventListener("touchcancel", end);
    },
  };
}
