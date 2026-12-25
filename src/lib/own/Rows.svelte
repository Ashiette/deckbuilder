<script lang="ts">
  // A deck's cards in rows: picture, name, mana, and where the ones that are not here are.
  import { cardImage, type SlotView } from "$lib/api";
  import { cn } from "$lib/cardnames.svelte";
  import ManaCost from "$lib/ManaCost.svelte";
  import { own } from "./own.svelte";
  import { animate, isHere, statusKind, whereIs } from "./tools";

  let { slots, open, enter = null }: { slots: SlotView[]; open: (s: SlotView) => void; enter?: Keyframe | null } = $props();
  let box: HTMLElement | undefined = $state();
  $effect(() => {
    void slots;
    if (enter) [...(box?.children ?? [])].slice(0, 9).forEach((e, i) => animate(e, [enter, {}], { duration: 420, delay: 60 + i * 34 }));
  });
</script>

<div class="ownrows" bind:this={box}>
  {#each slots as s (s.slot_id)}
    <button data-slot={s.slot_id} class:sel={own.slot === s.slot_id} onclick={() => open(s)}>
      <img src={cardImage(s.scryfall_id, "art_crop")} alt="" loading="lazy" />
      <span>{s.qty > 1 ? `${s.qty} ` : ""}{cn(s.name, s.oracle_id)}</span>
      <ManaCost cost={s.mana_cost} />
      {#if !isHere(s)}<b class={statusKind(s)}>{whereIs(s)}</b>{/if}
    </button>
  {/each}
</div>

<style>
  button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 58px;
    text-align: left;
    border-top: var(--row-line, none) !important;
  }
  .sel {
    background: var(--glass-strong) !important;
    box-shadow: inset 3px 0 0 var(--fill);
  }
  img {
    width: var(--thumb-w, 46px);
    height: var(--thumb-h, 46px);
    border-radius: var(--thumb-r, 50%);
    clip-path: var(--thumb-cut, none);
    object-fit: cover;
    flex: none;
  }
  span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  b {
    max-width: 78px;
    font-size: 13.5px;
    font-weight: 600;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
