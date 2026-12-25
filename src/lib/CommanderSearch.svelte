<script lang="ts">
  // Type a commander's name: matches from the offline list of every possible commander.
  import { cn } from "$lib/cardnames.svelte";
  import Search from "@lucide/svelte/icons/search";
  import { t } from "$lib/i18n";
  const tsg = t.sugList;
  import { cardImage, findCommanders, type CommanderRef } from "$lib/api";
  import Pips from "$lib/Pips.svelte";

  let { onpick }: { onpick: (c: CommanderRef) => void } = $props();
  let query = $state("");
  let found = $state<CommanderRef[]>([]);
  let run = 0;

  $effect(() => {
    const q = query;
    if (q.trim().length < 2) {
      found = [];
      return;
    }
    const mine = ++run;
    const t = setTimeout(async () => {
      const list = await findCommanders(q).catch(() => []);
      if (mine === run)
        found = list.slice(0, 8).map((c) => ({ oracle_id: c.oracle_id, name: c.name, scryfall_id: c.scryfall_id, color_identity: c.color_identity }));
    }, 150);
    return () => clearTimeout(t);
  });

  function focus(node: HTMLInputElement) {
    node.focus();
  }
</script>

<div class="search">
  <label class="box"><Search size={16} /><input bind:value={query} placeholder={tsg.commanderName} autocapitalize="off" use:focus /></label>
  {#each found as c (c.oracle_id)}
    <button class="hit" onclick={() => onpick(c)}>
      {#if c.scryfall_id}<img src={cardImage(c.scryfall_id, "art_crop")} alt="" loading="lazy" />{/if}
      <span>{cn(c.name, c.oracle_id)}</span>
      <Pips identity={c.color_identity} size={11} />
    </button>
  {:else}
    {#if query.trim().length >= 2}<p class="hint">{tsg.noCommander}</p>{/if}
  {/each}
</div>

<style>
  .search {
    margin-top: 8px;
    display: grid;
    gap: 4px;
  }
  .box {
    display: flex;
    align-items: center;
    gap: 8px;
    border: 1px solid var(--a1);
    border-radius: calc(12px * var(--rs));
    padding: 0 10px;
    background: var(--glass-strong);
  }
  .box input {
    flex: 1;
    border: none !important;
    background: none !important;
    outline: none;
  }
  .hit {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 10px 0 0;
    overflow: hidden;
    border-radius: calc(10px * var(--rs));
    text-align: left;
  }
  .hit img {
    width: 48px;
    height: 32px;
    object-fit: cover;
  }
  .hit span {
    flex: 1;
    font-size: 14px;
  }
  .hint {
    font-size: 13px;
    margin: 4px 2px;
    color: var(--muted);
  }
</style>
