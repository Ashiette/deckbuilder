<script lang="ts">
  // A bottom sheet on the phone, a centred dialog on the PC, above the bars (portal). Tap outside closes.
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n";
  import { untrack } from "svelte";
  import { portal } from "$lib/portal";
  import { backable } from "$lib/back";
  import { dragClose } from "$lib/dragclose";

  let { onclose, label, children, width = 480 }: { onclose: () => void; label: string; children: Snippet; width?: number } = $props();
  // Android's back gesture closes the sheet, not the app.
  $effect(() => untrack(() => backable(() => onclose())));
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div use:portal>
  <button class="shade" onclick={onclose} aria-label={t.common.close}></button>
  <div class="sheet" use:dragClose={onclose} role="dialog" aria-modal="true" aria-label={label} style:--w="{width}px">
    <div class="grab"></div>
    {@render children()}
  </div>
</div>

<style>
  .shade {
    position: fixed;
    inset: 0;
    z-index: 50;
    background: rgba(0, 0, 0, 0.45);
    border: none;
    border-radius: 0;
    padding: 0;
  }
  .sheet {
    position: fixed;
    z-index: 51;
    left: 0;
    right: 0;
    bottom: 0;
    max-height: 88vh;
    overflow-y: auto;
    border-radius: calc(24px * var(--rp)) calc(24px * var(--rp)) 0 0;
    background: linear-gradient(180deg, var(--bg2), var(--bg) 70%);
    border-top: 1px solid var(--edge);
    padding: 0 16px calc(16px + env(safe-area-inset-bottom));
    color: var(--text);
    overscroll-behavior: contain;
    animation: rise 200ms ease;
  }
  @keyframes rise {
    from {
      transform: translateY(40%);
      opacity: 0.4;
    }
  }
  .grab {
    width: 40px;
    height: 4px;
    border-radius: 2px;
    background: var(--muted);
    opacity: 0.5;
    margin: 10px auto 12px;
  }
  @media (min-width: 900px) {
    .sheet {
      left: 50%;
      right: auto;
      bottom: auto;
      top: 50%;
      transform: translate(-50%, -50%);
      width: var(--w);
      animation: none;
      border-radius: calc(22px * var(--rp));
      border: 1px solid var(--edge);
      padding-top: 16px;
    }
    .grab {
      display: none;
    }
  }
</style>
