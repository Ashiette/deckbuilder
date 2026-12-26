<script lang="ts">
  // Recon's radar: one point per card of the deck. The lens says where each one lies (lib/recon.ts); when it
  // changes, or when a card is tried in or out, the same points fly to their new places. A finger turns it.
  import { density } from "$lib/size.svelte";
  import { untrack } from "svelte";
  import { away, isLand, TILT, type Chart, type LensId, type Point } from "$lib/recon";
  import { stillMotion } from "$lib/prefs.svelte";
  import { inUse } from "$lib/own/tools";
  import { theme } from "$lib/theme.svelte";

  let {
    chart,
    lens,
    labels,
    lit,
    litSector = -1,
    tried,
    hot = null,
    label,
    onpoint,
    onsector,
    onnothing,
  }: {
    chart: Chart;
    lens: LensId;
    /** One per sector. */
    labels: string[];
    /** The points lit (the others go dark), or null. */
    lit: Set<string> | null;
    litSector?: number;
    /** Oracle ids of the cards being tried in. */
    tried: Set<string>;
    /** The point being read. */
    hot?: string | null;
    label: string;
    onpoint: (p: Point) => void;
    onsector: (i: number) => void;
    onnothing: () => void;
  } = $props();

  const TAU = 2 * Math.PI;
  const clamp = (x: number, a: number, b: number) => Math.max(a, Math.min(b, x));
  type Dot = { point: Point; a: number; r: number; fa: number; fr: number; ta: number; tr: number; gone: boolean };
  let probe: HTMLElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  let w = $state(0);
  let h = $state(0);
  // Everything that moves, outside Svelte's state: drawn once per screen frame.
  const dots = new Map<string, Dot>();
  let spin = -0.4, sweep = 0, tilt = 0, fromTilt = 0, began = -1, sectorsBefore = 0;
  let spots: { x: number; y: number; w: number }[] = [];
  let frame = 0;
  const MOVE = 900;
  const ease = (t: number) => (t < 0.5 ? 4 * t ** 3 : 1 - (-2 * t + 2) ** 3 / 2);

  // A new chart: every point starts for its new place, from where it is now.
  $effect(() => {
    const c = chart, still = stillMotion();
    untrack(() => {
      const now = new Set(c.places.map((p) => p.point.id)), first = !dots.size;
      for (const d of dots.values())
        if (!now.has(d.point.id)) ((d.gone = true), (d.fa = d.a), (d.fr = d.r), (d.ta = d.a), (d.tr = 1.5));
      for (const { point, a, r } of c.places) {
        let d = dots.get(point.id);
        // The first time the points leave the centre; later a new card comes from outside.
        if (!d) dots.set(point.id, (d = { point, a, r: first ? 0 : 1.5, fa: a, fr: 0, ta: a, tr: r, gone: false }));
        d.point = point;
        d.gone = false;
        d.fa = d.a;
        d.fr = d.r;
        d.ta = d.a + ((((a - d.a) % TAU) + TAU + Math.PI) % TAU) - Math.PI;
        d.tr = r;
      }
      fromTilt = tilt || TILT[lens];
      began = still ? -MOVE : performance.now();
      ask();
    });
  });
  // Touched anywhere again, it turns again.
  $effect(() => {
    addEventListener("pointerdown", ask);
    return () => removeEventListener("pointerdown", ask);
  });
  // Anything else that changes what is drawn.
  $effect(() => {
    void [lit, litSector, hot, tried, labels, w, h];
    untrack(ask);
  });

  const big = $derived(w > 480);
  function geometry() {
    const cy = h * 0.515, R = Math.min(w * (big ? 0.4 : 0.345), (h * 0.41) / Math.max(tilt, 0.5));
    return { cx: w / 2, cy, R, at: (a: number, r: number): [number, number] => [w / 2 + Math.cos(a + spin) * r * R, cy + Math.sin(a + spin) * r * R * tilt] };
  }

  // The design's colours, read as the page has them: a canvas knows no CSS variables.
  const NAMES = { text: "--text", mark: "--a1", away: "--danger", ground: "--bg", tried: "--st-here" };
  let ink: Record<keyof typeof NAMES, string>, face = "sans-serif", stale = true;
  $effect(() => {
    void [theme.palette, theme.dark, theme.design];
    untrack(() => ((stale = true), ask()));
  });
  function dip() {
    const css = getComputedStyle(probe!);
    ink = Object.fromEntries(Object.entries(NAMES).map(([k, v]) => ((probe!.style.color = `var(${v})`), [k, css.color]))) as typeof ink;
    face = css.fontFamily;
    stale = false;
  }
  /** It sweeps for a few seconds after the last touch, then rests: turning for ever would keep a PC busy for nothing. */
  const turning = () => !stillMotion() && inUse(8) && !document.documentElement.classList.contains("away");
  function ask() {
    if (!frame && canvas) frame = requestAnimationFrame(draw);
  }
  function draw(time: number) {
    frame = 0;
    const x = canvas?.getContext("2d");
    if (!canvas || !x || !w || !h) return;
    if (stale) dip();
    const still = stillMotion();
    const t = clamp((time - began) / MOVE, 0, 1), k = ease(t);
    tilt = fromTilt + (Math.min(1, TILT[lens] + (big ? 0.16 : 0)) - fromTilt) * k;
    for (const [id, d] of dots) {
      d.a = d.fa + (d.ta - d.fa) * k;
      d.r = d.fr + (d.tr - d.fr) * k;
      if (t === 1 && d.gone) dots.delete(id);
    }
    if (!still) sweep = (time / 1000) * 1.1;
    const px = Math.min(3, density());
    if (canvas.width !== Math.round(w * px) || canvas.height !== Math.round(h * px)) ((canvas.width = Math.round(w * px)), (canvas.height = Math.round(h * px)));
    x.setTransform(px, 0, 0, px, 0, 0);
    x.clearRect(0, 0, w, h);
    const { cx, cy, at } = geometry(), size = big ? 1.5 : 1, n = chart.sectors.length;
    const side = sectorsBefore === n ? 1 : k;
    if (t === 1) sectorsBefore = n;
    x.lineWidth = 1;
    for (let i = 1; i <= 7; i++) {
      x.strokeStyle = ink.text;
      x.globalAlpha = i === 7 ? 0.6 : 0.18;
      x.beginPath();
      for (let j = 0; j <= 90; j++) x.lineTo(...at((j / 90) * TAU, i / 7));
      x.stroke();
    }
    x.globalAlpha = side * 0.24;
    x.strokeStyle = ink.text;
    for (let s = 0; s < n; s++) (x.beginPath(), x.moveTo(cx, cy), x.lineTo(...at((s / n) * TAU, 1)), x.stroke());
    x.globalAlpha = 1;
    if (!still)
      for (let j = 0; j < 24; j++) {
        const a = sweep - j * 0.03;
        x.fillStyle = ink.mark;
        x.globalAlpha = 0.13 * (1 - j / 24);
        (x.beginPath(), x.moveTo(cx, cy), x.lineTo(...at(a, 1)), x.lineTo(...at(a - 0.034, 1)), x.fill());
      }
    x.globalAlpha = k;
    x.strokeStyle = ink.mark;
    x.lineWidth = 1.5;
    for (const g of chart.gaps) (x.beginPath(), x.arc(...at(...g), 3.6 * size, 0, TAU), x.stroke());
    x.lineWidth = 1;
    for (const d of dots.values()) {
      const p = d.point, c = p.card, [X, Y] = at(d.a, d.r);
      // A point brightens as the sweep passes over it.
      const glow = still ? 0.4 : Math.max(0, 1 - ((((sweep - d.a) % TAU) + TAU) % TAU) / 1.6);
      const isLit = lit?.has(p.id);
      const red = lit ? isLit : lens === "cards" ? away(p) : lens === "swaps" ? c.played === null && !c.commander && !isLand(c) : false;
      x.globalAlpha = lit && !isLit ? 0.24 : d.gone ? 1 - k : 1;
      let s = (red ? 3.9 : c.commander ? 5 : 2.6 + glow) * size;
      const full = x.globalAlpha;
      x.fillStyle = red ? (away(p) ? ink.away : ink.mark) : ink.text;
      if (red) ((x.globalAlpha = full * 0.18), x.beginPath(), x.arc(X, Y, (8 + glow * 4) * size, 0, TAU), x.fill(), (x.globalAlpha = full));
      else x.globalAlpha = full * (0.62 + glow * 0.38);
      if (tried.has(c.oracle)) ((x.fillStyle = ink.tried), (x.globalAlpha = full), (s = 4.6 * size));
      else if (lens === "curve" && isLand(c)) ((x.globalAlpha *= 0.55), (s = 2 * size));
      x.beginPath();
      if (c.commander) x.rect(X - s, Y - s, 2 * s, 2 * s);
      else x.arc(X, Y, s, 0, TAU);
      x.fill();
    }
    x.globalAlpha = side;
    x.font = `${big ? 14 : 12}px ${face}`;
    spots = [];
    for (let s = 0; s < n; s++) {
      const [tx, ty] = at(((s + 0.5) / n) * TAU, 1.1), text = labels[s] ?? "", tw = x.measureText(text).width;
      const X = clamp(tx - (tx > cx + 40 ? 0 : tx < cx - 40 ? tw : tw / 2), 4, w - tw - 4), Y = clamp(ty + (ty > cy + 20 ? 11 : ty < cy - 20 ? -2 : 4), 12, h - 4);
      spots.push({ x: X, y: Y, w: tw });
      x.lineWidth = 4;
      x.strokeStyle = ink.ground;
      x.strokeText(text, X, Y);
      x.fillStyle = s === litSector ? ink.mark : ink.text;
      x.fillText(text, X, Y);
    }
    x.globalAlpha = 1;
    const target = hot ? dots.get(hot) : null;
    if (target) {
      // The sight: four corners around the card being read.
      const [X, Y] = at(target.a, target.r), q = 13;
      x.strokeStyle = ink.mark;
      x.lineWidth = 2;
      for (const [sx, sy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) (x.beginPath(), x.moveTo(X + sx * q, Y + sy * (q - 8)), x.lineTo(X + sx * q, Y + sy * q), x.lineTo(X + sx * (q - 8), Y + sy * q), x.stroke());
    }
    if (t < 1 || turning()) ask();
  }
  $effect(() => () => {
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
  });

  // ---------- The finger: turns the radar, or taps a point or a sector's name ----------
  let from: { x: number; y: number; angle: number; spin: number; far: boolean } | null = null;
  const place = (e: PointerEvent) => {
    const b = canvas!.getBoundingClientRect(), k = w / b.width;
    return { x: (e.clientX - b.left) * k, y: (e.clientY - b.top) * k };
  };
  const angle = (p: { x: number; y: number }) => {
    const g = geometry();
    return Math.atan2((p.y - g.cy) / tilt, p.x - g.cx);
  };
  function down(e: PointerEvent) {
    const p = place(e);
    from = { ...p, angle: angle(p), spin, far: false };
    canvas!.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!from) return;
    const p = place(e);
    if (Math.hypot(p.x - from.x, p.y - from.y) > 7) from.far = true;
    if (from.far) ((spin = from.spin + angle(p) - from.angle), ask());
  }
  function up(e: PointerEvent) {
    const was = from;
    from = null;
    if (!was || was.far || e.type !== "pointerup") return;
    const s = spots.findIndex((q) => was.x > q.x - 8 && was.x < q.x + q.w + 8 && Math.abs(was.y - q.y + 4) < 18);
    if (s >= 0) return onsector(s);
    const { at } = geometry();
    let best: Point | null = null, near = 24;
    for (const d of dots.values()) {
      if (d.gone) continue;
      const [X, Y] = at(d.a, d.r), far = Math.hypot(X - was.x, Y - was.y) - (lit?.has(d.point.id) ? 8 : 0);
      if (far < near) ((near = far), (best = d.point));
    }
    if (best) onpoint(best);
    else onnothing();
  }
</script>

<div class="radar" bind:clientWidth={w} bind:clientHeight={h}>
  <!-- svelte-ignore a11y_no_interactive_element_to_noninteractive_role -->
  <canvas data-nodrag bind:this={canvas} style:width="{w}px" style:height="{h}px" role="img" aria-label={label} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}></canvas>
  <i bind:this={probe} hidden></i>
</div>

<style>
  .radar {
    position: relative;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }
  canvas {
    position: absolute;
    inset: 0;
    display: block;
    touch-action: var(--radar-touch, none);
    cursor: grab;
  }
</style>
