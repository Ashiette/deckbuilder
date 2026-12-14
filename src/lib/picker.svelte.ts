// Choosing several items of a list for one action (decks, a deck's cards, the wishlist):
// "Select" turns the list's taps into ticks, and `SelectBar` shows the count and the actions.

export class Picker<K extends string | number> {
  on = $state(false);
  ids = $state<K[]>([]);

  get count() {
    return this.ids.length;
  }
  has(k: K) {
    return this.ids.includes(k);
  }
  /** Starts choosing, with a first item when given (from a long-press menu). */
  start(first?: K) {
    this.on = true;
    this.ids = first === undefined ? [] : [first];
  }
  stop() {
    this.on = false;
    this.ids = [];
  }
  toggle(k: K) {
    this.ids = this.has(k) ? this.ids.filter((x) => x !== k) : [...this.ids, k];
  }
  /** Are all of these chosen (and at least one)? */
  allOf(keys: K[]) {
    return keys.length > 0 && keys.every((k) => this.has(k));
  }
  someOf(keys: K[]) {
    return keys.some((k) => this.has(k));
  }
  /** Chooses or leaves out all of these (a whole section). */
  setMany(keys: K[], on: boolean) {
    const rest = this.ids.filter((x) => !keys.includes(x));
    this.ids = on ? [...rest, ...keys] : rest;
  }
  /** Keeps only the items still in the list (after a change). */
  keepOnly(keys: K[]) {
    this.ids = this.ids.filter((k) => keys.includes(k));
  }
}
