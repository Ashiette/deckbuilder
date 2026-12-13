// Animated screen changes (phase 13): the View Transitions API, when the web view has it and the
// system does not ask for reduced motion, on the phone and the tablet. Elsewhere (and on the PC) the
// change simply happens at once.
import { tick } from "svelte";
import { screen } from "$lib/size.svelte";
import { stillMotion } from "$lib/prefs.svelte";

type Doc = Document & { startViewTransition?: (cb: () => Promise<void> | void) => unknown };

/** Waits (at most `ms`) until an element named `name` for the transitions is on screen with its image loaded. */
async function named(name: string, ms: number) {
  const end = performance.now() + ms;
  while (performance.now() < end) {
    const el = [...document.querySelectorAll<HTMLElement>("[style*='view-transition-name']")].find(
      (e) => e.style.viewTransitionName === name,
    );
    if (el && (!(el instanceof HTMLImageElement) || el.complete)) return;
    await new Promise((r) => setTimeout(r, 16));
  }
}

/** Runs `change` (which updates the screen's state) inside a transition. `dir` picks the slide direction.
 *  `waitFor`: an element name the new screen shows once its data has loaded (e.g. the deck's art). */
export function transition(change: () => void, dir: "forward" | "back" | "none" = "none", waitFor?: string) {
  const doc = document as Doc;
  const reduced = stillMotion();
  // None on the PC: the web view there made closing a deck very slow. Phone and tablet keep them.
  if (!doc.startViewTransition || reduced || screen.size === "pc") {
    change();
    return;
  }
  document.documentElement.dataset.dir = dir;
  doc.startViewTransition(async () => {
    change();
    await tick();
    if (waitFor) await named(waitFor, 400);
  });
}
