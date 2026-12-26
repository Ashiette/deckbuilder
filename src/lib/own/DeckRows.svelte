<script lang="ts">
  // The decks by name beside a drawing (tablet, PC): nothing to turn or guess. Pointing at one shows it there.
  import type { Component } from "svelte";
  import type { HomeDeck } from "$lib/api";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import { press } from "$lib/press";
  import Art from "./Art.svelte";
  import { need, recordText } from "./tools";

  let { decks, open, hold, lit = $bindable(null), on = null, compact = false, Thumb }: { decks: HomeDeck[]; open: (id: number) => void; hold: (d: HomeDeck) => void; lit?: number | null; /** The deck shown now. */ on?: number | null; compact?: boolean; Thumb?: Component<{ deck: HomeDeck }> } = $props();
</script>

<div class="deckrows" class:compact>
  {#each decks as d (d.id)}
    {@const n = need(d)}
    <button class:on={on === d.id} aria-current={on === d.id ? "true" : undefined} use:press={() => hold(d)} onclick={() => open(d.id)} onpointerenter={(e) => e.pointerType === "mouse" && (lit = d.id)} onpointerleave={() => (lit = null)} onfocus={() => (lit = d.id)} onblur={() => (lit = null)}>
      {#if Thumb}<Thumb deck={d} />{:else if d.commanders.length}<Art of={d.commanders} lazy />{:else}<i></i>{/if}
      <span class="txt"><strong>{d.name}</strong>{#if !compact}<small>{recordText(d.record)}{#if n.kind !== "here" || d.planned}{" · "}<b class={n.kind}>{n.text}</b>{/if}</small>{/if}</span>
      {#if !compact}<Pips identity={d.color_identity} /><Hex n={d.bracket} size={30} />{/if}
    </button>
  {/each}
</div>

<style>
  .deckrows {
    display: grid;
    gap: 2px 18px;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 330px), 1fr));
  }
  /* Under a drawing: each name whole, as wide as it needs, the rows centred under it. */
  .compact {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
  }
  button {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 68px;
    padding: 6px 10px !important;
    border-radius: var(--row-r, 16px) !important;
    text-align: left;
  }
  .compact button {
    min-height: 50px;
    max-width: 100%;
    gap: 10px;
    padding: 4px 18px 4px 5px !important;
    border: 1px solid var(--line-strong) !important;
    border-radius: var(--row-r, 26px) !important;
    background: var(--bg) !important;
  }
  .compact button:hover {
    border-color: var(--text) !important;
  }
  .on {
    background: var(--glass-strong) !important;
  }
  .compact .on {
    background: var(--fill) !important;
    border-color: transparent !important;
    color: var(--on-accent) !important;
  }
  button > :global(:is(img, art-pair)),
  i {
    width: 52px;
    height: 52px;
    flex: none;
    object-fit: cover;
    border-radius: var(--thumb-r, 50%);
    background: var(--glass);
  }
  .compact :global(:is(img, art-pair)),
  .compact i {
    width: 40px;
    height: 40px;
  }
  .txt {
    flex: 1;
    min-width: 0;
  }
  strong,
  small {
    display: block;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  strong {
    font-weight: 600;
  }
  small {
    font-size: 13.5px;
    color: var(--muted);
  }
  small b {
    font-weight: 600;
  }
</style>
