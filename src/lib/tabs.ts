// Tabs stay open in the background (round 37). A screen inside a tab can ask whether its tab is the one
// showing, for what only the visible screen should do: colour the app with its commander, take the
// Back gesture. Outside a tab (overlays, tests) the answer is always yes.
import { getContext, setContext } from "svelte";

const KEY = Symbol("tab-active");

/** In +page.svelte, around each tab's screen. */
export function provideTabActive(active: () => boolean) {
  setContext(KEY, active);
}

/** In a screen: `const active = tabActive();` then `active()` inside an effect. */
export function tabActive(): () => boolean {
  return getContext<(() => boolean) | undefined>(KEY) ?? (() => true);
}

/** The element that scrolls a screen: its tab's page (not a deck's or Lists' sub-tab page, which
 *  carry data-page too but do not scroll), a full-screen layer ([data-scrolls]), else the window's. */
export function scrollBox(el: Element | null | undefined): HTMLElement {
  return (el?.closest<HTMLElement>("section.page[data-page], [data-scrolls]") ?? document.scrollingElement ?? document.documentElement) as HTMLElement;
}
