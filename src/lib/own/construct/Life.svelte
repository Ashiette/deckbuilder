<script lang="ts">
  // A ruler beside the life total: a finger moved up or down changes it. The player whose turn it is inverts.
  import type { LifeProps } from "../own.svelte";
  import { onLife } from "../tools";
  let { life, start }: LifeProps = $props();
  // Past the start, the ruler counts on in the same length.
  const top = $derived(Math.max(1, Math.ceil(life / start)) * start);
  const share = $derived(Math.max(0, Math.min(1, life / top)));
</script>

<div class="lifeart" use:onLife={{ life, em: 0.72, max: 96 }}>
  <div class="ruler">{#each { length: 9 } as _, i (i)}<i style="top:{i * 12.5}%;width:{i % 2 ? 9 : 18}px"></i>{/each}<b style:transform="scaleY({share})"></b><u style:top="{(1 - share) * 100}%"></u></div>
</div>

<style>
  .ruler {
    position: absolute;
    right: 0;
    top: 52px;
    bottom: 66px;
    width: 40px;
  }
  i,
  b,
  u {
    position: absolute;
    right: 0;
  }
  i {
    height: 1px;
    background: currentColor;
  }
  b {
    top: 0;
    bottom: 0;
    width: 5px;
    background: currentColor;
    transform-origin: 50% 100%;
    transition: transform 0.3s cubic-bezier(0.75, 0, 0.1, 1);
  }
  u {
    right: 22px;
    margin-top: -7px;
    border: 7px solid transparent;
    border-left: 12px solid currentColor;
    border-right: 0;
    transition: top 0.3s cubic-bezier(0.75, 0, 0.1, 1);
  }
  :global(.layer[data-own="construct"] .panel > :is(.art, .shade)) {
    display: none;
  }
  :global(.layer[data-own="construct"] .panel.panel) {
    background: #000;
    color: #fff;
    border: 1px solid #ffffff4d;
    box-shadow: none;
    transition: background 0.4s, color 0.4s;
  }
  :global(.layer[data-own="construct"] .panel.active) {
    background: #fff;
    color: #000;
  }
  :global(.layer[data-own="construct"] .panel .life) {
    font-family: "Gasoek One", sans-serif;
    font-size: var(--fs, 60px);
    font-weight: 400;
    letter-spacing: -0.02em;
    color: inherit;
    text-shadow: none;
  }
  :global(.layer[data-own="construct"] .panel .half) {
    color: inherit;
  }
  :global(.layer[data-own="construct"] .panel .life .delta) {
    left: 50%;
    top: 100%;
    margin: 0;
    transform: translateX(-50%);
    font-size: 24px;
  }
  :global(.layer[data-own="construct"] .panel.active .delta) {
    color: #0b6b45;
    text-shadow: none;
  }
  :global(.layer[data-own="construct"] .panel.active .delta.neg) {
    color: #b3202c;
  }
  :global(.layer[data-own="construct"] .panel.active :is(.who, .actions button, .mact button)) {
    background: transparent;
    border-color: #000;
    color: #000;
    opacity: 1;
  }
  :global(.layer[data-own="construct"] .panel.active .who small) {
    opacity: 1;
  }
  :global(.layer[data-own="construct"] .panel.active .turn-pill) {
    background: #000;
    color: #fff;
  }
  :global(.layer[data-own="construct"] .panel .life::before),
  :global(.layer[data-own="construct"] .panel .life::after),
  :global(.layer[data-own="construct"] .panel::before) {
    display: none !important;
  }
</style>
