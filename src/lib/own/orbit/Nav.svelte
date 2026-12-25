<script lang="ts">
  // A dial that holds the pages: turned with the thumb.
  import { Tween } from "svelte/motion";
  import { stillMotion } from "$lib/prefs.svelte";
  import type { NavProps } from "../own.svelte";
  import Stage from "../Stage.svelte";
  import { out } from "../tools";
  import { tick } from "./turner";

  let { tabs, at, dragging, go }: NavProps = $props();
  const R = 330, CY = 362, STEP = 0.262;
  // svelte-ignore state_referenced_locally
  const pos = new Tween(at, { duration: 520, easing: out });
  $effect(() => void pos.set(at, { duration: dragging || stillMotion() ? 0 : 520 }));
</script>

<div class="safe"><Stage height={112}>
  <svg width="412" height="112" fill="none" aria-hidden="true">
    <circle cx="206" cy={CY} r={R + 24} fill="var(--glass)" stroke="var(--line-strong)" />
    <g style:transform="rotate({-pos.current * STEP}rad)" style:transform-origin="206px {CY}px">
      {#each { length: 73 } as _, i (i)}{@const k = i - 24}<line {...tick(206, CY, (k * STEP) / 6, k % 6 ? R + 18 : R + 13, R + 24)} stroke={k % 6 ? "var(--muted)" : "var(--text)"} stroke-width={k % 6 ? 1.1 : 2} />{/each}
    </g>
    <path d="M206 20L199 7H213Z" fill="var(--fill)" />
  </svg>
  {#each tabs as tab, i (tab.id)}
    {@const k = i - pos.current}
    {@const on = Math.abs(k) < 0.5}
    <button class:on aria-current={on ? "page" : undefined} style:left="{206 + Math.sin(k * STEP) * (R - 18)}px" style:top="{CY - Math.cos(k * STEP) * (R - 18)}px" style:transform="rotate({k * STEP}rad)" style:visibility={Math.abs(k) > 2.7 ? "hidden" : undefined} onclick={() => go(tab.id)}><tab.icon size={21} />{tab.label}</button>
  {/each}
  <!-- Pages turned out of sight, for a finger as for a screen reader. -->
  {#each [[-1, 14], [1, 398]] as const as [d, x] (d)}
    {@const far = tabs[Math.round(at) + 3 * d]}
    {#if far}<button class="far" style:left="{x}px" onclick={() => go(far.id)} aria-label={far.label}><i class:l={d < 0}></i></button>{/if}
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
    width: 76px;
    height: 60px;
    margin: -30px -38px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    font-size: 12.5px !important;
    color: var(--muted) !important;
    white-space: nowrap;
  }
  .on {
    color: var(--text) !important;
    font-weight: 700 !important;
  }
  .far {
    top: 92px;
    width: 44px;
    height: 44px;
    margin: -22px;
  }
  .far i {
    border: 5px solid transparent;
    border-left: 8px solid var(--muted);
    border-right: 0;
  }
  .far .l {
    rotate: 180deg;
  }
</style>
