<script lang="ts">
  // The five pages: moons on one circle. The one shown is full, the others wane with the distance.
  import { Tween } from "svelte/motion";
  import { stillMotion } from "$lib/prefs.svelte";
  import type { NavProps } from "../own.svelte";
  import Stage from "../Stage.svelte";
  import { clamp, out } from "../tools";
  import Moon from "./Moon.svelte";

  let { tabs, at, dragging, go }: NavProps = $props();
  const R = 420, CY = 452;
  const angle = (i: number) => (i - 2) * 0.2;
  // svelte-ignore state_referenced_locally
  const lamp = new Tween(at, { duration: 620, easing: out });
  $effect(() => void lamp.set(at, { duration: dragging || stillMotion() ? 0 : 620 }));
</script>

<div class="safe"><Stage height={118}>
  <svg width="412" height="118" fill="none" aria-hidden="true"><circle cx="206" cy={CY} r="478" fill="var(--glass)" /><circle cx="206" cy={CY} r={R} stroke="var(--line-strong)" stroke-width="1.5" /></svg>
  {#each tabs as t, i (t.id)}
    {@const full = clamp(1 - Math.abs(i - lamp.current), 0, 1)}
    <button class:on={full > 0.55} aria-current={full > 0.55 ? "page" : undefined} style:left="{206 + Math.sin(angle(i)) * R}px" style:top="{CY - Math.cos(angle(i)) * R}px" onclick={() => go(t.id)}>
      <span class="m" style:transform="scale({i < lamp.current ? -1 : 1}, 1) scale({1 + full * 0.14})"><Moon size={50} share={Math.max(full, 0.06)} fill="moon" shade={0} dots={3.4} /></span>
      <span class="i"><t.icon size={20} /></span>
      <b>{t.label}</b>
    </button>
  {/each}
</Stage></div>

<style>
  /* Above the phone's own strip at the bottom; the drawing goes on under it. */
  .safe {
    padding-bottom: env(safe-area-inset-bottom);
  }
  svg {
    overflow: visible;
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  button {
    position: absolute;
    width: 66px;
    height: 66px;
    margin: -33px;
    display: grid;
    place-items: center;
    color: var(--muted);
    transition: color 0.3s;
  }
  .on {
    color: var(--on-accent);
  }
  .m {
    position: absolute;
    left: 8px;
    top: 8px;
  }
  .i {
    position: relative;
  }
  b {
    position: absolute;
    top: 62px;
    font-size: 12px;
    font-weight: 500;
    color: var(--muted);
    white-space: nowrap;
  }
  .on b {
    color: var(--text);
    font-weight: 700;
  }
</style>
