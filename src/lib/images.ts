import { density } from "$lib/size.svelte";

// Card pictures fade in once loaded (app.css), but only the first time: a picture already loaded
// once (on any screen, or fetched ahead with `preload`) is marked shown the moment it is put on the
// page, before it is drawn, so it appears at once (no placeholder, no fade, no flash).
const loaded = new Set<string>();

/** Fetches a picture ahead (e.g. the next card of a swipe); it then shows at once. */
export function preload(url: string) {
  if (loaded.has(url)) return;
  const i = new Image();
  i.onload = () => loaded.add(url);
  i.src = url;
}

/** Watches the whole page; returns the clean-up. */
export function watchImages(): () => void {
  const mark = (e: Event) => {
    const t = e.target;
    if (!(t instanceof HTMLImageElement)) return;
    const first = !loaded.has(t.src);
    if (e.type === "load") loaded.add(t.src);
    t.classList.add("shown");
    if (!first) t.classList.add("known");
  };
  const known = (img: HTMLImageElement) => {
    if (loaded.has(img.src)) img.classList.add("shown", "known");
  };
  // Runs before the page is drawn again (a microtask), so a known picture never shows its placeholder.
  const obs = new MutationObserver((list) => {
    for (const m of list) {
      if (m.type === "attributes") {
        if (m.target instanceof HTMLImageElement) known(m.target);
        continue;
      }
      for (const n of m.addedNodes) {
        if (n instanceof HTMLImageElement) known(n);
        else if (n instanceof Element) n.querySelectorAll("img").forEach(known);
      }
    }
  });
  obs.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["src"] });
  document.addEventListener("load", mark, true);
  document.addEventListener("error", mark, true);
  return () => {
    obs.disconnect();
    document.removeEventListener("load", mark, true);
    document.removeEventListener("error", mark, true);
  };
}

// Card pictures come in three sizes (Scryfall): small 146 px wide, normal 488, large 672. A grid starts
// with the small one (quick, light), then a card on screen that is drawn bigger than that gets the
// sharper size it needs, swapped in once loaded. Each size is fetched once and kept on the device.
const SIZES: [string, number][] = [
  ["small", 146],
  ["normal", 488],
  ["large", 672],
];

/** On an <img> showing `url(size)`: swaps in a sharper size when the card is on screen and big enough. */
export function sharpen(img: HTMLImageElement, url: (size: "small" | "normal" | "large") => string) {
  let make = url;
  let best = 0; // index in SIZES of what the picture shows
  const check = () => {
    const px = img.clientWidth * density();
    if (!px) return;
    // The smallest size at least 90 % as wide as the picture is drawn (the largest one at most).
    let want = SIZES.findIndex(([, w]) => w >= px * 0.9);
    if (want < 0) want = SIZES.length - 1;
    if (want <= best) return;
    best = want;
    const next = make(SIZES[want][0] as "small" | "normal" | "large");
    const i = new Image();
    i.onload = () => {
      loaded.add(next);
      if (best === want) img.src = next;
    };
    i.src = next;
  };
  let visible = false;
  const io = new IntersectionObserver(
    ([e]) => {
      visible = e.isIntersecting;
      if (visible) check();
    },
    { rootMargin: "300px" },
  );
  // Drawn bigger later (fewer cards across): look again.
  const ro = new ResizeObserver(() => visible && check());
  io.observe(img);
  ro.observe(img);
  return {
    update(n: typeof url) {
      if (n("small") === make("small")) return;
      make = n;
      best = 0;
      if (visible) check();
    },
    destroy() {
      io.disconnect();
      ro.disconnect();
    },
  };
}
