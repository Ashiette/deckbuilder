// The mouse does what a finger does: click and drag. Swipes (tabs, sub-tabs, cards, back, rows swept away,
// sheets pulled down, pull to refresh) are written for touch events, which a mouse never sends: a drag of the
// mouse is told to them as if a finger had made it. A row that scrolls sideways, and one that stops at each
// item (Signal's posters), is moved by the drag itself.
//
// Left alone: fields and sliders, what has its own pointer gestures (`finger` in own/tools.ts marks itself with
// data-finger; the Playmat, [data-nodrag]), and text one may want to select (READ, app.css has the same list).
import { stillMotion } from "$lib/prefs.svelte";

const FAR = 6; // px before a press is a drag
const READ = ".flavour, .oracle, .md, .ruling, .selectable, pre, code";
const OWN = "input, textarea, select, [contenteditable], [data-finger], [data-nodrag]";

const scrolls = (v: string) => v === "auto" || v === "scroll";

/** The part under the mouse that a drag along `axis` moves. */
function strip(from: Element, axis: "x" | "y"): HTMLElement | null {
  for (let el: Element | null = from; el instanceof Element && el !== document.body; el = el.parentElement) {
    if (!(el instanceof HTMLElement)) continue;
    const s = getComputedStyle(el);
    if (axis === "x" && scrolls(s.overflowX) && el.scrollWidth > el.clientWidth + 2) return el;
    if (axis === "y" && scrolls(s.overflowY) && el.scrollHeight > el.clientHeight + 2) return /y|both|block/.test(s.scrollSnapType) ? el : null;
  }
  return null;
}

/** Where a strip that stops at each item would stop near `at`. */
function stop(el: HTMLElement, axis: "x" | "y", at: number): number {
  const box = el.getBoundingClientRect(), now = axis === "x" ? el.scrollLeft : el.scrollTop, room = axis === "x" ? el.clientWidth : el.clientHeight;
  let best = at, far = Infinity;
  for (const c of el.children) {
    const align = getComputedStyle(c).scrollSnapAlign;
    if (align === "none") continue;
    const r = c.getBoundingClientRect(), a = axis === "x" ? r.left - box.left : r.top - box.top, size = axis === "x" ? r.width : r.height;
    const spot = now + a - (align.includes("center") ? (room - size) / 2 : 0);
    if (Math.abs(spot - at) < far) ((far = Math.abs(spot - at)), (best = spot));
  }
  return best;
}

export function mouseGestures(): () => void {
  let s: { x: number; y: number; id: number; target: Element; lx: number; ly: number } | null = null;
  let mode: "press" | "told" | "strip" = "press";
  let el: HTMLElement | null = null, axis: "x" | "y" = "x", from = 0;
  let trail: { p: number; t: number }[] = [];
  let glide = 0;

  /** Tells the swipes; true when one of them took the move. */
  function tell(type: "touchstart" | "touchmove" | "touchend" | "touchcancel", x: number, y: number): boolean {
    if (!s) return false;
    const e = new Event(type, { bubbles: true, cancelable: true, composed: true });
    const touch = { identifier: 1, target: s.target, clientX: x, clientY: y, pageX: x, pageY: y };
    const on = type === "touchstart" || type === "touchmove" ? [touch] : [];
    Object.defineProperties(e, { touches: { value: on }, targetTouches: { value: on }, changedTouches: { value: [touch] } });
    // What was under the mouse may be gone (a list drawn again).
    (s.target.isConnected ? s.target : document.body).dispatchEvent(e);
    return e.defaultPrevented;
  }
  const taken = (on: boolean) => document.documentElement.classList.toggle("dragging", on);
  // The click that would follow a drag is not one.
  const swallow = (e: Event) => (e.stopPropagation(), e.preventDefault());
  function noClick() {
    window.addEventListener("click", swallow, { capture: true, once: true });
    setTimeout(() => window.removeEventListener("click", swallow, true), 60);
  }

  function down(e: PointerEvent) {
    if (e.pointerType !== "mouse" || e.button || !(e.target instanceof Element)) return;
    const t = e.target;
    if (t.closest(OWN) || t.closest(READ)) return;
    // On a scroll bar.
    const r = t.getBoundingClientRect();
    if (t instanceof HTMLElement && t.offsetWidth > t.clientWidth && t.clientWidth && e.clientX > r.left + t.clientLeft + t.clientWidth) return;
    cancelAnimationFrame(glide);
    s = { x: e.clientX, y: e.clientY, id: e.pointerId, target: t, lx: e.clientX, ly: e.clientY };
    mode = "press";
    tell("touchstart", e.clientX, e.clientY);
  }
  // A mouse can report a thousand moves a second: one per picture is enough.
  let next: PointerEvent | null = null, frame = 0;
  function move(e: PointerEvent) {
    if (!s || e.pointerId !== s.id) return;
    next = e;
    if (!frame) frame = requestAnimationFrame(flush);
  }
  function flush() {
    cancelAnimationFrame(frame);
    frame = 0;
    const e = next;
    next = null;
    if (e) moved(e);
  }
  function moved(e: PointerEvent) {
    if (!s || e.pointerId !== s.id) return;
    if (!(e.buttons & 1)) return finish(e, false); // let go outside the window
    const x = (s.lx = e.clientX), y = (s.ly = e.clientY), dx = x - s.x, dy = y - s.y;
    if (mode === "press" && Math.hypot(dx, dy) > FAR) {
      axis = Math.abs(dx) >= Math.abs(dy) ? "x" : "y";
      el = strip(s.target, axis);
      if (el) {
        tell("touchcancel", x, y);
        mode = "strip";
        from = (axis === "x" ? el.scrollLeft + x : el.scrollTop + y);
        trail = [];
        el.style.scrollSnapType = "none";
        el.style.scrollBehavior = "auto";
        taken(true);
      }
    }
    if (mode === "strip" && el) {
      const p = axis === "x" ? x : y;
      if (axis === "x") el.scrollLeft = from - p;
      else el.scrollTop = from - p;
      trail.push({ p, t: e.timeStamp });
      if (trail.length > 4) trail.shift();
      return;
    }
    if (tell("touchmove", x, y) && mode === "press") {
      mode = "told";
      taken(true);
      getSelection()?.removeAllRanges();
    }
  }
  function finish(e: PointerEvent, click: boolean) {
    if (!s || e.pointerId !== s.id) return;
    if (next && click) flush(); // where it was let go
    next = null;
    if (!s) return;
    if (mode === "strip" && el) settle(el, axis, e.timeStamp);
    else tell(e.type === "pointercancel" ? "touchcancel" : "touchend", s.lx, s.ly);
    if (mode !== "press") {
      if (click) noClick();
      taken(false);
    }
    s = null;
    el = null;
  }
  /** Goes on for a moment with the speed it had, to where it stops. */
  function settle(box: HTMLElement, ax: "x" | "y", now: number) {
    const a = trail[0], b = trail[trail.length - 1];
    const v = a && b && b.t > a.t && now - b.t < 60 ? -(b.p - a.p) / (b.t - a.t) : 0;
    const at = ax === "x" ? box.scrollLeft : box.scrollTop, most = ax === "x" ? box.scrollWidth - box.clientWidth : box.scrollHeight - box.clientHeight;
    const to = Math.max(0, Math.min(most, stop(box, ax, at + v * 220)));
    const t0 = performance.now(), ms = stillMotion() ? 0 : 420;
    const end = () => ((box.style.scrollSnapType = ""), (box.style.scrollBehavior = ""));
    const step = () => {
      const k = ms ? Math.min(1, (performance.now() - t0) / ms) : 1, p = at + (to - at) * (1 - (1 - k) ** 3);
      if (ax === "x") box.scrollLeft = p;
      else box.scrollTop = p;
      if (k < 1) glide = requestAnimationFrame(step);
      else end();
    };
    if (Math.abs(to - at) < 1) end();
    else step();
  }
  const up = (e: PointerEvent) => finish(e, true);
  const cancel = (e: PointerEvent) => finish(e, false);
  // Pictures and links are not dragged out of the app: it ends the gesture and shows a ghost of the picture.
  const noGhost = (e: DragEvent) => !(e.target instanceof Element && e.target.closest("[draggable=true]")) && e.preventDefault();

  const o = { capture: true };
  document.addEventListener("pointerdown", down, o);
  document.addEventListener("pointermove", move, o);
  document.addEventListener("pointerup", up, o);
  document.addEventListener("pointercancel", cancel, o);
  document.addEventListener("dragstart", noGhost);
  return () => {
    cancelAnimationFrame(glide);
    cancelAnimationFrame(frame);
    document.removeEventListener("pointerdown", down, o);
    document.removeEventListener("pointermove", move, o);
    document.removeEventListener("pointerup", up, o);
    document.removeEventListener("pointercancel", cancel, o);
    document.removeEventListener("dragstart", noGhost);
  };
}
