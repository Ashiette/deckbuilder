// Current's lines: evenly spaced, bent where the data is (cards per colour, games won, a mana curve, life
// lost). Drawn as a mask, so the lines take the colour of whatever wears it (designs/current.css, `--flow`).

/** A bend: its middle, how wide and how tall it spreads, and how far it pushes the lines up (or down). */
export type Bend = { x: number; y: number; w: number; h: number; up: number };

const drawn = new Map<string, string>();

/** The lines as a CSS image, `w` by `h`, one every `gap`. */
export function flow(w: number, h: number, gap: number, bends: Bend[], stroke = 1.5, stretch = false): string {
  const key = JSON.stringify([w, h, gap, bends, stroke, stretch]);
  const known = drawn.get(key);
  if (known) return known;
  const paths: string[] = [];
  // Lines from under the picture too: a bend may bring them in.
  for (let y = gap; y < h + 60; y += gap) {
    let d = "", inside = false;
    for (let x = -8; x <= w + 8; x += 8) {
      let push = Math.sin(x / 61 + y / 37) * 2.2;
      for (const b of bends) push -= b.up * Math.exp(-(((x - b.x) / b.w) ** 2) - ((y - b.y) / b.h) ** 2);
      const at = y + push;
      if (at > -4 && at < h + 4) inside = true;
      d += `${d ? "L" : "M"}${x} ${at.toFixed(1)}`;
    }
    if (inside) paths.push(d);
  }
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 ${w} ${h}'${stretch ? " preserveAspectRatio='none'" : ""}><path d='${paths.join("")}' fill='none' stroke='black' stroke-width='${stroke}'/></svg>`;
  const image = `url("data:image/svg+xml,${svg.replaceAll("<", "%3C").replaceAll(">", "%3E")}")`;
  // Only what is on screen comes back: a few dozen are plenty.
  if (drawn.size > 60) drawn.clear();
  drawn.set(key, image);
  return image;
}

/** A peak per number, side by side at equal distances, the largest nearly as tall as the picture. */
export function peaks(counts: number[], w = 400, h = 120): string {
  const most = Math.max(1, ...counts), step = w / Math.max(1, counts.length);
  return flow(w, h, 7, counts.map((n, i) => ({ x: (i + 0.5) * step, y: h, w: step * 0.36, h: h * 0.42, up: (n / most) * h * 0.72 })), 1.4, true);
}

/** The last games: the current rises with each win and falls with each loss. */
export function run(games: string[], w = 400, h = 150): string {
  const step = w / Math.max(1, games.length);
  let score = 0;
  const at = games.map((g) => (score += g === "win" ? 1 : g === "loss" ? -1 : 0));
  const far = Math.max(3, ...at.map(Math.abs));
  return flow(w, h, 7.5, at.map((v, i) => ({ x: (i + 0.5) * step, y: h * 0.62, w: step * 0.95, h: h * 0.3, up: (v / far) * h * 0.19 })), 1.4, true);
}

/** A player's panel: quiet at full life, the lines sink as it goes (`left`, 0 to 1). */
export function sink(left: number): string {
  const lost = 1 - Math.round(Math.max(0, Math.min(1, left)) * 20) / 20;
  return flow(206, 446, 10, [{ x: 103, y: 285, w: 62, h: 78, up: -6 - lost * 105 }], 1.3);
}
