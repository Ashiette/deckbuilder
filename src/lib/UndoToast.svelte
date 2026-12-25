<script lang="ts">
  // "<what happened> · Undo", above everything (sheets included), for a few seconds after an action.
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import { t } from "$lib/i18n";
  const tm = t.misc;
  import { portal } from "$lib/portal";
  import { dismissUndo, runUndo, undoState } from "$lib/undo.svelte";

  // A sideways swipe puts the toast away: it follows the finger, and goes if moved far or flicked.
  let dx = $state(0);
  let dragging = $state(false);
  let start: { x: number; y: number; t: number } | null = null;
  let sideways: boolean | null = null;
  function down(e: TouchEvent) {
    const t = e.touches[0];
    start = { x: t.clientX, y: t.clientY, t: performance.now() };
    sideways = null;
  }
  function move(e: TouchEvent) {
    if (!start) return;
    const t = e.touches[0];
    const x = t.clientX - start.x;
    const y = t.clientY - start.y;
    if (sideways === null && Math.abs(x) + Math.abs(y) > 8) sideways = Math.abs(x) > Math.abs(y);
    if (sideways) {
      e.preventDefault();
      dragging = true;
      dx = x;
    }
  }
  function up() {
    if (!start) return;
    const speed = Math.abs(dx) / Math.max(1, performance.now() - start.t);
    start = null;
    dragging = false;
    if (Math.abs(dx) > 90 || (Math.abs(dx) > 30 && speed > 0.5)) {
      dx = Math.sign(dx) * window.innerWidth;
      setTimeout(() => {
        dismissUndo();
        dx = 0;
      }, 160);
    } else dx = 0;
  }
  function nonPassive(node: HTMLElement) {
    node.addEventListener("touchmove", move, { passive: false });
    return { destroy: () => node.removeEventListener("touchmove", move) };
  }
</script>

{#if undoState.offer || undoState.done}
  <div
    class="toast"
    class:dragging
    use:portal
    use:nonPassive
    role="status"
    ontouchstart={down}
    ontouchend={up}
    ontouchcancel={up}
    style:translate="{dx}px 0"
    style:opacity={1 - Math.min(0.8, Math.abs(dx) / 300)}
  >
    {#if undoState.offer}
      <span>{undoState.offer.label}</span>
      <button onclick={runUndo}><Undo2 size={16} /> {tm.undo}</button>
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
    border-radius: var(--r-pill);
    background: var(--text);
    color: var(--bg);
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.35);
    animation: up 180ms ease;
    transition:
      translate 160ms ease,
      opacity 160ms ease;
    touch-action: pan-y;
  }
  .toast.dragging {
    transition: none;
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
    border-radius: var(--r-pill);
    padding: 8px 14px;
    background: var(--f1);
    color: var(--on-accent);
    font-weight: 700;
    cursor: pointer;
  }
  @media (min-width: 900px) {
    .toast {
      bottom: 28px;
    }
  }
  /* Above the selection bar while several items are being chosen. */
  :global(body.picking) .toast {
    bottom: calc(200px + env(safe-area-inset-bottom));
  }
  @keyframes up {
    from {
      transform: translate(-50%, 20px);
      opacity: 0;
    }
  }
</style>
