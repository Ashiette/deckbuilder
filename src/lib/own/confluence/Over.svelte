<script lang="ts">
  // Damage: a drop leaves the attacker's, grows while it is held, and falls into the other player's.
  import { onMount } from "svelte";
  import { buzz } from "$lib/prefs.svelte";
  import type { OverProps } from "../own.svelte";
  let { hit }: OverProps = $props();
  const COLOURS = ["#f2b8c6", "#f3bb90", "#d3ec5f", "#a9d6f2", "#cdbcf4", "#a5e6cb"];
  let drop = $state<{ x: number; y: number; n: number; from: number } | null>(null);
  let layer: HTMLElement | undefined = $state();
  onMount(() => {
    const table = layer!.closest<HTMLElement>(".table")!;
    let start: { x: number; y: number; id: number; seat: number } | null = null, grow: ReturnType<typeof setInterval> | undefined;
    const seatOf = (el: Element | null) => (el?.closest<HTMLElement>("[data-seat]") ? Number(el.closest<HTMLElement>("[data-seat]")!.dataset.seat) : -1);
    const down = (e: PointerEvent) => {
      const el = e.target as Element;
      if (start || !el.closest(".life")) return;
      start = { x: e.clientX, y: e.clientY, id: e.pointerId, seat: seatOf(el) };
    };
    const move = (e: PointerEvent) => {
      if (!start || e.pointerId !== start.id) return;
      if (!drop && Math.hypot(e.clientX - start.x, e.clientY - start.y) > 12) {
        drop = { x: 0, y: 0, n: 1, from: start.seat };
        grow = setInterval(() => drop && drop.n < 99 && (drop.n++, buzz(4)), 260);
      }
      if (drop) ((drop.x = e.clientX), (drop.y = e.clientY));
    };
    const up = (e: PointerEvent) => {
      if (!start || e.pointerId !== start.id) return;
      clearInterval(grow);
      const d = drop, to = e.type === "pointerup" ? seatOf(document.elementFromPoint(e.clientX, e.clientY)) : -1;
      start = drop = null;
      if (d && to >= 0 && to !== d.from) (hit(d.from, to, d.n), buzz(20));
    };
    table.addEventListener("pointerdown", down);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
    return () => {
      clearInterval(grow);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
    };
  });
</script>

<div class="over" bind:this={layer}>
  {#if drop}
    {@const s = 34 + Math.min(40, drop.n) * 3}
    <i style="left:{drop.x - s / 2}px;top:{drop.y - s / 2}px;width:{s}px;height:{s}px;background:{COLOURS[drop.from % 6]}"></i>
    <b style="left:{drop.x - 34}px;top:{drop.y - s / 2 - 56}px">{drop.n}</b>
  {/if}
</div>

<style>
  .over {
    position: fixed;
    inset: 0;
    z-index: 6;
    pointer-events: none;
  }
  i,
  b {
    position: absolute;
  }
  i {
    border-radius: 50%;
  }
  b {
    width: 68px;
    height: 44px;
    border-radius: 22px;
    background: #fff;
    color: #131a4b;
    text-align: center;
    font: 600 24px/44px "Unbounded Variable", Unbounded, sans-serif;
  }
</style>
