// Undo: after an action that can be undone (removing a card, moving a copy, deleting a deck…), the app
// shows "<what happened> · Undo" for a few seconds. The database remembers how to put things back
// (src-tauri/src/undo.rs); after an undo, every screen showing data reloads ("datachanged").
import { invoke } from "@tauri-apps/api/core";

export type UndoOffer = { id: number; label: string };

export const undoState = $state<{ offer: UndoOffer | null; done: string }>({ offer: null, done: "" });
let timer: ReturnType<typeof setTimeout> | undefined;

/** Commands that are recorded as an undoable step. */
export const UNDOABLE = new Set([
  "move_copy", "bring_here", "add_proxy", "set_proxy", "remove_from_deck", "remove_proxies",
  "add_missing_to_proxies", "remove_wishes", "add_missing_to_wishlist", "pull_from_boxes",
  "apply_add_to_deck", "add_zombie_copies", "delete_profile", "delete_game", "set_slot_board",
  "set_slot_printing", "delete_location", "resolve_shared_card", "swap_cards", "shopping_to_wishlist", "set_profile_commanders",
]);

/** Asks the database for the latest step and offers it for 8 seconds. */
export async function offerUndo() {
  const offer = await invoke<UndoOffer | null>("undo_offer").catch(() => null);
  if (!offer) return;
  undoState.offer = offer;
  undoState.done = "";
  clearTimeout(timer);
  timer = setTimeout(() => (undoState.offer = null), 8000);
}

/** Puts the toast away (swiped aside). */
export function dismissUndo() {
  clearTimeout(timer);
  undoState.offer = null;
  undoState.done = "";
}

export async function runUndo() {
  const offer = undoState.offer;
  if (!offer) return;
  undoState.offer = null;
  clearTimeout(timer);
  try {
    const label = await invoke<string>("undo", { id: offer.id });
    undoState.done = `Undone: ${label}`;
  } catch (e) {
    undoState.done = String(e);
  }
  timer = setTimeout(() => (undoState.done = ""), 2500);
  window.dispatchEvent(new Event("datachanged"));
}

/** Reloads a screen's data after an undo. Use in a component: `onMount(() => onDataChanged(load))`. */
export function onDataChanged(reload: () => unknown): () => void {
  const h = () => void reload();
  window.addEventListener("datachanged", h);
  return () => window.removeEventListener("datachanged", h);
}
