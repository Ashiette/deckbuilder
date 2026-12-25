// Pages side by side that follow the finger (round 37): the main tabs on the phone, later a deck's
// sub-tabs. `use:pager={{ index, count, onchange }}` on a container whose children carry `data-page="i"`.
//
// - A sideways drag moves the current page with the finger and shows the next one at the edge. Letting
//   go past a third of the width, or flicking, settles on the next page; otherwise it springs back.
// - Ignored where a sideways move means something else: text fields, rows that scroll sideways,
//   [data-noswipe] (the playmat), overlays, and the screen edges (Android's back gesture).
// - An inner pager or swipe area that can move in that direction gets the drag first; at its last page
//   the outer one takes it.
// - `slide(node, from, to, done)` plays the same movement for a tap on a tab.
//
// - `handle`: another element whose sideways drags move the same pages (the bottom bar: a swipe on it
//   changes the tab in every design). A tap on it still works.
//
// The pager only sets inline transforms and the "peek" class (CSS shows .peek pages); which page is
// current stays the component's state, changed through `onchange` once the movement ends.

export type PagerOptions = {
  index: number;
  count: number;
  onchange: (i: number) => void;
  enabled?: boolean;
  /** An element outside the pages that moves them too, also where `enabled` is false. */
  handle?: HTMLElement | null;
  /** Where the pages are while they move, as a page number with a fraction (for a highlight that follows). */
  onmove?: (position: number) => void;
  /** Dragging right on the first page takes `el` away and shows `under` (a deck goes back to the deck list). */
  back?: { el: () => HTMLElement | null; under: () => HTMLElement | null; done: () => void };
};

import { enter } from "$lib/enter";
import { stillMotion } from "$lib/prefs.svelte";

const EDGE = 24; // px from the screen edge left to the system
const DECIDE = 10; // px of movement before deciding between scrolling and paging
export const EASE = "cubic-bezier(0.2, 0.8, 0.2, 1)";
const reduced = stillMotion;

/** Areas that may take a sideways drag before the pager around them: `can(dir)` with dir 1 = next. */
const inner = new WeakMap<Element, (dir: 1 | -1) => boolean>();
/** Every pager on the page: an inner one at its first or last page leaves the drag to the one around it. */
const pagers = new WeakSet<Element>();
const insidePager = (node: Element) => {
  for (let el = node.parentElement; el; el = el.parentElement) if (pagers.has(el)) return true;
  return false;
};
/** The element that took the current drag. */
let owner: Element | null = null;
if (typeof document !== "undefined") document.addEventListener("touchstart", () => (owner = null), { capture: true, passive: true });

/** Registers an inner swipe area so the pager around it leaves it the drags it can take. */
export function claimable(node: Element, can: (dir: 1 | -1) => boolean) {
  inner.set(node, can);
  return () => inner.delete(node);
}

export function ignored(target: EventTarget | null, root: Element): boolean {
  let el = target instanceof Element ? target : null;
  for (; el && el !== root; el = el.parentElement) {
    if (el.matches("input, textarea, select, .overlay, [data-noswipe]")) return true;
    const s = getComputedStyle(el);
    if ((s.overflowX === "auto" || s.overflowX === "scroll") && el.scrollWidth > el.clientWidth + 2) return true;
  }
  return false;
}

/** Another area between the touch and this pager can take a drag in `dir`. */
function innerTakes(target: EventTarget | null, root: Element, dir: 1 | -1): boolean {
  let el = target instanceof Element ? target : null;
  for (; el && el !== root; el = el.parentElement) {
    const can = inner.get(el);
    if (can && can(dir)) return true;
  }
  return false;
}

// While pages move, <html> carries "swiping": blurs are switched off (app.css), because re-blurring
// every glass panel on every frame is what made the movement stutter on the phone.
let moving = 0;
function startMoving() {
  if (moving++ === 0) document.documentElement.classList.add("swiping");
}
function stopMoving() {
  moving = Math.max(0, moving - 1);
  if (moving === 0) document.documentElement.classList.remove("swiping");
}

const page = (node: HTMLElement, i: number) => node.querySelector<HTMLElement>(`:scope > [data-page="${i}"]`);

function place(el: HTMLElement | null, x: number, animate: boolean) {
  if (!el) return;
  el.style.willChange = "transform";
  el.style.transition = animate ? `transform 260ms ${EASE}` : "none";
  el.style.transform = `translate3d(${x}px, 0, 0)`;
}
function clear(el: HTMLElement | null) {
  if (!el) return;
  el.style.transition = "";
  el.style.transform = "";
  el.style.willChange = "";
  el.classList.remove("peek");
}

/** Moves from page `from` to page `to` (a tap on a tab), then calls `done`. */
export function slide(node: HTMLElement, from: number, to: number, done: () => void) {
  const a = page(node, from);
  const b = page(node, to);
  if (!a || !b || from === to || reduced()) return done();
  const w = node.clientWidth;
  const dir = to > from ? 1 : -1;
  startMoving();
  b.classList.add("peek");
  enter(b);
  place(b, dir * w, false);
  b.getBoundingClientRect(); // start from there
  place(a, -dir * w, true);
  place(b, 0, true);
  setTimeout(() => {
    done();
    requestAnimationFrame(() => (clear(a), clear(b), stopMoving()));
  }, 270);
}

export function pager(node: HTMLElement, options: PagerOptions) {
  let o = options;
  pagers.add(node);
  let start: { x: number; y: number; t: number } | null = null;
  let mode: "undecided" | "page" | "back" | "none" = "none";
  let dx = 0;
  let width = 0;
  let trail: { x: number; t: number }[] = [];
  let busy = false;

  const cur = () => page(node, o.index);
  const neighbour = (dir: 1 | -1) => {
    const i = o.index + dir;
    return i >= 0 && i < o.count ? page(node, i) : null;
  };

  let onHandle = false;
  function onStart(e: TouchEvent) {
    if (e.touches.length > 1 && (mode === "page" || mode === "back")) {
      // A second finger (a pinch): the pages go back in place.
      pending = 0;
      trail = [];
      return onEnd(e);
    }
    onHandle = !!o.handle && e.currentTarget === o.handle;
    if ((o.enabled === false && !onHandle) || busy || e.touches.length !== 1) return (mode = "none");
    const t = e.touches[0];
    if (t.clientX < EDGE || t.clientX > window.innerWidth - EDGE || (!onHandle && ignored(e.target, node))) return (mode = "none");
    start = { x: t.clientX, y: t.clientY, t: e.timeStamp };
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
      if (Math.abs(x) < DECIDE && Math.abs(y) < DECIDE) return;
      const dir: 1 | -1 = x < 0 ? 1 : -1;
      if (Math.abs(x) < Math.abs(y) * 1.2 || (owner && owner !== node) || (!onHandle && innerTakes(e.target, node, dir))) {
        mode = "none";
        return;
      }
      const back = dir === -1 && o.index === 0 && !!o.back;
      // No page that way: a pager inside another (Lists in the tabs) lets the outer one take the drag.
      if (!back && !neighbour(dir) && insidePager(node)) {
        mode = "none";
        return;
      }
      mode = back ? "back" : "page";
      owner = node;
      width = node.clientWidth;
      startMoving();
      start.x = t.clientX; // no jump: the page starts following from here
    }
    e.preventDefault();
    trail.push({ x: t.clientX, t: e.timeStamp });
    if (trail.length > 6) trail.shift();
    pending = t.clientX - start.x;
    if (!frame) frame = requestAnimationFrame(draw);
  }

  // The latest finger position, drawn once per screen frame.
  let pending = 0;
  let frame = 0;
  let peeked: HTMLElement | null = null;
  function draw() {
    frame = 0;
    if (mode !== "page" && mode !== "back") return;
    const raw = pending;
    if (mode === "back") {
      dx = Math.max(0, raw);
      place(o.back!.el(), dx, false);
      o.back!.under()?.classList.add("peek");
      return;
    }
    const next = neighbour(raw < 0 ? 1 : -1);
    dx = next ? raw : raw * 0.3; // resistance where there is no page
    place(cur(), dx, false);
    const other = neighbour(dx < 0 ? 1 : -1);
    if (other !== peeked) {
      clear(peeked);
      other?.classList.add("peek");
      peeked = other;
    }
    if (other) place(other, dx + (dx < 0 ? width : -width), false);
    o.onmove?.(o.index - dx / width);
  }

  function onEnd(e: TouchEvent) {
    if (mode !== "page" && mode !== "back") return (mode = "none");
    if (frame) {
      cancelAnimationFrame(frame);
      frame = 0;
    }
    const was = mode;
    draw(); // the last position the finger reached, even if its frame was not drawn yet
    mode = "none";
    peeked = null;
    const first = trail[0];
    const last = trail[trail.length - 1];
    const v = first && last && last.t > first.t ? (last.x - first.x) / (last.t - first.t) : 0; // px per ms
    if (was === "back") {
      const b = o.back!;
      const el = b.el();
      const under = b.under();
      if (dx > width / 3 || (v > 0.35 && dx > 24)) {
        busy = true;
        place(el, width, true);
        setTimeout(() => {
          b.done();
          requestAnimationFrame(() => {
            clear(el);
            under?.classList.remove("peek");
            busy = false;
            stopMoving();
          });
        }, 270);
      } else {
        place(el, 0, true);
        setTimeout(() => (clear(el), under?.classList.remove("peek"), stopMoving()), 270);
      }
      return;
    }
    const dir: 1 | -1 = dx < 0 ? 1 : -1;
    const next = neighbour(dir);
    const go = !!next && (Math.abs(dx) > width / 3 || (Math.abs(v) > 0.35 && Math.sign(v) === -dir && Math.abs(dx) > 24));
    const a = cur();
    if (go && next) {
      busy = true;
      place(a, -dir * width, true);
      place(next, 0, true);
      o.onmove?.(o.index + dir);
      setTimeout(() => {
        o.onchange(o.index + dir);
        requestAnimationFrame(() => {
          clear(a);
          clear(next);
          busy = false;
          stopMoving();
        });
      }, 270);
    } else {
      place(a, 0, true);
      o.onmove?.(o.index);
      const other = neighbour(dir);
      if (other) place(other, dir * width, true);
      setTimeout(() => (clear(a), clear(other), stopMoving()), 270);
    }
    void e;
  }

  const unclaim = claimable(
    node,
    (dir) => o.enabled !== false && ((o.index + dir >= 0 && o.index + dir < o.count) || (dir === -1 && o.index === 0 && !!o.back)),
  );
  const listen = (el: HTMLElement) => {
    el.addEventListener("touchstart", onStart, { passive: true });
    el.addEventListener("touchmove", onMove, { passive: false });
    el.addEventListener("touchend", onEnd, { passive: true });
    el.addEventListener("touchcancel", onEnd, { passive: true });
  };
  const unlisten = (el: HTMLElement) => {
    el.removeEventListener("touchstart", onStart);
    el.removeEventListener("touchmove", onMove);
    el.removeEventListener("touchend", onEnd);
    el.removeEventListener("touchcancel", onEnd);
  };
  let handle = o.handle ?? null;
  listen(node);
  if (handle) listen(handle);
  return {
    update(n: PagerOptions) {
      o = n;
      const h = n.handle ?? null;
      if (h === handle) return;
      if (handle) unlisten(handle);
      handle = h;
      if (handle) listen(handle);
    },
    destroy() {
      unlisten(node);
      if (handle) unlisten(handle);
      unclaim();
    },
  };
}

/** A screen opened from another one: a swipe right anywhere on it goes back, the screen following the
 *  finger (`done`: what its ‹ does). A swipe left is left to the tabs around it. */
export function swipeBack(node: HTMLElement, done: () => unknown) {
  let go = done;
  // A moved element takes its `position: fixed` parts along with its scrolling: they correct it with this.
  const scrolled = () => node.style.setProperty("--scrolled", `${node.scrollTop}px`);
  node.addEventListener("touchstart", scrolled, { passive: true });
  const p = pager(node, {
    index: 0,
    count: 1,
    onchange: () => {},
    back: { el: () => node, under: () => null, done: () => void go() },
  });
  return {
    update(next: () => unknown) {
      go = next;
    },
    destroy() {
      node.removeEventListener("touchstart", scrolled);
      p.destroy();
    },
  };
}

/** One item that a sideways swipe replaces by the previous or next one (card details): it follows the
 *  finger, and past a third of the width (or a flick) it leaves, `go(dir)` loads the other item, and
 *  the new one comes in from the other side. `can(dir)`: there is one that way. */
/*  `slide`: the neighbours are drawn beside the item (14 px apart), so it slides all the way and the
 *  neighbour, already in place, simply takes over (no fading). */
export function swipeAside(
  node: HTMLElement,
  opts: { can: (dir: 1 | -1) => boolean; go: (dir: 1 | -1) => Promise<unknown> | void; slide?: boolean },
) {
  let o = opts;
  let start: { x: number; y: number } | null = null;
  let mode: "undecided" | "drag" | "none" = "none";
  let dx = 0;
  let trail: { x: number; t: number }[] = [];
  let busy = false;
  const set = (x: number, animate: boolean, fade = false) => {
    node.style.willChange = "transform";
    node.style.transition = animate ? `transform 220ms ${EASE}, opacity 220ms` : "none";
    node.style.transform = x ? `translate3d(${x}px, 0, 0)` : "";
    node.style.opacity = fade ? "0" : "";
  };
  let frame = 0;
  // The blur stays on here (unlike page swipes): only this item moves, inside its own panel.
  const still = () => {
    node.style.willChange = "";
  };
  function onStart(e: TouchEvent) {
    if (e.touches.length > 1 && mode === "drag") {
      // A second finger (a pinch): the drag is off, back in place.
      mode = "none";
      cancelAnimationFrame(frame);
      set(0, true);
      return setTimeout(still, 230);
    }
    if (busy || e.touches.length !== 1 || ignored(e.target, node)) return (mode = "none");
    const t = e.touches[0];
    if (t.clientX < EDGE || t.clientX > window.innerWidth - EDGE) return (mode = "none");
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
      if (Math.abs(x) < DECIDE && Math.abs(y) < DECIDE) return;
      if (Math.abs(x) < Math.abs(y) * 1.2) return (mode = "none");
      mode = "drag";
      start.x = t.clientX;
    }
    e.preventDefault();
    e.stopPropagation();
    trail.push({ x: t.clientX, t: e.timeStamp });
    if (trail.length > 6) trail.shift();
    const raw = t.clientX - start.x;
    dx = o.can(raw < 0 ? 1 : -1) ? raw : raw * 0.3;
    // Drawn once per screen frame, whatever the number of touch events.
    if (!frame) frame = requestAnimationFrame(() => ((frame = 0), mode === "drag" && set(dx, false)));
  }
  async function onEnd() {
    if (mode !== "drag") return (mode = "none");
    mode = "none";
    cancelAnimationFrame(frame);
    frame = 0;
    const w = node.clientWidth;
    const first = trail[0];
    const last = trail[trail.length - 1];
    const v = last.t > first.t ? (last.x - first.x) / (last.t - first.t) : 0;
    const dir: 1 | -1 = dx < 0 ? 1 : -1;
    if (!o.can(dir) || !(Math.abs(dx) > w / 3 || (Math.abs(v) > 0.35 && Math.sign(v) === -dir && Math.abs(dx) > 24))) {
      set(0, true);
      return setTimeout(still, 230);
    }
    busy = true;
    if (o.slide) {
      set(-dir * (w + 14), true);
      await new Promise((r) => setTimeout(r, 220));
      await o.go(dir);
      if (node.isConnected) set(0, false);
      return setTimeout(() => ((busy = false), still()), 30);
    }
    set(-dir * w * 0.6, true, true);
    await new Promise((r) => setTimeout(r, 200));
    await o.go(dir);
    if (node.isConnected) {
      // Same element, new content: it comes in from the other side.
      set(dir * w * 0.6, false, true);
      node.getBoundingClientRect();
      set(0, true);
    }
    setTimeout(() => ((busy = false), still()), 230);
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
