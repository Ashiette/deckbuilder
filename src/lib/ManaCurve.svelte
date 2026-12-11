<script lang="ts">
  // Mana curve: one bar per mana value (7 = 7 or more), stacked by colour in WUBRG order,
  // then multicolour and colourless. Drawn as SVG from the data; tap or hover a bar to read it.
  import { MANA_COLOURS, MANA_NAMES, type CurveBar } from "$lib/api";

  let { bars }: { bars: CurveBar[] } = $props();

  const ORDER = ["W", "U", "B", "R", "G", "M", "C"];
  const W = 320;
  const H = 170;
  const TOP = 18; // room for the totals
  const BOTTOM = 22; // room for the mana values
  const slot = W / 8; // mana values 0 to 7+
  const barW = Math.min(26, slot * 0.6);
  const GAP = 2;

  let picked = $state<number | null>(null);
  let asTable = $state(false);

  const total = (b: CurveBar) => Object.values(b.by_colour).reduce((n, v) => n + v, 0);
  const max = $derived(Math.max(1, ...bars.map(total)));
  const scale = $derived((H - TOP - BOTTOM) / max);
  const present = $derived(ORDER.filter((k) => bars.some((b) => b.by_colour[k])));

  /** Segments of one bar, bottom to top, with a 2px gap between them. */
  function segments(b: CurveBar) {
    const out: { key: string; y: number; h: number; top: boolean }[] = [];
    let y = H - BOTTOM;
    const keys = ORDER.filter((k) => b.by_colour[k]);
    keys.forEach((k, i) => {
      const h = b.by_colour[k] * scale;
      const top = i === keys.length - 1;
      out.push({ key: k, y: y - h, h: top ? h : Math.max(1, h - GAP), top });
      y -= h;
    });
    return out;
  }

  /** A rectangle with its top corners rounded (4px), its base square on the baseline. */
  function topRounded(x: number, y: number, w: number, h: number) {
    const r = Math.min(4, h / 2, w / 2);
    return `M${x},${y + h} V${y + r} Q${x},${y} ${x + r},${y} H${x + w - r} Q${x + w},${y} ${x + w},${y + r} V${y + h} Z`;
  }

  const mvLabel = (mv: number) => (mv === 7 ? "7+" : String(mv));
  const readout = (b: CurveBar) =>
    ORDER.filter((k) => b.by_colour[k])
      .map((k) => `${b.by_colour[k]} ${MANA_NAMES[k].toLowerCase()}`)
      .join(", ");
  const symbol = (k: string) => (k === "M" ? "multicolor" : k.toLowerCase());
</script>

<div class="chart">
  <svg viewBox="0 0 {W} {H}" role="img" aria-label="Mana curve: cards by mana value, stacked by colour">
    <line class="base" x1="0" x2={W} y1={H - BOTTOM} y2={H - BOTTOM} />
    {#each bars as b, i (b.mv)}
      {@const x = i * slot + (slot - barW) / 2}
      {@const t = total(b)}
      <g class:dim={picked !== null && picked !== i}>
        {#each segments(b) as s (s.key)}
          {#if s.top}
            <path class:white={s.key === "W"} d={topRounded(x, s.y, barW, s.h)} fill={MANA_COLOURS[s.key]} />
          {:else}
            <rect class:white={s.key === "W"} {x} y={s.y} width={barW} height={s.h} fill={MANA_COLOURS[s.key]} />
          {/if}
        {/each}
        {#if t}<text class="total" x={x + barW / 2} y={H - BOTTOM - t * scale - 5}>{t}</text>{/if}
        <text class="mv" x={x + barW / 2} y={H - 6}>{mvLabel(b.mv)}</text>
      </g>
      <!-- Hit area: the whole column, wider than the bar. -->
      <rect
        class="hit"
        x={i * slot}
        y="0"
        width={slot}
        height={H}
        role="button"
        tabindex="0"
        aria-label="Mana value {mvLabel(b.mv)}: {t} cards"
        onpointerenter={() => (picked = i)}
        onpointerleave={() => (picked = null)}
        onclick={() => (picked = picked === i ? null : i)}
        onkeydown={(e) => e.key === "Enter" && (picked = i)}
      />
    {/each}
  </svg>

  <p class="readout">
    {#if picked !== null && total(bars[picked])}
      Mana value {mvLabel(bars[picked].mv)}: {total(bars[picked])} cards · {readout(bars[picked])}
    {:else if picked !== null}
      Mana value {mvLabel(bars[picked].mv)}: no cards
    {:else}
      Tap a bar for its colours.
    {/if}
  </p>

  {#if present.length > 1}
    <ul class="legend">
      {#each present as k (k)}
        <li>
          <span class="swatch" style:background={MANA_COLOURS[k]}></span>
          <i class="ms ms-{symbol(k)} ms-cost"></i>
          {MANA_NAMES[k]}
        </li>
      {/each}
    </ul>
  {/if}

  <button class="link" onclick={() => (asTable = !asTable)}>{asTable ? "Hide the table" : "Show as a table"}</button>
  {#if asTable}
    <div class="scroll">
      <table>
        <thead>
          <tr><th>Mana value</th>{#each present as k (k)}<th>{MANA_NAMES[k]}</th>{/each}<th>Total</th></tr>
        </thead>
        <tbody>
          {#each bars as b (b.mv)}
            <tr>
              <td>{mvLabel(b.mv)}</td>
              {#each present as k (k)}<td>{b.by_colour[k] ?? ""}</td>{/each}
              <td>{total(b)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</div>

<style>
  /* White mana on a light background: a darker outline so it shows (round 15). */
  :global(html[data-theme="light"]) .white {
    stroke: #8a7a3a;
    stroke-width: 1;
  }
  .chart {
    max-width: 32rem;
  }
  svg {
    width: 100%;
    height: auto;
    display: block;
  }
  .base {
    stroke: var(--line-strong);
    stroke-width: 1;
  }
  .total {
    fill: var(--text);
    font-size: 11px;
    text-anchor: middle;
  }
  .mv {
    fill: var(--muted);
    font-size: 11px;
    text-anchor: middle;
  }
  .hit {
    fill: transparent;
    cursor: pointer;
    outline: none;
  }
  g {
    transition: opacity 0.12s;
  }
  g.dim {
    opacity: 0.35;
  }
  .readout {
    margin: 0.2rem 0;
    min-height: 1.3em;
    font-size: 0.85rem;
    color: var(--text-soft);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem 0.9rem;
    list-style: none;
    padding: 0;
    margin: 0.3rem 0;
    font-size: 0.8rem;
    color: var(--text-soft);
  }
  .legend li {
    display: flex;
    align-items: center;
    gap: 0.25rem;
  }
  .swatch {
    width: 10px;
    height: 10px;
    border-radius: 2px;
  }
  .link {
    background: none;
    border: none;
    color: var(--muted);
    text-decoration: underline;
    cursor: pointer;
    font: inherit;
    font-size: 0.8rem;
    padding: 0;
  }
  .scroll {
    overflow-x: auto;
  }
  table {
    border-collapse: collapse;
    font-size: 0.8rem;
    margin-top: 0.3rem;
  }
  th,
  td {
    padding: 0.2rem 0.5rem;
    border-bottom: 1px solid var(--line);
    text-align: right;
  }
  th:first-child,
  td:first-child {
    text-align: left;
  }
</style>
