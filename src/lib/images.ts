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
