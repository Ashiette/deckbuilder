// The window's size class (round 37, OPEN-QUESTIONS item 21), by its size in points:
// - phone: narrower than 600 (the RedMagic 8 upright is about 400);
// - short: 600 or wider but under 500 high: a phone held sideways (about 900 × 405), which keeps the
//   phone's bottom bar, in one row;
// - middle: 600 to 900 wide (a tablet, an unfolded phone): a narrower PC, with the PC's top bar;
// - pc: 900 and wider.
export type Size = "phone" | "short" | "middle" | "pc";

function measure(): Size {
  if (typeof window === "undefined") return "phone";
  const w = window.innerWidth;
  const h = window.innerHeight;
  if (w < 600) return "phone";
  if (h < 500) return "short";
  return w < 900 ? "middle" : "pc";
}

// A finger screen (phone, tablet): a tablet held sideways is PC-sized but still needs the swipes.
const coarse = () => typeof window !== "undefined" && window.matchMedia("(pointer: coarse)").matches;

class Screen {
  size = $state<Size>(measure());
  finger = $state(coarse());
  /** The PC's window: how much larger than designed everything is drawn (scale.ts × Settings › Interface size). */
  scale = $state(1);
  /** The PC's top bar and wider layouts (middle and PC). */
  get wide() {
    return this.size === "middle" || this.size === "pc";
  }
  /** Two panes side by side for a deck (everything but the upright phone). */
  get panes() {
    return this.size !== "phone";
  }
  /** Used with a mouse on a tablet- or PC-sized window: what a finger turns or slides gets buttons too. */
  get mouse() {
    return this.wide && !this.finger;
  }
  /** Used with a finger rather than a mouse: every size but the PC's, and any size on a touch screen. */
  get touch() {
    return this.size !== "pc" || this.finger;
  }
}
export const screen = new Screen();

if (typeof window !== "undefined") {
  window.addEventListener("resize", () => (screen.size = measure()));
  window.matchMedia("(pointer: coarse)").addEventListener("change", () => (screen.finger = coarse()));
}

/** Dots per point, for what is drawn or fetched at the screen's own sharpness. WebKitGTK leaves the window's scale out. */
export function density(): number {
  const own = window.devicePixelRatio || 1;
  return document.documentElement.classList.contains("webkitgtk") ? own * screen.scale : own;
}

const phoneApp = /Android|iPhone|iPad/;
/** The PC app: everything is drawn larger in a larger window (`windowScale`), times `own` (Settings › Interface size).
 *  The web view's own zoom does it: the page then sees a smaller window, and every layout, height and gesture stays
 *  right. False where that is not to be had (a phone, a browser): the page scales itself with CSS. */
export async function scaleWindow(own: number): Promise<boolean> {
  if (!("__TAURI_INTERNALS__" in window) || phoneApp.test(navigator.userAgent)) return false;
  try {
    const [{ getCurrentWindow }, { getCurrentWebview }, { windowScale }] = await Promise.all([import("@tauri-apps/api/window"), import("@tauri-apps/api/webview"), import("$lib/scale")]);
    const w = getCurrentWindow(), k = await w.scaleFactor(), s = await w.innerSize();
    const next = Math.round(windowScale(s.width / k, s.height / k) * own * 100) / 100;
    if (next !== screen.scale) {
      await getCurrentWebview().setZoom(next);
      screen.scale = next;
    }
    return true;
  } catch {
    return false;
  }
}
