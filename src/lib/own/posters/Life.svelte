<script lang="ts">
  // The orange goes to whoever's turn it is; the commander's picture lies along the foot.
  import { cardImage } from "$lib/api";
  import type { LifeProps } from "../own.svelte";
  import { onLife } from "../tools";
  let { life, art, active }: LifeProps = $props();
</script>

<div class="lifeart" use:onLife={{ life, em: 0.42, max: 165 }}><i class:active></i>{#if art}<img src={cardImage(art, "art_crop")} alt="" />{/if}</div>

<style>
  i {
    position: absolute;
    inset: 0;
    background: #ff9d0a;
    clip-path: inset(100% 0 0 0);
    transition: clip-path 0.5s cubic-bezier(0.1, 0.8, 0.1, 1);
  }
  .active {
    clip-path: inset(0);
  }
  img {
    position: absolute;
    left: 10px;
    right: 10px;
    bottom: 58px;
    width: calc(100% - 20px);
    height: 15%;
    border-radius: 10px;
    object-fit: cover;
  }
  :global(.layer[data-own="posters"] .panel > :is(.art, .shade)) {
    display: none;
  }
  :global(.layer[data-own="posters"] .panel.panel) {
    background: #000;
    color: #fff;
    border: 1px solid #ffffff2e;
    border-radius: 18px;
    box-shadow: none;
    transition: color 0.3s;
    padding-bottom: calc(64px + 15%);
  }
  :global(.layer[data-own="posters"] .panel.active) {
    color: #000;
  }
  :global(.layer[data-own="posters"] .panel .life) {
    font-family: "Bebas Neue", sans-serif;
    font-weight: 400;
    font-size: var(--fs, 120px);
    letter-spacing: 0;
    line-height: 0.9;
    color: inherit;
    text-shadow: none;
    min-width: 0;
  }
  :global(.layer[data-own="posters"] .panel .half) {
    color: inherit;
  }
  :global(.layer[data-own="posters"] .panel .delta) {
    font-size: 0.2em;
  }
  :global(.layer[data-own="posters"] .panel.active .delta) {
    color: #000;
    text-shadow: none;
  }
  :global(.layer[data-own="posters"] .panel.active :is(.who, .actions button, .mact button)) {
    background: transparent;
    border-color: #000;
    color: #000;
    opacity: 1;
  }
  :global(.layer[data-own="posters"] .panel.active .who small) {
    opacity: 1;
  }
  :global(.layer[data-own="posters"] .panel.active .turn-pill) {
    background: #000;
    color: #fff;
  }
  :global(.layer[data-own="posters"] .panel .life::before),
  :global(.layer[data-own="posters"] .panel .life::after),
  :global(.layer[data-own="posters"] .panel::before) {
    display: none !important;
  }
</style>
