// Long press (phone) and right click (PC) on an element: calls `onpress`, and swallows the click that
// follows a long press so the element's tap action does not run too. Cancelled if the finger moves
// (a scroll) or lifts before 500 ms.
import { buzz } from "$lib/prefs.svelte";

export function press(node: HTMLElement, onpress: () => void) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let start: { x: number; y: number } | null = null;
  let fired = false;
  let handler = onpress;

  const cancel = () => {
    clearTimeout(timer);
    start = null;
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", cancel);
  };
  const down = (e: PointerEvent) => {
    if (e.pointerType === "mouse" && e.button !== 0) return;
    fired = false;
    start = { x: e.clientX, y: e.clientY };
    // On the window: a mouse can leave the element before it has moved far on it.
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", cancel);
    timer = setTimeout(() => {
      fired = true;
      start = null;
      buzz(15);
      handler();
    }, 500);
  };
  const move = (e: PointerEvent) => {
    if (start && Math.hypot(e.clientX - start.x, e.clientY - start.y) > 10) cancel();
  };
  const click = (e: MouseEvent) => {
    if (fired) {
      e.preventDefault();
      e.stopImmediatePropagation();
      fired = false;
    }
  };
  const menu = (e: MouseEvent) => {
    e.preventDefault();
    cancel();
    if (!fired) handler();
  };
  node.addEventListener("pointerdown", down);
  node.addEventListener("pointercancel", cancel);
  node.addEventListener("click", click, true);
  node.addEventListener("contextmenu", menu);
  return {
    update(next: () => void) {
      handler = next;
    },
    destroy() {
      cancel();
      node.removeEventListener("pointerdown", down);
      node.removeEventListener("pointercancel", cancel);
      node.removeEventListener("click", click, true);
      node.removeEventListener("contextmenu", menu);
    },
  };
}
