// Swipe a bottom sheet down to close it (phone). The drag starts on the sheet's top strip (the grab bar
// and title, 72 px) or anywhere once the sheet is scrolled to its top and the finger moves down.
// Past 110 px (or a quick flick) it closes; otherwise it springs back.
/** Something between the touched element and the sheet is scrolled down (then a downward move scrolls it). */
function scrolled(from: HTMLElement, sheet: HTMLElement): boolean {
  for (let el: HTMLElement | null = from; el && el !== sheet.parentElement; el = el.parentElement) {
    if (el.scrollTop > 0) return true;
  }
  return false;
}

export function dragClose(node: HTMLElement, onclose: () => void) {
  let close = onclose;
  let start: { y: number; t: number } | null = null;
  let dy = 0;

  const down = (e: PointerEvent) => {
    if (e.pointerType === "mouse") return;
    const top = node.getBoundingClientRect().top;
    const onStrip = e.clientY - top < 72;
    if (!onStrip && scrolled(e.target as HTMLElement, node)) return;
    // Controls keep their own gestures (sliders, text fields).
    if ((e.target as HTMLElement).closest("input, textarea, select")) return;
    start = { y: e.clientY, t: performance.now() };
    dy = 0;
  };
  const move = (e: PointerEvent) => {
    if (!start) return;
    dy = e.clientY - start.y;
    if (dy < 0) {
      dy = 0;
      node.style.transform = "";
      return;
    }
    node.style.transition = "none";
    node.style.transform = `translateY(${dy}px)`;
    if (dy > 8) e.preventDefault();
  };
  const up = () => {
    if (!start) return;
    const fast = dy > 40 && dy / (performance.now() - start.t) > 0.6;
    start = null;
    node.style.transition = "transform 180ms ease";
    if (dy > 110 || fast) {
      node.style.transform = "translateY(100%)";
      setTimeout(() => {
        close();
        // Still open (e.g. it asks "Discard?" first): bring it back.
        setTimeout(() => node.isConnected && (node.style.transform = ""), 50);
      }, 170);
    } else {
      node.style.transform = "";
    }
  };
  node.addEventListener("pointerdown", down);
  node.addEventListener("pointermove", move, { passive: false });
  node.addEventListener("pointerup", up);
  node.addEventListener("pointercancel", up);
  return {
    update(next: () => void) {
      close = next;
    },
    destroy() {
      node.removeEventListener("pointerdown", down);
      node.removeEventListener("pointermove", move);
      node.removeEventListener("pointerup", up);
      node.removeEventListener("pointercancel", up);
    },
  };
}
