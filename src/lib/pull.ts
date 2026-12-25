// Pull down to refresh: at the top of a scrolling page, dragging down shows how far it has gone
// (`onpull(distance)`, 0 when it springs back); let go past THRESHOLD and `onrefresh` runs, the
// indicator held at THRESHOLD until it is done. Sideways drags are left to the pager.
import { ignored } from "$lib/pager";
import { scrollBox } from "$lib/tabs";
import { buzz } from "$lib/prefs.svelte";

export const THRESHOLD = 64;
const MAX = 110;

export function pullRefresh(node: HTMLElement, opts: { onpull: (d: number) => void; onrefresh: () => Promise<unknown> }) {
  let o = opts;
  let start: { x: number; y: number } | null = null;
  let mode: "undecided" | "pull" | "none" = "none";
  let d = 0;
  let busy = false;

  // Something inside that scrolls up and down by itself (Signal's posters): the finger moves that.
  const scrollsItself = (t: EventTarget | null) => {
    for (let e = t instanceof Element ? t : null; e && e !== node; e = e.parentElement) if (e.scrollHeight > e.clientHeight + 2 && /auto|scroll/.test(getComputedStyle(e).overflowY)) return true;
    return false;
  };
  function onStart(e: TouchEvent) {
    mode = "none";
    if (busy || e.touches.length !== 1 || ignored(e.target, node)) return;
    if (scrollBox(node).scrollTop > 0 || scrollsItself(e.target)) return;
    start = { x: e.touches[0].clientX, y: e.touches[0].clientY };
    mode = "undecided";
  }
  function onMove(e: TouchEvent) {
    if (mode === "none" || !start) return;
    const t = e.touches[0];
    const x = t.clientX - start.x;
    const y = t.clientY - start.y;
    if (mode === "undecided") {
      if (Math.abs(x) < 10 && Math.abs(y) < 10) return;
      if (y <= 0 || Math.abs(x) > Math.abs(y) || scrollBox(node).scrollTop > 0) return (mode = "none");
      mode = "pull";
      start.y = t.clientY;
    }
    e.preventDefault();
    const dy = Math.max(0, t.clientY - start.y);
    // Resistance: the further, the harder.
    d = MAX * (1 - Math.exp(-dy / (MAX * 1.2)));
    o.onpull(d);
  }
  async function onEnd() {
    if (mode !== "pull") return (mode = "none");
    mode = "none";
    if (d < THRESHOLD * 0.92) return o.onpull((d = 0));
    busy = true;
    buzz(12);
    o.onpull(THRESHOLD);
    try {
      await o.onrefresh();
    } finally {
      busy = false;
      o.onpull((d = 0));
    }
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
