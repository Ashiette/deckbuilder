// Calling the Rust commands in order. They run beside each other (`command(async)` in commands.rs), so the
// interface keeps what the database's order used to give: something that changes data starts when the change
// before it has ended, and what is read waits for the changes already asked for. Reads run side by side.
import { invoke } from "@tauri-apps/api/core";

/** The commands on the database that only read. Every other one named in `CHANGES` waits its turn. */
export const CHANGES = new Set(
  (
    "clear_cache delete_location resolve_shared_card move_copy bring_here add_proxy set_proxy_in_deck set_proxy remove_from_deck " +
    "remove_many_from_deck mark_owned set_cards_place set_slots_board add_cards_to_deck add_to_box one_less_in_deck delete_decks " +
    "keep_trial set_target_bracket add_to_proxies update_proxy remove_proxies select_all_proxies add_missing_to_proxies " +
    "add_to_wishlist update_wish remove_wishes bought add_missing_to_wishlist set_wish_buy_first set_wish_deck pull_from_boxes " +
    "gather_from_boxes set_deck_theme add_to_deck_list set_deck_notes add_zombie_copies save_token_image set_sync_settings " +
    "mark_sync_conflicts_seen save_profile delete_profile save_game delete_game save_live_game clear_live_game set_slot_board " +
    "set_slot_printing set_deck_accent shopping_to_wishlist set_profile_commanders swap_cards undo"
  ).split(" "),
);

/** `run(cmd, …)` in order; made apart from Tauri so that it can be tested. */
export function inOrder(run: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>) {
  let last: Promise<unknown> | null = null;
  return function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
    const go = () => run(cmd, args) as Promise<T>;
    const now = last ? last.then(go) : go();
    if (CHANGES.has(cmd)) {
      const end: Promise<unknown> = now.then(
        () => {},
        () => {}, // the caller hears of it; the next change still runs
      ).then(() => last === end && (last = null));
      last = end;
    }
    return now;
  };
}
export const call = inOrder(invoke);
