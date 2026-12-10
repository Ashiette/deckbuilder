// Draws a copy token as a card picture (745 × 1040 px, the size of Scryfall's PNGs), in the
// layout of modern cards: name bar with mana cost, art, type line, text box, power/toughness.
//
// A Ratadrabik of Urborg copy keeps the card's look but becomes a black Zombie: its frame runs
// from the card's own colour (left) to black (right), like the frames of two-colour hybrid cards,
// a colour indicator sits before the type line, and a "Black" tab hangs under the mana cost.
// Mana symbols come from the Mana font (already used by the app); text is in Crimson Pro.
import "@fontsource/crimson-pro/400.css";
import "@fontsource/crimson-pro/400-italic.css";
import "@fontsource/crimson-pro/700.css";

export type TokenCard = {
  name: string;
  mana_cost: string;
  type_line: string;
  text: string;
  pt: string;
  colors: string;
  base_colors: string;
  zombie: boolean;
  artist: string | null;
};

export const W = 745;
export const H = 1040;
const SERIF = "'Crimson Pro', Georgia, serif";

// Frame, bar (name/type) and text-box colours for each frame kind.
type Kind = "W" | "U" | "B" | "R" | "G" | "M" | "C";
const FRAME: Record<Kind, string> = {
  W: "#e6e0cf",
  U: "#1f6fb4",
  B: "#2a2826",
  R: "#c8462d",
  G: "#2f7a45",
  M: "#cfae55",
  C: "#a8a29a",
};
const BAR: Record<Kind, string> = {
  W: "#f3f0e4",
  U: "#c9dcec",
  B: "#d2cdc8",
  R: "#f1cbb7",
  G: "#c8dec5",
  M: "#efe0aa",
  C: "#dcd8d1",
};
const TEXTBOX: Record<Kind, string> = {
  W: "#f4f2ea",
  U: "#dce8f2",
  B: "#e3e0dc",
  R: "#f5e0d5",
  G: "#dde9da",
  M: "#f5edd3",
  C: "#ebe8e3",
};
const SYMBOL_BG: Record<string, string> = { w: "#f0f2c0", u: "#b5cde3", b: "#aca29a", r: "#db8664", g: "#93b483" };
const INDICATOR: Record<string, string> = { W: "#f4f1dc", U: "#2f86c8", B: "#1d1b1a", R: "#d4492f", G: "#2f8a4c" };

function kindOf(colors: string): Kind {
  if (colors.length === 0) return "C";
  if (colors.length > 1) return "M";
  return colors as Kind;
}

/** Left and right frame kinds: a Zombie copy goes from the card's colour to black. */
function sides(t: TokenCard): [Kind, Kind] {
  if (!t.zombie) {
    const k = kindOf(t.colors);
    return [k, k];
  }
  const others = t.base_colors.replace("B", "");
  if (!others.length) return ["B", "B"];
  return [kindOf(others), "B"];
}

function split(ctx: CanvasRenderingContext2D, [l, r]: [Kind, Kind], table: Record<Kind, string>, x0: number, x1: number) {
  if (l === r) return table[l];
  const g = ctx.createLinearGradient(x0, 0, x1, 0);
  g.addColorStop(0, table[l]);
  g.addColorStop(0.42, table[l]);
  g.addColorStop(0.58, table[r]);
  g.addColorStop(1, table[r]);
  return g;
}

// ---------- Mana symbols ----------

const glyphs = new Map<string, string>();
/** The Mana font character for a symbol class ("w", "2", "tap", "wb"...), read from its CSS. */
function glyph(cls: string): string {
  if (!glyphs.has(cls)) {
    const el = document.createElement("i");
    el.className = `ms ms-${cls}`;
    el.style.position = "absolute";
    el.style.visibility = "hidden";
    document.body.appendChild(el);
    const content = getComputedStyle(el, "::before").content;
    el.remove();
    glyphs.set(cls, content && content !== "none" ? content.replace(/^["']|["']$/g, "") : cls.toUpperCase());
  }
  return glyphs.get(cls)!;
}

/** "{2/W}" → "2w", "{T}" → "tap". */
function symbolClass(sym: string): string {
  const s = sym.toLowerCase().replace("/", "");
  return s === "t" ? "tap" : s === "q" ? "untap" : s;
}

function drawSymbol(ctx: CanvasRenderingContext2D, sym: string, cx: number, cy: number, d: number, shadow: boolean) {
  const cls = symbolClass(sym);
  const r = d / 2;
  if (cls !== "tap" && cls !== "untap") {
    if (shadow) {
      ctx.fillStyle = "#000";
      ctx.beginPath();
      ctx.arc(cx - d * 0.04, cy + d * 0.07, r, 0, Math.PI * 2);
      ctx.fill();
    }
    const cols = cls.replace(/[^wubrg]/g, "").split("");
    if (cols.length === 2) {
      // Hybrid: two halves, split diagonally like the printed symbols.
      for (const [i, c] of cols.entries()) {
        ctx.fillStyle = SYMBOL_BG[c];
        ctx.beginPath();
        const a = -Math.PI / 4 + (i === 0 ? Math.PI : 0);
        ctx.arc(cx, cy, r, a, a + Math.PI);
        ctx.fill();
      }
    } else {
      ctx.fillStyle = SYMBOL_BG[cols[0]] ?? "#beb9b2";
      ctx.beginPath();
      ctx.arc(cx, cy, r, 0, Math.PI * 2);
      ctx.fill();
    }
  }
  ctx.fillStyle = "#111";
  ctx.font = `${d * 0.72}px Mana`;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(glyph(cls), cx, cy + d * 0.03);
  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
}

const symbolsOf = (cost: string) => [...cost.matchAll(/\{([^}]+)\}/g)].map((m) => m[1]);

// ---------- Shapes ----------

function roundRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
}

/** A bar or box with a bevelled edge, as on printed frames. */
function bevelBox(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number, fill: string | CanvasGradient) {
  roundRect(ctx, x - 3, y - 3, w + 6, h + 6, r + 3);
  ctx.fillStyle = "rgba(0,0,0,0.55)";
  ctx.fill();
  roundRect(ctx, x, y, w, h, r);
  ctx.fillStyle = fill;
  ctx.fill();
  ctx.strokeStyle = "rgba(255,255,255,0.55)";
  ctx.lineWidth = 2;
  roundRect(ctx, x + 2, y + 2, w - 4, h - 4, Math.max(r - 2, 0));
  ctx.stroke();
}

/** Fine grain, the same every time (so the preview and the print match). */
function grain(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number) {
  let seed = 7;
  const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  for (let i = 0; i < 9000; i++) {
    ctx.fillStyle = rnd() > 0.5 ? "rgba(255,255,255,0.06)" : "rgba(0,0,0,0.07)";
    ctx.fillRect(x + rnd() * w, y + rnd() * h, 1 + rnd() * 2, 1 + rnd() * 2);
  }
}

function fitFont(ctx: CanvasRenderingContext2D, text: string, weight: string, max: number, min: number, room: number): number {
  let size = max;
  while (size > min) {
    ctx.font = `${weight} ${size}px ${SERIF}`;
    if (ctx.measureText(text).width <= room) break;
    size -= 1;
  }
  return size;
}

// ---------- Rules text ----------

type Piece = { text?: string; sym?: string; italic: boolean };

/** Splits rules text into words and symbols; text in parentheses (reminder text) is italic. */
function pieces(para: string): Piece[][] {
  const words: Piece[][] = [];
  let depth = 0;
  let current: Piece[] = [];
  for (const part of para.split(/(\{[^}]+\}| )/)) {
    if (part === "") continue;
    if (part === " ") {
      if (current.length) words.push(current);
      current = [];
    } else if (/^\{[^}]+\}$/.test(part)) {
      current.push({ sym: part.slice(1, -1), italic: depth > 0 });
    } else {
      let start = 0;
      for (let i = 0; i < part.length; i++) {
        if (part[i] === "(" || part[i] === ")") {
          const opening = part[i] === "(";
          const chunk = part.slice(start, opening ? i : i + 1);
          if (chunk) current.push({ text: chunk, italic: depth > 0 });
          depth += opening ? 1 : -1;
          start = opening ? i : i + 1;
        }
      }
      if (start < part.length) current.push({ text: part.slice(start), italic: depth > 0 });
    }
  }
  if (current.length) words.push(current);
  return words;
}

function layoutText(ctx: CanvasRenderingContext2D, text: string, size: number, width: number) {
  const sym = size * 0.82;
  const measure = (p: Piece) => {
    if (p.sym) return sym + 2;
    ctx.font = `${p.italic ? "italic " : ""}400 ${size}px ${SERIF}`;
    return ctx.measureText(p.text!).width;
  };
  ctx.font = `400 ${size}px ${SERIF}`;
  const space = ctx.measureText(" ").width;
  const paras: { pieces: Piece[]; x: number }[][][] = [];
  for (const para of text.split("\n")) {
    const lines: { pieces: Piece[]; x: number }[][] = [];
    let line: { pieces: Piece[]; x: number }[] = [];
    let x = 0;
    for (const word of pieces(para)) {
      const w = word.reduce((n, p) => n + measure(p), 0);
      if (line.length && x + w > width) {
        lines.push(line);
        line = [];
        x = 0;
      }
      let px = x;
      for (const p of word) {
        line.push({ pieces: [p], x: px });
        px += measure(p);
      }
      x = px + space;
    }
    lines.push(line);
    paras.push(lines);
  }
  const lineH = size * 1.12;
  const gap = size * 0.35;
  const height = paras.reduce((n, p) => n + p.length * lineH, 0) + gap * (paras.length - 1);
  return { paras, height, lineH, gap, sym };
}

// ---------- The card ----------

function loadImage(url: string): Promise<HTMLImageElement | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => resolve(img);
    img.onerror = () => resolve(null);
    img.src = url;
  });
}

async function fontsReady() {
  await Promise.all([
    document.fonts.load(`400 30px 'Crimson Pro'`),
    document.fonts.load(`italic 400 30px 'Crimson Pro'`),
    document.fonts.load(`700 30px 'Crimson Pro'`),
    document.fonts.load(`30px Mana`),
  ]).catch(() => {});
}

/** Draws the token; `artUrl` is the card's art crop. */
export async function drawTokenCard(t: TokenCard, artUrl: string, footer: string): Promise<HTMLCanvasElement> {
  await fontsReady();
  const art = await loadImage(artUrl);
  const canvas = document.createElement("canvas");
  canvas.width = W;
  canvas.height = H;
  const ctx = canvas.getContext("2d")!;
  const lr = sides(t);

  // Card shape with rounded corners (transparent outside, like Scryfall's pictures), black border.
  roundRect(ctx, 0, 0, W, H, 34);
  ctx.clip();
  ctx.fillStyle = "#0b0b0b";
  ctx.fillRect(0, 0, W, H);

  // Frame.
  const fx = 34, fy = 34, fw = W - 68, fh = 948;
  roundRect(ctx, fx, fy, fw, fh, 12);
  ctx.fillStyle = split(ctx, lr, FRAME, fx, fx + fw);
  ctx.fill();
  grain(ctx, fx, fy, fw, fh);

  // Name bar and mana cost.
  const bx = 46, bw = W - 92;
  bevelBox(ctx, bx, 44, bw, 60, 14, split(ctx, lr, BAR, bx, bx + bw));
  const syms = symbolsOf(t.mana_cost);
  const d = 40;
  let costLeft = bx + bw - 12;
  for (const s of [...syms].reverse()) {
    drawSymbol(ctx, s, costLeft - d / 2, 74, d, true);
    costLeft -= d + 3;
  }
  const nameRoom = costLeft - (bx + 18) - 10;
  const nameSize = fitFont(ctx, t.name, "700", 46, 26, nameRoom);
  ctx.font = `700 ${nameSize}px ${SERIF}`;
  ctx.fillStyle = "#111";
  ctx.fillText(t.name, bx + 18, 74 + nameSize * 0.33);

  // Art, whole (never cropped): fitted in its box on black.
  const ax = 62, ay = 112, aw = W - 124, ah = 470;
  ctx.fillStyle = "#000";
  ctx.fillRect(ax - 3, ay - 3, aw + 6, ah + 6);
  if (art) {
    const scale = Math.min(aw / art.width, ah / art.height);
    const w = art.width * scale, h = art.height * scale;
    ctx.drawImage(art, ax + (aw - w) / 2, ay + (ah - h) / 2, w, h);
  }

  // "Black" tab under the mana cost (Zombie copies).
  if (t.zombie) {
    ctx.font = `italic 700 24px ${SERIF}`;
    const label = "Black";
    const tw = ctx.measureText(label).width + 26;
    const tx = bx + bw - 14 - tw;
    roundRect(ctx, tx, 100, tw, 34, 9);
    ctx.fillStyle = "#151413";
    ctx.fill();
    ctx.strokeStyle = "rgba(255,255,255,0.45)";
    ctx.lineWidth = 2;
    ctx.stroke();
    ctx.fillStyle = "#f2efe9";
    ctx.fillText(label, tx + 13, 124);
  }

  // Type line, with a colour indicator (the token's colours) in front.
  const ty = 590;
  bevelBox(ctx, bx, ty, bw, 56, 14, split(ctx, lr, BAR, bx, bx + bw));
  let textX = bx + 18;
  if (t.zombie) {
    const cols = t.colors.split("");
    const cx = bx + 34, cy = ty + 28, r = 15;
    cols.forEach((c, i) => {
      ctx.fillStyle = INDICATOR[c] ?? "#999";
      ctx.beginPath();
      ctx.moveTo(cx, cy);
      ctx.arc(cx, cy, r, -Math.PI / 2 + (i * 2 * Math.PI) / cols.length, -Math.PI / 2 + ((i + 1) * 2 * Math.PI) / cols.length);
      ctx.closePath();
      ctx.fill();
    });
    ctx.strokeStyle = "#111";
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(cx, cy, r, 0, Math.PI * 2);
    ctx.stroke();
    textX = cx + r + 12;
  }
  const typeSize = fitFont(ctx, t.type_line, "700", 38, 22, bx + bw - 16 - textX);
  ctx.font = `700 ${typeSize}px ${SERIF}`;
  ctx.fillStyle = "#111";
  ctx.fillText(t.type_line, textX, ty + 28 + typeSize * 0.33);

  // Text box.
  const xx = 62, xy = 656, xw = W - 124, xh = 300;
  ctx.fillStyle = "rgba(0,0,0,0.5)";
  ctx.fillRect(xx - 3, xy - 3, xw + 6, xh + 6);
  ctx.fillStyle = split(ctx, lr, TEXTBOX, xx, xx + xw);
  ctx.fillRect(xx, xy, xw, xh);
  const pad = 16;
  const room = xh - 2 * pad - (t.pt ? 14 : 0);
  let size = 36;
  let lay = layoutText(ctx, t.text, size, xw - 2 * pad);
  while (size > 18 && lay.height > room) {
    size -= 1;
    lay = layoutText(ctx, t.text, size, xw - 2 * pad);
  }
  let y = xy + pad + Math.max(0, (room - lay.height) / 2) + size * 0.85;
  ctx.fillStyle = "#111";
  for (const para of lay.paras) {
    for (const line of para) {
      for (const { pieces: [p], x } of line) {
        if (p.sym) {
          drawSymbol(ctx, p.sym, xx + pad + x + lay.sym / 2, y - size * 0.3, lay.sym, false);
        } else {
          ctx.font = `${p.italic ? "italic " : ""}400 ${size}px ${SERIF}`;
          ctx.fillStyle = "#111";
          ctx.fillText(p.text!, xx + pad + x, y);
        }
      }
      y += lay.lineH;
    }
    y += lay.gap;
  }

  // Power and toughness.
  if (t.pt) {
    const pw = 124, ph = 60, px = W - 46 - pw, py = 930;
    bevelBox(ctx, px, py, pw, ph, 14, BAR[lr[1]]);
    ctx.font = `700 46px ${SERIF}`;
    ctx.fillStyle = "#111";
    ctx.textAlign = "center";
    ctx.fillText(t.pt, px + pw / 2, py + ph / 2 + 15);
    ctx.textAlign = "left";
  }

  // Credits in the bottom border.
  ctx.fillStyle = "#f2efe9";
  ctx.font = `700 21px ${SERIF}`;
  ctx.fillText(t.artist ? `Illus. ${t.artist}` : "", 48, 1012);
  ctx.font = `italic 400 20px ${SERIF}`;
  ctx.textAlign = "right";
  ctx.fillText(footer, W - 48, 1012);
  ctx.textAlign = "left";
  return canvas;
}

export const footerFor = (zombie: boolean) => (zombie ? "Token · Ratadrabik of Urborg" : "Copy token");

export function toPng(canvas: HTMLCanvasElement): Promise<Blob> {
  return new Promise((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("could not draw"))), "image/png"));
}
