// Keys in the Lists tab (round 39): only for the list showing, never while typing or under a dialog.

/** The key press is for the list: not typed in a field, no sheet or dialog open (`own`: the dialog the
 *  list itself is in). */
export function forList(e: KeyboardEvent, own?: Element | null): boolean {
  if (e.ctrlKey || e.metaKey || e.altKey) return false;
  const t = e.target instanceof Element ? e.target : null;
  if (t?.closest("input:not([type=checkbox]), textarea, select, [contenteditable]")) return false;
  return [...document.querySelectorAll("[role=dialog], .overlay")].every((d) => d === own);
}

/** The next (dir 1) or previous item after `cur`; the first or last when nothing is chosen. */
export function stepIn<T>(items: T[], cur: T | null, dir: 1 | -1): T | null {
  if (!items.length) return null;
  const i = cur == null ? -1 : items.indexOf(cur);
  if (i < 0) return dir === 1 ? items[0] : items[items.length - 1];
  return items[Math.min(items.length - 1, Math.max(0, i + dir))];
}

/** Scrolls the chosen row into view (after the screen has drawn it). */
export function reveal(selector: string) {
  requestAnimationFrame(() => document.querySelector(selector)?.scrollIntoView({ block: "nearest" }));
}
