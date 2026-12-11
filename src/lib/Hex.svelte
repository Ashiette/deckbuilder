<script lang="ts">
  // The bracket hexagon: fixed "soft solid" colours, never themed (OPEN-QUESTIONS, Decided).
  let { n, size = 34 }: { n: number; size?: number } = $props();
  const COLORS = ["#5fb894", "#5aa6cf", "#c9a95e", "#c98a5e", "#c46a78"];
</script>

<span
  class="hex"
  style:width="{size}px"
  style:height="{Math.round(size * 1.12)}px"
  style:font-size="{Math.round(size * 0.44)}px"
  style:background={COLORS[Math.min(Math.max(n, 1), 5) - 1]}
  title="Bracket {n}">{n}</span
>

<style>
  .hex {
    display: inline-grid;
    place-items: center;
    flex: none;
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
    color: #1b1b22;
    font-weight: 700;
  }
</style>
