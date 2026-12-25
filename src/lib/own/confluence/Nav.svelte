<script lang="ts">
  // One drop holds the five pages: a tap (or a finger moved up from it) splits it. Sideways, it changes page.
  import { Tween } from "svelte/motion";
  import { BACK, backable } from "$lib/back";
  import { t } from "$lib/i18n";
  import { stillMotion } from "$lib/prefs.svelte";
  import type { NavProps } from "../own.svelte";
  import { clamp, finger, out } from "../tools";
  import Goo from "./Goo.svelte";

  let { tabs, at, dragging, go }: NavProps = $props();
  const spread = new Tween(0, { duration: 560, easing: out });
  let open = $state(false);
  let near = $state(-1);
  function set(on: boolean) {
    open = on;
    spread.set(on ? 1 : 0, { duration: stillMotion() ? 0 : on ? 560 : 380 });
  }
  $effect(() => {
    if (open) return backable(() => set(false), BACK.tab + 1);
  });
  let wide = $state(412);
  // The five drops stay inside the screen, their names too.
  const far = $derived(Math.min(150, wide / 2 - 52));
  const place = (i: number) => {
    const a = Math.PI * (0.02 + 0.24 * i), q = clamp(spread.current * 1.35 - Math.abs(i - 2) * 0.09, 0, 1.08);
    return { x: -Math.cos(a) * far * q, y: (-Math.sin(a) * 150 - 40) * q };
  };
  const now = $derived(tabs[Math.round(at)] ?? null);
  // The drop leans the way the pages go.
  const lean = $derived(dragging ? (at - Math.round(at)) * 90 : 0);
  const over = (x: number, y: number) => tabs.findIndex((_, i) => Math.hypot(place(i).x - x, place(i).y - y) < 48);
  const touch = {
    move: (p: { x: number; y: number; dx: number; dy: number }) => {
      if (!open && p.dy < -14 && -p.dy > Math.abs(p.dx)) set(true);
      if (open) near = over(p.x - 37, p.y - 37);
    },
    end: () => {
      if (!open) return;
      const i = near;
      near = -1;
      set(false);
      if (i >= 0) go(tabs[i].id);
    },
    tap: () => set(!open),
  };
</script>

<svelte:window bind:innerWidth={wide} />
{#if open || spread.current > 0.01}<button class="veil" style:opacity={spread.current} onclick={() => set(false)} aria-label={t.own.closePages} tabindex={open ? 0 : -1}></button>{/if}
<div class="base">
  <div class="mid">
    <Goo>
      {#each tabs as tab, i (tab.id)}{@const p = place(i)}<i class:near={near === i} style:transform="translate({p.x}px, {p.y}px)"></i>{/each}
      <i class="main" style:transform="translateX({lean}px) scale({1 + Math.abs(lean) / 300}, {1 - Math.abs(lean) / 400})"></i>
    </Goo>
    {#if open || spread.current > 0.01}
      {#each tabs as tab, i (tab.id)}
        {@const p = place(i)}
        <button class="page-drop" style:transform="translate({p.x}px, {p.y}px)" style:opacity={clamp(spread.current * 2 - 1, 0, 1)} onclick={() => (set(false), go(tab.id))}><tab.icon size={22} /><b>{tab.label}</b></button>
      {/each}
    {/if}
    <button class="drop" use:finger={touch} aria-expanded={open} aria-label="{t.own.pages}{now ? `: ${now.label}` : ''}" onkeydown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), set(!open))} style:transform="translateX({lean}px)">
      {#if now}<now.icon size={22} /><b>{now.label}</b>{/if}
    </button>
  </div>
</div>

<style>
  .base {
    height: calc(92px + env(safe-area-inset-bottom));
    background: linear-gradient(transparent, var(--bg) 55%);
  }
  .mid {
    position: absolute;
    left: 50%;
    bottom: calc(48px + env(safe-area-inset-bottom));
    width: 0;
    height: 0;
  }
  .mid :global(.goo) {
    inset: -260px -206px -60px;
  }
  i {
    left: 174px;
    top: 228px;
    width: 64px;
    height: 64px;
    background: var(--a1);
  }
  i.main {
    left: 169px;
    top: 223px;
    width: 74px;
    height: 74px;
  }
  i.near {
    background: var(--glass);
  }
  .veil {
    position: fixed !important;
    inset: 0;
    z-index: -1;
    background: color-mix(in srgb, var(--bg) 90%, transparent) !important;
  }
  .page-drop,
  .drop {
    position: absolute;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    color: var(--on-accent) !important;
    border-radius: 50% !important;
  }
  .page-drop {
    left: -32px;
    top: -32px;
    width: 64px;
    height: 64px;
  }
  .page-drop b {
    position: absolute;
    top: 66px;
    font-size: 14px;
    color: var(--text);
    white-space: nowrap;
  }
  .drop {
    left: -37px;
    top: -37px;
    width: 74px;
    height: 74px;
    touch-action: none;
  }
  .drop b {
    font-size: 11px;
  }
</style>
