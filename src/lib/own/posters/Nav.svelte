<script lang="ts">
  // The bar says where you are; a tap, and the five pages come as words that fill the screen.
  import X from "@lucide/svelte/icons/x";
  import Menu from "@lucide/svelte/icons/menu";
  import { BACK, backable } from "$lib/back";
  import { t } from "$lib/i18n";
  import type { NavProps } from "../own.svelte";
  let { tabs, at, dragging, go }: NavProps = $props();
  let open = $state(false);
  $effect(() => {
    if (open) return backable(() => void (open = false), BACK.tab + 1);
  });
  const now = $derived(at > 4.5 ? t.nav.settings : (tabs[Math.round(at)]?.label ?? ""));
  const pick = (id: string) => ((open = false), go(id));
</script>

<div class="menu" class:open inert={!open}>
  {#each tabs as tab, i (tab.id)}<button class:on={Math.round(at) === i} style:transition-delay="{i * 35}ms" onclick={() => pick(tab.id)}>{tab.label}</button>{/each}
  <button class="set" onclick={() => pick("settings")}>{t.nav.settings}</button>
</div>
<div class="ground"></div>
<button class="bar" class:open onclick={() => (open = !open)} aria-expanded={open} aria-label="{open ? t.own.closePages : t.own.pages}: {now}">
  <span class="word" style:transform="translateX({dragging ? (Math.round(at) - at) * 160 : 0}px)">{#key now}<b>{now}</b>{/key}</span>
  <i>{#if open}<X size={20} />{:else}<Menu size={20} />{/if}</i>
</button>

<style>
  .ground {
    position: absolute;
    inset: -16px 0 0;
    background: linear-gradient(transparent, var(--bg) 45%);
    pointer-events: none;
  }
  .bar {
    position: relative;
    display: flex;
    align-items: center;
    width: calc(100% - 24px);
    height: 64px;
    margin: 12px 12px calc(12px + env(safe-area-inset-bottom));
    padding: 0 8px 0 20px !important;
    border-radius: 14px !important;
    background: var(--glass) !important;
    overflow: hidden;
  }
  .word {
    flex: 1;
    overflow: hidden;
    text-align: left;
    height: 44px;
  }
  .word b {
    display: block;
    font: 400 42px/50px "Bebas Neue", sans-serif;
    color: var(--a1);
    text-transform: uppercase;
    animation: up 0.5s cubic-bezier(0.1, 0.8, 0.1, 1);
  }
  @keyframes up {
    from {
      transform: translateY(105%);
    }
  }
  :global(html.still) .word b {
    animation: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .word b {
      animation: none;
    }
  }
  .bar.open .word b {
    color: var(--text);
  }
  .bar i {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    border-radius: 10px;
    background: var(--glass-strong);
  }
  .menu {
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    padding-bottom: 80px;
    background: var(--fill);
    clip-path: inset(100% 0 0 0);
    transition: clip-path 0.5s cubic-bezier(0.1, 0.8, 0.1, 1), visibility 0.5s;
    visibility: hidden;
  }
  .menu.open {
    clip-path: inset(0);
    visibility: visible;
  }
  .menu button {
    position: relative;
    display: block;
    padding: 5px 24px !important;
    white-space: nowrap;
    text-align: left;
    color: var(--on-accent) !important;
    font: 400 min(92px, 23vw) / 0.92 "Bebas Neue", sans-serif !important;
    text-transform: uppercase;
    transform: translateX(-60px);
    transition: transform 0.45s cubic-bezier(0.1, 0.8, 0.1, 1);
  }
  .menu.open button {
    transform: none;
  }
  /* The page one is on: a bar at the screen's edge, which takes no room from the word. */
  .menu .on::before {
    content: "";
    position: absolute;
    left: 0;
    top: 50%;
    translate: 0 -54%;
    width: 12px;
    height: 0.7em;
    background: var(--on-accent);
  }
  .menu .set {
    font: 700 18px/48px var(--font) !important;
    text-transform: none;
    padding-left: 28px !important;
  }
</style>
