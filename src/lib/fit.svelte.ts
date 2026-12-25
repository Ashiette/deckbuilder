// Current's names: as wide as their line, whatever their length. The font (Anybody) stretches from half to
// one and a half times its width; past that the size changes a little, and a very long name takes two lines.
import { theme } from "$lib/theme.svelte";

const NARROW = 50, WIDE = 150;

/** `text`: what is written (a new one is measured again). `min`: the smallest size on one line; `grow`: how much larger a short name may get. */
export function fit(el: HTMLElement, options: { text: string; min?: number; grow?: number }) {
  let now = $state.raw(options);

  function measure(line: HTMLElement) {
    const { min = 26, grow = 1.2 } = now;
    const box = getComputedStyle(line);
    const want = line.clientWidth - parseFloat(box.paddingLeft) - parseFloat(box.paddingRight);
    if (want <= 0) return;
    const s = el.style;
    s.fontSize = "";
    s.whiteSpace = "nowrap";
    s.width = "max-content";
    s.maxWidth = "none";
    const width = (stretch: number) => ((s.fontStretch = `${stretch}%`), el.offsetWidth);
    const narrow = width(NARROW), wide = width(WIDE);
    const stretch = Math.max(NARROW, Math.min(WIDE, wide > narrow ? NARROW + ((want - narrow) / (wide - narrow)) * (WIDE - NARROW) : 100));
    const got = width(Math.floor(stretch));
    const base = parseFloat(getComputedStyle(el).fontSize), least = Math.min(min, base);
    const size = base * Math.min(grow, (want - 1) / got);
    const tooLong = size < least;
    s.fontSize = `${tooLong ? least : size}px`;
    s.whiteSpace = tooLong ? "normal" : "nowrap";
    s.width = "";
    s.maxWidth = "";
  }

  $effect(() => {
    void now.text;
    if (theme.design !== "current") return;
    // The box the name has to fill: the nearest one that is laid out.
    let line = el.parentElement;
    while (line && getComputedStyle(line).display === "contents") line = line.parentElement;
    if (!line) return;
    const box = line;
    let last = -1;
    const again = () => {
      if (box.clientWidth === last) return;
      last = box.clientWidth;
      measure(box);
    };
    const seen = new ResizeObserver(again);
    seen.observe(box);
    let on = true;
    // Measured with the right letters: the font may still be on its way.
    document.fonts.load("850 40px 'Anybody Variable'").then(() => on && ((last = -1), again()));
    return () => {
      on = false;
      seen.disconnect();
      for (const p of ["font-size", "font-stretch", "white-space", "width", "max-width"]) el.style.removeProperty(p);
    };
  });

  return { update: (o: typeof options) => (now = o) };
}
