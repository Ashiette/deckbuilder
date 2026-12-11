// Android's back gesture (and the back button) goes back in the web view's history; with nothing to go
// back to, Android closes the app. So every screen or overlay that "Back" should close adds a history
// entry while it is open, and the entry's handler closes it.
//
//   $effect(() => backable(() => (open = false)));   // in a component that is open while mounted
//
// Closing it any other way (its own button) removes the entry again (history.back(), whose popstate is
// then ignored). The most recently opened closes first. A handler that returns true stays registered
// (it closed something inside the screen, e.g. a sheet of the game table, not the screen itself).

type Entry = { close: () => void | boolean };
const stack: Entry[] = [];
let ignore = 0;

if (typeof window !== "undefined") {
  window.addEventListener("popstate", () => {
    if (ignore > 0) {
      ignore--;
      return;
    }
    const top = stack.pop();
    if (top?.close() === true) {
      stack.push(top);
      history.pushState({ back: stack.length }, "");
    }
  });
}

/** Registers `close` for the back gesture; returns the function that unregisters it. `last`: handled after
 *  everything else open (the app's "back to Home"), whatever the order things were opened in. */
export function backable(close: () => void | boolean, last = false): () => void {
  const entry: Entry = { close };
  if (last) stack.unshift(entry);
  else stack.push(entry);
  history.pushState({ back: stack.length }, "");
  return () => {
    const i = stack.indexOf(entry);
    if (i < 0) return; // closed by the back gesture: its history entry is already gone
    stack.splice(i, 1);
    ignore++;
    history.back();
  };
}
