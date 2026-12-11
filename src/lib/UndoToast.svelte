<script lang="ts">
  // "<what happened> · Undo", above everything (sheets included), for a few seconds after an action.
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import { portal } from "$lib/portal";
  import { runUndo, undoState } from "$lib/undo.svelte";
</script>

{#if undoState.offer || undoState.done}
  <div class="toast" use:portal role="status">
    {#if undoState.offer}
      <span>{undoState.offer.label}</span>
      <button onclick={runUndo}><Undo2 size={16} /> Undo</button>
    {:else}
      <span>{undoState.done}</span>
    {/if}
  </div>
{/if}

<style>
  .toast {
    position: fixed;
    z-index: 300;
    left: 50%;
    transform: translateX(-50%);
    bottom: calc(96px + env(safe-area-inset-bottom));
    max-width: min(94vw, 520px);
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 6px 6px 6px 18px;
    border-radius: 999px;
    background: var(--text);
    color: var(--bg);
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.35);
    animation: up 180ms ease;
  }
  .toast:not(:has(button)) {
    padding: 10px 18px;
  }
  span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 14px;
  }
  button {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: none;
    border-radius: 999px;
    padding: 8px 14px;
    background: var(--a1);
    color: var(--on-accent);
    font-weight: 700;
    cursor: pointer;
  }
  @media (min-width: 900px) {
    .toast {
      bottom: 28px;
    }
  }
  @keyframes up {
    from {
      transform: translate(-50%, 20px);
      opacity: 0;
    }
  }
</style>
