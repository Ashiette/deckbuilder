<script lang="ts">
  // A deck's picture: its commander's, or both partners' side by side. The page gives the size and the shape, with
  // rules on `:is(img, art-pair)` (the halves' own style is in app.css).
  import { cardImage, type Commander } from "$lib/api";

  let { of, lazy = false, name, class: cls, el = $bindable() }: { of: Commander[]; lazy?: boolean; /** For the transitions between screens. */ name?: string; class?: string; el?: HTMLElement } = $props();
</script>

{#if of.length > 1}
  <art-pair bind:this={el} class={cls} style:view-transition-name={name}>{#each of.slice(0, 2) as c (c.oracle_id)}<img src={cardImage(c.scryfall_id, "art_crop")} alt="" loading={lazy ? "lazy" : undefined} draggable="false" />{/each}</art-pair>
{:else if of.length}
  <img bind:this={el} class={cls} src={cardImage(of[0].scryfall_id, "art_crop")} alt="" loading={lazy ? "lazy" : undefined} draggable="false" style:view-transition-name={name} />
{/if}
