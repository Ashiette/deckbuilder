// Android's back gesture (and the back button): every screen or overlay that "Back" should close registers
// a handler while it is open, and Back closes the one on top. With nothing registered (Home), Android
// closes the app as usual.
//
//   $effect(() => backable(() => (open = false)));   // in a component that is open while mounted
//
// On Android the app listens to Tauri's back event while something is open. (It used to add an entry to the
// web view's history for each open thing. But the web view skips entries that a page adds without a tap just
// before, e.g. a screen that loads after a delay, or one added again after a Back: it then had "nothing to go
// back to", and Android closed the app.)
//
// Elsewhere (PC: Alt ←, the mouse's back button) the web view's history is still what tells us. Each entry
// carries its depth. The rule: the depth of the current entry equals the number of open things. Closing one
// by its own button only drops it from the list; the spare entry is reused by the next thing opened, or given
// back shortly after. (Going back from inside the code at the very moment something else opens loses one of
// the two steps in the browser: never rely on that.)
//
// A handler that returns true stays open (it closed something inside itself).
import { onBackButtonPress } from "@tauri-apps/api/app";

/** What Back closes first: the highest level, then the latest opened. Tabs stay open in the background and
 *  register again when they come back, in no sure order: their screens say how deep they are. */
export const BACK = { tab: 0, screen: 1, inner: 2, choosing: 3, overlay: 10 } as const;

type Entry = { close: () => void | boolean; level: number };
const stack: Entry[] = [];

// ---------- Android ----------

let native = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window && /Android/.test(navigator.userAgent);
let listener: { unregister: () => Promise<void> } | null = null;
let settling = false;
let release: ReturnType<typeof setTimeout> | undefined;
let listen = false;

/** Listens (or stops) as `listen` says, one step at a time. */
async function settle() {
  if (settling) return;
  settling = true;
  try {
    while (listen !== !!listener) {
      if (listen) listener = await onBackButtonPress(pressed);
      else {
        const old = listener!;
        listener = null;
        await old.unregister();
      }
    }
  } catch {
    // No such event here: the history does it.
    native = false;
    sync();
  } finally {
    settling = false;
  }
}

/** Back pressed: the top thing closes, and unregisters itself as it goes. Nothing open (one screen just
 *  closed and the next is still loading): ignored, rather than closing the app. */
function pressed() {
  stack[stack.length - 1]?.close();
}

function changed() {
  clearTimeout(release);
  if (stack.length) {
    listen = true;
    void settle();
  } else {
    release = setTimeout(() => {
      listen = false;
      void settle();
    }, 400);
  }
}

// ---------- Elsewhere: the history ----------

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
    if (native) return;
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
    if (top && top.close() === true) insert(top);
    sync();
  });
  // The page reloads: the native side must not keep calling a page that is gone.
  window.addEventListener("pagehide", () => void listener?.unregister().catch(() => {}));
}

// ---------- Both ----------

function insert(entry: Entry) {
  let i = stack.length;
  while (i > 0 && stack[i - 1].level > entry.level) i--;
  stack.splice(i, 0, entry);
}

/** Registers `close` for the back gesture; returns the function that unregisters it. */
export function backable(close: () => void | boolean, level: number = BACK.overlay): () => void {
  const entry: Entry = { close, level };
  insert(entry);
  if (native) changed();
  else if (syncing === null) sync();
  return () => {
    const i = stack.indexOf(entry);
    if (i < 0) return; // closed by the back gesture: its entry is already gone
    stack.splice(i, 1);
    if (native) return changed();
    // Give the spare entry back unless something opens meanwhile (a sheet replacing another).
    clearTimeout(tidy);
    tidy = setTimeout(() => syncing === null && sync(), 120);
  };
}
