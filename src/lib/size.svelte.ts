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
  /** The PC's top bar and wider layouts (middle and PC). */
  get wide() {
    return this.size === "middle" || this.size === "pc";
  }
  /** Two panes side by side for a deck (everything but the upright phone). */
  get panes() {
    return this.size !== "phone";
  }
  /** Finger gestures between tabs: every size but the PC's, and any size on a touch screen. */
  get touch() {
    return this.size !== "pc" || this.finger;
  }
}
export const screen = new Screen();

if (typeof window !== "undefined") {
  window.addEventListener("resize", () => (screen.size = measure()));
  window.matchMedia("(pointer: coarse)").addEventListener("change", () => (screen.finger = coarse()));
}
