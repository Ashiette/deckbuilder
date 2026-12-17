<script lang="ts">
  // The bracket hexagon: fixed "soft solid" colours, never themed (OPEN-QUESTIONS, Decided).
  // Drawn as an SVG shape, not a clipped box: screen transitions take snapshots that can lose a clip-path
  // (the hexagon flashed square while a deck opened). `name`: its view-transition name, so it can move
  // from a deck's row into the deck's header like the art.
  import { t } from "$lib/i18n";
  let { n, size = 34, name }: { n: number; size?: number; name?: string } = $props();
  const COLORS = ["#5fb894", "#5aa6cf", "#c9a95e", "#c98a5e", "#c46a78"];
</script>

<svg
  class="hex"
  width={size}
  height={Math.round(size * 1.12)}
  viewBox="0 0 100 112"
  role="img"
  aria-label={t.misc.bracket(n)}
  style:view-transition-name={name}
>
  <title>Bracket {n}</title>
  <polygon points="50,0 100,28 100,84 50,112 0,84 0,28" fill={COLORS[Math.min(Math.max(n, 1), 5) - 1]} />
  <text x="50" y="58" text-anchor="middle" dominant-baseline="central">{n}</text>
</svg>

<style>
  .hex {
    display: inline-block;
    flex: none;
    vertical-align: middle;
  }
  text {
    fill: #1b1b22;
    font-weight: 700;
    font-size: 49px;
    font-family: inherit;
  }
</style>
