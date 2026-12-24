<script lang="ts">
  // Search everywhere (the app bar's search; Ctrl K on the PC): cards the app knows (owned first), decks
  // (by name or commander), boxes, opponents. Arrows and Enter work on the PC; Escape or Back closes.
  import { cn } from "$lib/cardnames.svelte";
  import { onMount, untrack } from "svelte";
  import { t } from "$lib/i18n";
  const tm = t.misc;
  import SearchIcon from "@lucide/svelte/icons/search";
  import X from "@lucide/svelte/icons/x";
  import Package from "@lucide/svelte/icons/package";
  import User from "@lucide/svelte/icons/user";
  import { portal } from "$lib/portal";
  import { backable } from "$lib/back";
  import { swipeBack } from "$lib/pager";
  import { cardImage, searchAll, type SearchResults } from "$lib/api";

  export type Hit =
    | { kind: "card"; id: string }
    | { kind: "deck"; id: number }
    | { kind: "box"; id: number; name: string }
    | { kind: "profile"; id: number };

  let { onclose, onopen }: { onclose: () => void; onopen: (h: Hit) => void } = $props();

  let query = $state("");
  let res = $state<SearchResults | null>(null);
  let input: HTMLInputElement | undefined = $state();
  let cursor = $state(0);
  let searched = ""; // the query `res` answers
  $effect(() => untrack(() => backable(() => onclose())));
  onMount(() => input?.focus());

  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const q = query;
    clearTimeout(timer);
    timer = setTimeout(async () => {
      res = q.trim() ? await searchAll(q).catch(() => null) : null;
      searched = q;
      cursor = 0;
    }, 120);
  });

  // Every result in screen order, for the keyboard.
  const flat = $derived<Hit[]>(
    res
      ? [
          ...res.decks.map((d) => ({ kind: "deck" as const, id: d.id })),
          ...res.cards.map((c) => ({ kind: "card" as const, id: c.oracle_id })),
          ...res.boxes.map((b) => ({ kind: "box" as const, id: b.id, name: b.name })),
          ...res.profiles.map((p) => ({ kind: "profile" as const, id: p.id })),
        ]
      : [],
  );
  const at = (kind: Hit["kind"], id: string | number) => flat.findIndex((h) => h.kind === kind && h.id === id);
  function key(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
    else if (e.key === "ArrowDown") (cursor = Math.min(flat.length - 1, cursor + 1)), e.preventDefault();
    else if (e.key === "ArrowUp") (cursor = Math.max(0, cursor - 1)), e.preventDefault();
    else if (e.key === "Enter") enter();
  }
  // Enter typed before the results came: search now, then open the first.
  async function enter() {
    if (searched !== query) {
      clearTimeout(timer);
      res = query.trim() ? await searchAll(query).catch(() => null) : null;
      searched = query;
      cursor = 0;
    }
    if (flat[cursor]) onopen(flat[cursor]);
  }
  const empty = $derived(res && !flat.length);
</script>

<div class="shade" use:portal onclick={onclose} role="presentation"></div>
<div class="search" use:portal use:swipeBack={onclose} role="dialog" aria-label={tm.search}>
  <div class="field glass">
    <SearchIcon size={20} />
    <input bind:this={input} bind:value={query} onkeydown={key} placeholder={tm.searchPlaceholder} type="search" enterkeyhint="search" />
    <button class="close" onclick={onclose} aria-label={t.common.close}><X size={20} /></button>
  </div>

  <div class="results">
    {#if res}
      {#if res.decks.length}
        <h4>{tm.decks}</h4>
        {#each res.decks as d (d.id)}
          <button class="hit" class:on={flat[cursor]?.kind === "deck" && flat[cursor]?.id === d.id} onmouseenter={() => (cursor = at("deck", d.id))} onclick={() => onopen({ kind: "deck", id: d.id })}>
            {#if d.scryfall_id}<img src={cardImage(d.scryfall_id, "art_crop")} alt="" />{:else}<span class="ph"></span>{/if}
            <span class="txt"><strong>{d.name}</strong><small class="muted">{d.commander ? cn(d.commander) : tm.noCommander} · {tm.nCards(d.cards)}</small></span>
          </button>
        {/each}
      {/if}
      {#if res.cards.length}
        <h4>{tm.cards}</h4>
        {#each res.cards as c (c.oracle_id)}
          <button class="hit" class:on={flat[cursor]?.kind === "card" && flat[cursor]?.id === c.oracle_id} onmouseenter={() => (cursor = at("card", c.oracle_id))} onclick={() => onopen({ kind: "card", id: c.oracle_id })}>
            {#if c.scryfall_id}<img src={cardImage(c.scryfall_id, "art_crop")} alt="" loading="lazy" />{:else}<span class="ph"></span>{/if}
            <span class="txt"><strong>{cn(c.name, c.oracle_id)}</strong><small class="muted">{c.type_line}</small></span>
            <small class:owned={c.owned > 0} class="muted">{c.owned ? tm.owned(c.owned) : tm.notOwned}</small>
          </button>
        {/each}
      {/if}
      {#if res.boxes.length}
        <h4>{tm.boxes}</h4>
        {#each res.boxes as b (b.id)}
          <button class="hit" class:on={flat[cursor]?.kind === "box" && flat[cursor]?.id === b.id} onmouseenter={() => (cursor = at("box", b.id))} onclick={() => onopen({ kind: "box", id: b.id, name: b.name })}>
            <span class="ph icon"><Package size={20} /></span>
            <span class="txt"><strong>{b.name}</strong><small class="muted">{tm.nCards(b.cards)}</small></span>
          </button>
        {/each}
      {/if}
      {#if res.profiles.length}
        <h4>{tm.opponents}</h4>
        {#each res.profiles as p (p.id)}
          <button class="hit" class:on={flat[cursor]?.kind === "profile" && flat[cursor]?.id === p.id} onmouseenter={() => (cursor = at("profile", p.id))} onclick={() => onopen({ kind: "profile", id: p.id })}>
            <span class="ph icon"><User size={20} /></span>
            <span class="txt"><strong>{p.name}</strong><small class="muted">{p.is_me ? tm.you : tm.opponent}</small></span>
          </button>
        {/each}
      {/if}
      {#if empty}<p class="muted none">Nothing matches “{query}”. Cards the app has never seen are found from the Build tab's search.</p>{/if}
    {:else}
      <p class="muted none">{tm.searchHint}</p>
    {/if}
  </div>
</div>

<style>
  .shade {
    position: fixed;
    inset: 0;
    z-index: 90;
    background: rgba(0, 0, 0, 0.55);
  }
  .search {
    position: fixed;
    z-index: 91;
    inset: 0;
    display: flex;
    flex-direction: column;
    padding: calc(12px + env(safe-area-inset-top)) 12px 0;
    background: var(--bg);
    color: var(--text);
  }
  .field {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 4px 4px 16px;
    border-radius: 999px;
    color: var(--muted);
  }
  .field input,
  .field input:focus {
    outline: none;
    box-shadow: none;
    border: none;
    background: none;
  }
  input {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    outline: none;
    color: var(--text);
    font: inherit;
    font-size: 17px;
    padding: 10px 0;
  }
  .close {
    background: none;
    border: none;
    color: var(--muted);
    padding: 8px;
    cursor: pointer;
  }
  .results {
    flex: 1;
    overflow-y: auto;
    padding: 4px 2px calc(20px + env(safe-area-inset-bottom));
  }
  h4 {
    margin: 16px 4px 6px;
    font-size: 13px;
    color: var(--muted);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .hit {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 8px;
    background: none;
    border: none;
    border-radius: 12px;
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }
  .hit.on {
    background: color-mix(in srgb, var(--a1) 16%, transparent);
  }
  .hit img,
  .ph {
    width: 56px;
    height: 40px;
    border-radius: 8px;
    object-fit: cover;
    flex: none;
    background: var(--edge);
  }
  .ph.icon {
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .txt strong {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .txt small {
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .owned {
    color: #4cc38a;
  }
  .none {
    padding: 20px 6px;
  }
  @media (min-width: 900px) {
    .search {
      inset: 10vh auto auto 50%;
      transform: translateX(-50%);
      width: 640px;
      max-height: 75vh;
      padding: 12px;
      border-radius: 22px;
      box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5);
    }
  }
</style>
