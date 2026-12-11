// Android's back gesture (and the back button) goes back in the web view's history; with nothing to go
// back to, Android closes the app. So every screen or overlay that "Back" should close adds a history
// entry while it is open, and Back closes the most recently opened one.
//
//   $effect(() => backable(() => (open = false)));   // in a component that is open while mounted
//
// Each history entry carries its depth. The rule: the depth of the current entry equals the number of
// open things. Closing one by its own button only drops it from the list; the spare entry is reused by
// the next thing opened, or given back shortly after. (Going back from inside the code at the very moment
// something else opens loses one of the two steps in the browser: never rely on that.)
// A handler that returns true stays open (it closed something inside itself, e.g. a sheet of the table).

type Entry = { close: () => void | boolean };
const stack: Entry[] = [];
/** The depth a history.go() of ours is heading to: its popstate is not a back gesture. */
let syncing: number | null = null;
let tidy: ReturnType<typeof setTimeout> | undefined;

const depth = () => (history.state as { depth?: number } | null)?.depth ?? 0;

/** Brings the history to as many entries as things open. */
function sync() {
  const d = depth();
  const want = stack.length;
  if (want > d) {
    for (let i = d + 1; i <= want; i++) history.pushState({ depth: i }, "");
  } else if (want < d) {
    syncing = want;
    history.go(want - d);
  }
}

if (typeof window !== "undefined") {
  window.addEventListener("popstate", () => {
    const d = depth();
    if (syncing !== null) {
      if (d === syncing) {
        syncing = null;
        sync(); // something may have opened or closed meanwhile
      }
      return;
    }
    // One back gesture closes one thing (the newest).
    const top = stack.pop();
    if (top && top.close() === true) stack.push(top);
    sync();
  });
}

/** Registers `close` for the back gesture; returns the function that unregisters it. `last`: handled after
 *  everything else open (the app's "back to Home"), whatever the order things were opened in. */
export function backable(close: () => void | boolean, last = false): () => void {
  const entry: Entry = { close };
  if (last) stack.unshift(entry);
  else stack.push(entry);
  if (syncing === null) sync();
  return () => {
    const i = stack.indexOf(entry);
    if (i < 0) return; // closed by the back gesture: its entry is already gone
    stack.splice(i, 1);
    // Give the spare entry back unless something opens meanwhile (a sheet replacing another).
    clearTimeout(tidy);
    tidy = setTimeout(() => syncing === null && sync(), 120);
  };
}
