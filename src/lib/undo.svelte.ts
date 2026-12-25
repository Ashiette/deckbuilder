// Undo: after an action that can be undone (removing a card, moving a copy, deleting a deck…), the app
// shows "<what happened> · Undo" for a few seconds. The database remembers how to put things back
// (src-tauri/src/undo.rs); after an undo, every screen showing data reloads ("datachanged").
import { t } from "$lib/i18n";
import { invoke } from "@tauri-apps/api/core";

/** `local`: an undo kept on this device only (not a database step), e.g. a shopping row left out. */
export type UndoOffer = { id: number; label: string; local?: () => void };

export const undoState = $state<{ offer: UndoOffer | null; done: string }>({ offer: null, done: "" });
let timer: ReturnType<typeof setTimeout> | undefined;

/** Commands that are recorded as an undoable step. */
export const UNDOABLE = new Set([
  "move_copy", "bring_here", "add_proxy", "set_proxy", "set_proxy_in_deck", "remove_from_deck", "remove_proxies",
  "add_missing_to_proxies", "remove_wishes", "add_missing_to_wishlist", "pull_from_boxes",
  "apply_add_to_deck", "add_zombie_copies", "delete_profile", "delete_game", "set_slot_board",
  "set_slot_printing", "delete_location", "remove_many_from_deck", "mark_owned", "set_cards_place", "set_slots_board", "add_cards_to_deck", "one_less_in_deck", "add_to_box", "add_scanned", "bought", "gather_from_boxes", "delete_decks", "resolve_shared_card", "swap_cards", "keep_trial", "shopping_to_wishlist", "set_profile_commanders", "apply_deck_update",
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

/** Offers to undo something kept on this device (no database step), in the same toast. */
export function offerLocalUndo(label: string, undo: () => void) {
  undoState.offer = { id: 0, label, local: undo };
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
  if (offer.local) {
    offer.local();
    undoState.done = t.tableRules.undone(offer.label);
    timer = setTimeout(() => (undoState.done = ""), 2500);
    return;
  }
  try {
    const label = await invoke<string>("undo", { id: offer.id });
    undoState.done = t.tableRules.undone(label);
  } catch (e) {
    undoState.done = String(e);
  }
  timer = setTimeout(() => (undoState.done = ""), 2500);
  window.dispatchEvent(new Event("datachanged"));
}

/** Commands that only read: anything else may have changed what a screen shows. */
const READS = new Set([
  "app_info", "art_colours", "art_palette", "backup_json", "build_suggestions", "can_pair", "card_detail", "card_facts", "card_market",
  "card_printings", "card_rulings", "check_sync_server", "collection_entries", "commander_candidates", "deck_combos",
  "deck_list", "deck_notes", "deck_stats", "deck_suggestions", "deck_tiles", "deck_txt", "deck_view", "find_commanders",
  "game_defaults", "games", "home", "is_ratadrabik_deck", "library_stats", "list_locations", "live_game", "lookup_cards",
  "most_played_decks", "owned_in_identity", "places", "play_deck", "scan_card", "scan_close", "scan_photo", "scan_ready", "scan_update", "prepare_proxies", "preview_add_to_deck",
  "preview_box_import", "preview_deck_import", "profiles", "proxy_list", "save_text", "search_all", "search_cards",
  "shared_cards", "shopping_list", "sync_conflicts", "sync_settings", "token_card", "undo_offer", "wishlist",
  "wishlist_text", "save_live_game", "mark_sync_conflicts_seen",
]);

/** Counts changes to the data, so a tab kept open in the background knows to reload when shown again. */
export const dataState = $state({ stamp: 0 });
export function noteCommand(cmd: string) {
  if (!READS.has(cmd)) dataState.stamp++;
}

/** Reloads a screen's data after an undo, or when its tab comes back after a change made elsewhere.
 *  Use in a component: `onMount(() => onDataChanged(load))`. */
export function onDataChanged(reload: () => unknown): () => void {
  const h = () => void reload();
  window.addEventListener("datachanged", h);
  return () => window.removeEventListener("datachanged", h);
}
