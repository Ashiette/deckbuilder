// What the designs of their own share: moving things, fingers, and a few facts about a deck.
import { untrack } from "svelte";
import type { Game, GameResult, HomeDeck, SlotView } from "$lib/api";
import { t } from "$lib/i18n";
import { stillMotion } from "$lib/prefs.svelte";
import { kind } from "$lib/swaps";
import { scrollBox } from "$lib/tabs";

export const TAU = 2 * Math.PI;
export const clamp = (x: number, a: number, b: number) => Math.max(a, Math.min(b, x));
export const out = (t: number) => 1 - (1 - t) ** 3;
export const inOut = (t: number) => (t < 0.5 ? 4 * t ** 3 : 1 - (-2 * t + 2) ** 3 / 2);
export const EASE = "cubic-bezier(.2,.8,.2,1)";
/** An angle brought between −π and π. */
export const wrap = (a: number) => ((((a + Math.PI) % TAU) + TAU) % TAU) - Math.PI;

/** Runs `f` from 0 to 1. `stop()` leaves it where it is. */
export function tween(ms: number, f: (t: number) => void, ease = out): { done: Promise<void>; stop: () => void } {
  let on = true, end = () => {};
  const done = new Promise<void>((r) => (end = r));
  // Without animations it is there at once. What it reads then is not something the caller depends on.
  if (stillMotion()) (untrack(() => f(1)), end());
  else {
    const t0 = performance.now();
    requestAnimationFrame(function step(now) {
      if (!on) return end();
      const k = clamp((now - t0) / ms, 0, 1);
      f(ease(k));
      if (k < 1) requestAnimationFrame(step);
      else end();
    });
  }
  return { done, stop: () => (on = false) };
}
export function animate(el: Element | null | undefined, frames: Keyframe[], o: KeyframeAnimationOptions): Animation | null {
  if (!el || stillMotion()) return null;
  return el.animate(frames, { easing: EASE, fill: "backwards", ...o });
}
/** Calls `f` with the seconds gone by, every screen frame while `on()`. Otherwise, and while the window is left for
 * another one, nothing is asked of the screen: it only looks again now and then, or at once with `wake()`. */
export function loop(f: (dt: number) => void, on: () => boolean = () => true) {
  let id = 0, last = 0, rest: ReturnType<typeof setTimeout> | undefined;
  const step = (now: number) => {
    if (!on() || document.documentElement.classList.contains("away")) {
      last = 0;
      rest = setTimeout(() => (id = requestAnimationFrame(step)), 300);
      return;
    }
    id = requestAnimationFrame(step);
    if (last) f(Math.min(0.05, (now - last) / 1000));
    last = now;
  };
  const stop = () => (cancelAnimationFrame(id), clearTimeout(rest));
  const wake = () => stillMotion() || (stop(), (id = requestAnimationFrame(step)));
  wake();
  return { stop, wake };
}
/** Something was pressed in the last seconds: what drifts by itself comes to rest when nobody does anything. */
let pressed = 0;
if (typeof window !== "undefined") for (const k of ["pointerdown", "keydown", "wheel"]) window.addEventListener(k, () => (pressed = performance.now()), { capture: true, passive: true });
export const inUse = (seconds = 10) => performance.now() - pressed < seconds * 1000;

/** Plays an entrance when the part appears, and again when its tab (or a deck's sub-tab) is opened by a tap. Never
 * while another sub-tab is shown: a deck's Cards are always there, hidden. */
export function entrance(node: HTMLElement, play: () => void) {
  const page = node.closest(".page"), sub = node.closest(".subpage");
  let last = -1000;
  const again = () => performance.now() - last > 400 && ((last = performance.now()), play());
  const shown = () => (!sub || sub.classList.contains("on")) && again();
  shown();
  page?.addEventListener("pageenter", shown);
  sub?.addEventListener("pageenter", again);
  return { destroy: () => (page?.removeEventListener("pageenter", shown), sub?.removeEventListener("pageenter", again)) };
}

/** From a deck's drawing to a type in the app's list under it (DeckCards.svelte). */
export function toSection(from: Element | null | undefined, key: string) {
  const deck = from?.closest(".deck"), h = deck?.querySelector<HTMLElement>(`[data-sec="${key}"]`), sc = scrollBox(from);
  if (!h) return;
  const bar = [".head", ".pc-row", ".subs"].reduce((n, q) => { const e = deck!.querySelector<HTMLElement>(q); return n + (e && getComputedStyle(e).position === "sticky" ? e.offsetHeight : 0); }, 0);
  sc.scrollTo({ top: sc.scrollTop + h.getBoundingClientRect().top - (sc === document.documentElement ? 0 : sc.getBoundingClientRect().top) - bar - 10, behavior: stillMotion() ? "auto" : "smooth" });
}

/** A place on a drawing 412 wide (Stage.svelte), whatever the screen's width. */
export type Spot = { x: number; y: number };
export type FingerOptions = {
  start?: (p: Spot, e: PointerEvent) => void;
  move?: (p: Spot & { dx: number; dy: number }) => void;
  /** `v`: the last speed, px per frame (16 ms), along x and y. */
  end?: (p: Spot & { dx: number; dy: number; vx: number; vy: number }) => void;
  tap?: (p: Spot, e: PointerEvent) => void;
  hold?: (p: Spot, e: PointerEvent) => void;
};
/** A finger (or the mouse) on something: a drag, a tap, or a long press. Give the node its `touch-action`. */
export function finger(node: HTMLElement, options: FingerOptions) {
  let o = options;
  let s: (Spot & { far: boolean; held: boolean; id: number; last: Spot; t: number; vx: number; vy: number }) | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const at = (e: PointerEvent): Spot => {
    const stage = node.closest<HTMLElement>("[data-stage]") ?? node, b = stage.getBoundingClientRect(), k = b.width / (Number(stage.dataset.stage) || b.width || 1);
    return { x: (e.clientX - b.left) / k, y: (e.clientY - b.top) / k };
  };
  const down = (e: PointerEvent) => {
    if (e.button || s) return;
    const p = at(e);
    s = { ...p, far: false, held: false, id: e.pointerId, last: p, t: e.timeStamp, vx: 0, vy: 0 };
    o.start?.(p, e);
    if (o.hold)
      timer = setTimeout(() => {
        if (s && !s.far) ((s.held = true), o.hold!(p, e));
      }, 480);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  };
  const move = (e: PointerEvent) => {
    if (!s || e.pointerId !== s.id) return;
    const p = at(e), dt = Math.max(1, e.timeStamp - s.t) / 16;
    s.vx = (p.x - s.last.x) / dt;
    s.vy = (p.y - s.last.y) / dt;
    s.last = p;
    s.t = e.timeStamp;
    if (!s.far && Math.hypot(p.x - s.x, p.y - s.y) > 7) ((s.far = true), clearTimeout(timer));
    if (s.far && !s.held) o.move?.({ ...p, dx: p.x - s.x, dy: p.y - s.y });
  };
  const swallow = (e: Event) => (e.stopPropagation(), e.preventDefault());
  const stopClick = () => {
    window.addEventListener("click", swallow, { capture: true, once: true });
    setTimeout(() => window.removeEventListener("click", swallow, true), 60);
  };
  const up = (e: PointerEvent) => {
    if (!s || e.pointerId !== s.id) return;
    const was = s;
    s = null;
    clearTimeout(timer);
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("pointercancel", up);
    if (was.held) return stopClick();
    if (was.far) {
      if (e.type === "pointerup") stopClick();
      o.end?.({ ...was.last, dx: was.last.x - was.x, dy: was.last.y - was.y, vx: was.vx, vy: was.vy });
    } else if (e.type === "pointerup") o.tap?.({ x: was.x, y: was.y }, e);
  };
  node.dataset.finger = ""; // its drags are its own (mouse.ts)
  node.addEventListener("pointerdown", down);
  const noMenu = (e: Event) => o.hold && e.preventDefault();
  node.addEventListener("contextmenu", noMenu);
  return {
    update: (n: FingerOptions) => void (o = n),
    destroy() {
      clearTimeout(timer);
      node.removeEventListener("pointerdown", down);
      node.removeEventListener("contextmenu", noMenu);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
    },
  };
}

// ---------- Decks ----------
export const artOf = (d: HomeDeck) => d.commanders[0]?.scryfall_id ?? null;
/** The most pressing thing about a deck, and the status that colours it. */
export function need(d: HomeDeck): { text: string; kind: "miss" | "other" | "box" | "here" } {
  if (d.planned) return { text: t.recon.planned, kind: "miss" };
  if (d.missing) return { text: t.decks.missing(d.missing), kind: "miss" };
  if (d.other_deck) return { text: t.decks.inOtherDecks(d.other_deck), kind: "other" };
  if (d.in_box) return { text: t.decks.inBox(d.in_box), kind: "box" };
  return { text: t.own.ready, kind: "here" };
}
export const recordText = (r: { games: number; wins: number; losses: number }) => (r.games ? t.own.record(r.wins, r.losses) : t.decks.noGame);
/** Games in a row with the same result, from the latest. */
export const streakOf = (r: GameResult[]) => {
  let n = 0;
  while (n < r.length && r[n] === r[0]) n++;
  return n;
};
export function streakText(r: GameResult[]): string {
  if (!r.length) return t.decks.noGame;
  const n = streakOf(r);
  return n > 1 ? t.home.streak(n, r[0]) : t.own.last[r[0]];
}
/** Each deck's results, the latest first. */
export function resultsByDeck(games: Game[]): (id: number) => GameResult[] {
  const by = new Map<number, GameResult[]>();
  for (const g of [...games].sort((a, b) => b.played_at - a.played_at)) if (g.deck_id !== null) by.set(g.deck_id, [...(by.get(g.deck_id) ?? []), g.result]);
  return (id) => by.get(id) ?? [];
}

// ---------- A deck's cards ----------
export const KINDS = ["Creature", "Instant", "Sorcery", "Artifact", "Enchantment", "Planeswalker", "Battle", "Other", "Land"];
export const isHere = (s: SlotView) => s.status === "here" || s.status === "proxy";
/** The list without the maybeboard, by kind; only the kinds the deck has. */
export function byKind(slots: SlotView[]): { key: string; name: string; slots: SlotView[]; n: number }[] {
  const list = slots.filter((s) => s.board !== "maybe");
  return KINDS.map((key) => {
    const of = list.filter((s) => kind(s.type_line) === key).sort((a, b) => a.cmc - b.cmc || a.name.localeCompare(b.name));
    return { key, name: t.recon.kinds[key], slots: of, n: of.reduce((n, s) => n + s.qty, 0) };
  }).filter((k) => k.n);
}
export const away = (slots: SlotView[]) => slots.filter((s) => s.board !== "maybe" && !isHere(s));
/** Where a card that is not here is, in a word or two. */
export const whereIs = (s: SlotView) => (s.status === "missing" || !s.elsewhere.length ? t.recon.status[s.status] : (s.elsewhere.find((e) => e.kind === "box") ?? s.elsewhere[0]).name);
export const statusKind = (s: SlotView) => ({ here: "here", proxy: "here", in_box: "box", other_deck: "other", missing: "miss" })[s.status];

/** Keeps a drawing `r` px in radius (absolute, over a player's part of the table) centred on the life total: sets
 * `--y`, and `--clear`, the room it needs above and below that line. With `em` (how wide the design's digits are), also
 * `--fs`: the total as large as it fits between − and +, whatever the number of players. */
export type LifeRoom = { r?: number; life?: number; em?: number; max?: number };
export function onLife(node: HTMLElement, o: LifeRoom = {}) {
  const panel = node.closest<HTMLElement>(".panel"), row = panel?.querySelector<HTMLElement>(":scope > .life-row");
  if (!panel || !row) return;
  const set = () => {
    if (o.em) panel.style.setProperty("--fs", `${clamp((row.clientWidth - 60) / (o.em * Math.max(2, String(o.life ?? 0).length)), 20, o.max ?? 96)}px`);
    panel.style.setProperty("--clear", `${Math.max(0, (o.r ?? 0) - row.offsetHeight / 2)}px`);
    node.style.setProperty("--y", `${row.offsetTop + row.offsetHeight / 2}px`);
  };
  const seen = new ResizeObserver(set);
  for (const e of [panel, ...panel.children]) if (e !== node) seen.observe(e);
  set();
  return { update: (to: LifeRoom) => ((o = to), set()), destroy: () => (seen.disconnect(), panel.style.removeProperty("--clear")) };
}
/** Runs an animation to its end and keeps it there (the page cleans up after). */
export const play = (el: Element, frames: Keyframe[], ms: number, easing = EASE) => el.animate(frames, { duration: ms, easing, fill: "both" }).finished;
/** The angle turned round the middle, from `a` to `b`. */
export const turned = (a: Spot, b: Spot) => wrap(Math.atan2(b.y, b.x) - Math.atan2(a.y, a.x));
/** Cards per mana value (1 or less, 2 … 7 or more), lands left out, and their average. */
export function curveOf(slots: SlotView[]) {
  const at = (s: SlotView) => clamp(Math.round(s.cmc), 1, 7) - 1;
  const list = slots.filter((s) => s.board !== "maybe" && kind(s.type_line) !== "Land");
  const bars = Array.from({ length: 7 }, (_, i) => list.filter((s) => at(s) === i).reduce((n, s) => n + s.qty, 0));
  const n = list.reduce((a, s) => a + s.qty, 0);
  return { bars, at, list, average: n ? list.reduce((a, s) => a + s.cmc * s.qty, 0) / n : 0 };
}
/** Where the tab of page `i` is in the top bar (tablet), for a page that comes out of it. */
export function tabSpot(i: number): Spot | null {
  const b = document.querySelectorAll(".pc-top .tabs .tab")[i]?.getBoundingClientRect();
  return b ? { x: b.left + b.width / 2, y: b.top + b.height / 2 } : null;
}
