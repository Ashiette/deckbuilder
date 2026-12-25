// A page that opens: `.enter` for a moment, which plays the design's entrance (designs/motion.css). Set for a tap on
// a tab and when the app starts, never after a finger swipe: the page is then already in sight and would blink.
const LASTS = 1700; // longer than any entrance
const timers = new WeakMap<Element, ReturnType<typeof setTimeout>>();

export function enter(page: Element | null | undefined) {
  if (!page) return;
  clearTimeout(timers.get(page));
  page.classList.remove("enter");
  void (page as HTMLElement).offsetWidth; // starts over when the page is opened twice in a row
  page.classList.add("enter");
  page.dispatchEvent(new Event("pageenter")); // the designs of their own play theirs (own/tools.ts)
  timers.set(page, setTimeout(() => page.classList.remove("enter"), LASTS));
}
