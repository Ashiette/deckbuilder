<script lang="ts">
  // The five pages, a white block on the one shown, and the whole sheet.
  import Grid from "@lucide/svelte/icons/layout-panel-left";
  import { t } from "$lib/i18n";
  import type { NavProps } from "../own.svelte";
  let { tabs, at, dragging, go, whole, sheet }: NavProps = $props();
  const block = $derived(whole ? 5 : at > 4.5 ? 7 : at);
</script>

<div class="bar">
  <i class:dragging style:transform="translateX({block * 100}%)"></i>
  {#each tabs as tab, i (tab.id)}
    <button class:on={Math.round(block) === i} aria-current={Math.round(block) === i ? "page" : undefined} onclick={() => go(tab.id)}><tab.icon size={21} /><b>{tab.label}</b></button>
  {/each}
  <button class:on={whole} aria-pressed={whole} onclick={sheet}><Grid size={21} /><b>{t.own.sheet}</b></button>
</div>

<style>
  .bar {
    position: relative;
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    height: 80px;
    margin-bottom: env(safe-area-inset-bottom);
    overflow: hidden;
    background: var(--bg);
    border-top: 1px solid var(--line-strong);
    padding-bottom: 0;
    box-shadow: 0 40px 0 var(--bg);
  }
  i {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: calc(100% / 6);
    background: var(--fill);
    transition: transform 0.55s cubic-bezier(0.75, 0, 0.1, 1);
  }
  .dragging {
    transition: none;
  }
  button {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    color: var(--muted) !important;
    border-right: 1px solid var(--line) !important;
  }
  b {
    font-size: 11.5px;
    font-weight: 600;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .on {
    color: var(--on-accent) !important;
    transition: color 0.2s 0.2s;
  }
  .on b {
    transform: skewX(-14deg);
  }
</style>
