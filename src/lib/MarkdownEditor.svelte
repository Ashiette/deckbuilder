<script lang="ts">
  // A note field that speaks Markdown (deck notes, game notes): buttons for bold, italic, a list and a
  // heading around the selection, and Write / Preview. Mana symbols like {G} or {T} show as icons.
  import Bold from "@lucide/svelte/icons/bold";
  import { t } from "$lib/i18n";
  const tdi = t.deckImport;
  import Italic from "@lucide/svelte/icons/italic";
  import List from "@lucide/svelte/icons/list";
  import Heading from "@lucide/svelte/icons/heading";
  import { markdown } from "$lib/markdown";

  let {
    value = $bindable(""),
    rows = 4,
    placeholder = "",
    oninput,
  }: { value?: string; rows?: number; placeholder?: string; oninput?: () => void } = $props();

  let area: HTMLTextAreaElement | undefined = $state();
  let preview = $state(false);

  /** Wraps the selection (or a placeholder word) in `before` / `after`. */
  function wrap(before: string, after: string, empty: string) {
    if (!area) return;
    const { selectionStart: a, selectionEnd: b } = area;
    const inner = value.slice(a, b) || empty;
    value = value.slice(0, a) + before + inner + after + value.slice(b);
    changed(a + before.length, a + before.length + inner.length);
  }
  /** Puts `prefix` at the start of every selected line (or the current one). */
  function lines(prefix: string) {
    if (!area) return;
    const { selectionStart: a, selectionEnd: b } = area;
    const start = value.lastIndexOf("\n", a - 1) + 1;
    const block = value.slice(start, b).split("\n").map((l) => (l.startsWith(prefix) ? l : prefix + l)).join("\n");
    value = value.slice(0, start) + block + value.slice(b);
    changed(start + block.length, start + block.length);
  }
  function changed(from: number, to: number) {
    oninput?.();
    requestAnimationFrame(() => {
      area?.focus();
      area?.setSelectionRange(from, to);
    });
  }
</script>

<div class="md-editor">
  <div class="bar">
    {#if !preview}
      <button type="button" onclick={() => wrap("**", "**", "bold")} aria-label={tdi.bold} title={tdi.bold}><Bold size={16} /></button>
      <button type="button" onclick={() => wrap("*", "*", "italic")} aria-label={tdi.italic} title={tdi.italic}><Italic size={16} /></button>
      <button type="button" onclick={() => lines("- ")} aria-label={tdi.list} title={tdi.list}><List size={16} /></button>
      <button type="button" onclick={() => lines("## ")} aria-label={tdi.heading} title={tdi.heading}><Heading size={16} /></button>
    {/if}
    <span class="tabs">
      <button type="button" class:on={!preview} onclick={() => (preview = false)}>{tdi.write}</button>
      <button type="button" class:on={preview} onclick={() => (preview = true)}>{tdi.preview}</button>
    </span>
  </div>
  {#if preview}
    <div class="preview md">
      {#if value.trim()}{@html markdown(value)}{:else}<p class="muted">{tdi.nothingYet}</p>{/if}
    </div>
  {:else}
    <textarea bind:this={area} bind:value {rows} {placeholder} oninput={() => oninput?.()}></textarea>
  {/if}
</div>

<style>
  .md-editor {
    border: 1px solid var(--edge);
    border-radius: calc(14px * var(--rp));
    overflow: hidden;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 4px;
    border-bottom: 1px solid var(--edge);
  }
  .bar > button {
    background: none;
    border: none;
    color: var(--muted);
    padding: 6px 8px;
    border-radius: calc(8px * var(--rs));
    cursor: pointer;
  }
  .tabs {
    margin-left: auto;
    display: flex;
    gap: 2px;
  }
  .tabs button {
    background: none;
    border: none;
    color: var(--muted);
    padding: 4px 10px;
    border-radius: var(--r-pill);
    font-size: 13px;
    cursor: pointer;
  }
  .tabs button.on {
    background: color-mix(in srgb, var(--a1) 20%, transparent);
    color: var(--text);
  }
  textarea,
  textarea:focus {
    display: block;
    width: 100%;
    box-sizing: border-box;
    border: none;
    border-radius: 0;
    outline: none;
    box-shadow: none;
    background: none;
    color: var(--text);
    font: inherit;
    padding: 10px 12px;
    resize: vertical;
  }
  .preview {
    padding: 4px 12px;
    min-height: 3em;
  }
  .preview :global(h1),
  .preview :global(h2),
  .preview :global(h3) {
    font-size: 16px;
    margin: 8px 0 4px;
  }
  .preview :global(p),
  .preview :global(ul),
  .preview :global(ol) {
    margin: 6px 0;
  }
  .preview :global(ul),
  .preview :global(ol) {
    padding-left: 20px;
  }
</style>
