<script lang="ts">
  // Previous and next, for what is turned with a finger: on the PC a click does it as well.
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import ChevronUp from "@lucide/svelte/icons/chevron-up";
  import { t } from "$lib/i18n";
  import { screen } from "$lib/size.svelte";
  let { step, at, n, upright = false, cards = false }: { step: (d: 1 | -1) => void; /** From 0. */ at: number; n: number; upright?: boolean; cards?: boolean } = $props();
</script>

{#if screen.mouse && n > 1}
  <div class="turn" class:upright>
    <button onclick={() => step(-1)} aria-label={cards ? t.own.previousCard : t.own.previous}>{#if upright}<ChevronUp size={22} />{:else}<ChevronLeft size={22} />{/if}</button>
    <span>{at + 1}/{n}</span>
    <button onclick={() => step(1)} aria-label={cards ? t.own.nextCard : t.own.next}>{#if upright}<ChevronDown size={22} />{:else}<ChevronRight size={22} />{/if}</button>
  </div>
{/if}

<style>
  .turn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
  }
  .upright {
    flex-direction: column;
    gap: 6px;
  }
  span {
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  button {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: var(--turn-r, 50%) !important;
    background: var(--glass-strong) !important;
    cursor: pointer;
  }
  button:hover {
    background: var(--fill) !important;
    color: var(--on-accent) !important;
  }
</style>
