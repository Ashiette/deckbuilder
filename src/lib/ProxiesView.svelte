<script lang="ts">
  // Proxies tab: the proxy list. Tick the entries to print now; Print makes an A4 PDF
  // (9 cards a page, 63 × 88 mm, cut marks). The others wait in the list.
  import { onDataChanged } from "$lib/undo.svelte";
  import { onMount } from "svelte";
  import {
    cardImage,
    chooseSavePath,
    keep,
    prepareProxies,
    savePreparedProxies,
    proxyList,
    remember,
    removeProxies,
    saveTokenImage,
    selectAllProxies,
    tokenCardData,
    updateProxy,
    PROXY_LANGS,
    type ProxyEntry,
    type Sheet,
  } from "$lib/api";
  import { drawTokenCard, footerFor, toPng } from "$lib/tokenCard";

  let entries = $state<ProxyEntry[]>([]);
  let error = $state("");
  let busy = $state(false);
  let message = $state("");
  let printed = $state<Sheet | null>(null);
  let lang = $state<string>(remember("proxyLang", "en"));

  $effect(() => keep("proxyLang", lang));

  // Copy tokens are drawn here (tokenCard.ts): picture per entry kind + card, as a PNG.
  const isDrawn = (e: ProxyEntry) => e.kind === "zombie_copy" || e.kind === "copy_token";
  const keyOf = (e: ProxyEntry) => `${e.kind}/${e.scryfall_id}`;
  const drawings = new Map<string, Promise<Blob>>();
  let previews = $state<Record<string, string>>({});
  let big = $state<string | null>(null);

  function drawing(e: ProxyEntry): Promise<Blob> {
    const key = keyOf(e);
    if (!drawings.has(key)) {
      const p = (async () => {
        const data = await tokenCardData(e.kind, e.scryfall_id);
        const canvas = await drawTokenCard(data, cardImage(e.scryfall_id, "art_crop"), footerFor(e.kind === "zombie_copy"));
        return toPng(canvas);
      })();
      drawings.set(key, p);
      p.then((b) => (previews = { ...previews, [key]: URL.createObjectURL(b) })).catch(() => drawings.delete(key));
    }
    return drawings.get(key)!;
  }

  async function load() {
    try {
      entries = await proxyList();
      error = "";
      for (const e of entries.filter(isDrawn)) drawing(e);
    } catch (e) {
      error = String(e);
    }
  }
  onMount(load);

  async function change(e: ProxyEntry, c: { qty?: number; selected?: boolean; lang?: string }) {
    await updateProxy(e.id, c);
    await load();
  }

  const ticked = $derived(entries.filter((e) => e.selected));
  const cards = $derived(ticked.reduce((n, e) => n + e.qty * e.faces, 0));
  const pages = $derived(Math.ceil(cards / 9));

  const KIND: Record<string, string> = {
    card: "Card",
    token: "Token",
    zombie_copy: "Zombie copy (Ratadrabik)",
    copy_token: "Copy token",
  };

  async function print() {
    busy = true;
    message = "";
    printed = null;
    try {
      // First make the PDF; only then ask where to save it.
      message = "Making the PDF (downloading the high-resolution pictures the first time)…";
      const done = new Set<string>();
      for (const e of ticked.filter(isDrawn)) {
        if (done.has(keyOf(e))) continue;
        done.add(keyOf(e));
        await saveTokenImage(e.kind, e.scryfall_id, await drawing(e));
      }
      const sheet = await prepareProxies();
      message = "PDF ready: choose where to save it.";
      const day = new Date().toISOString().slice(0, 10);
      const path = await chooseSavePath(`proxies-${day}.pdf`, "PDF", "pdf");
      if (!path) {
        message = "Not saved.";
        return;
      }
      await savePreparedProxies(path);
      printed = sheet;
      message = `Saved: ${sheet.cards} card${sheet.cards === 1 ? "" : "s"} on ${sheet.pages} page${sheet.pages === 1 ? "" : "s"}. Print at 100 % (actual size), not "fit to page".`;
      if (sheet.fallback_english.length)
        message += ` In English (no printing in the chosen language): ${sheet.fallback_english.join(", ")}.`;
    } catch (e) {
      message = `Could not make the PDF: ${e}`;
    } finally {
      busy = false;
    }
  }

  async function removePrinted() {
    if (!printed) return;
    await removeProxies(printed.entry_ids);
    printed = null;
    message = "Printed entries removed from the list.";
    await load();
  }

  async function tickAll(on: boolean) {
    await selectAllProxies(on);
    await load();
  }
  // Undo changed the data: show it again.
  onMount(() => onDataChanged(load));
</script>

<div class="view">
  <div class="bar">
    <button class="primary" disabled={busy || cards === 0} onclick={print}>
      Print {cards} card{cards === 1 ? "" : "s"}{cards ? ` (${pages} page${pages === 1 ? "" : "s"})` : ""}…
    </button>
    <button disabled={busy || !entries.length} onclick={() => tickAll(true)}>Tick all</button>
    <button disabled={busy || !entries.length} onclick={() => tickAll(false)}>Untick all</button>
    <label class="lang">
      New cards in
      <select bind:value={lang}>
        {#each PROXY_LANGS as l}<option value={l}>{l}</option>{/each}
      </select>
    </label>
  </div>
  {#if message}
    <p class="message">
      {message}
      {#if printed}<button onclick={removePrinted}>Remove the printed entries</button>{/if}
    </p>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}

  {#if !entries.length && !error}
    <p class="hint">
      The list is empty. Add cards from a card's detail ("Add to proxy list"), a deck ("Add missing cards",
      or "Zombie copies" for Ratadrabik of Urborg) or a deck's tokens (Stats tab).
    </p>
  {/if}

  <ul>
    {#each entries as e (e.id)}
      <li class:off={!e.selected}>
        <input type="checkbox" checked={e.selected} onchange={() => change(e, { selected: !e.selected })} aria-label="Print this" />
        {#if isDrawn(e)}
          <button class="thumb" onclick={() => (big = previews[keyOf(e)] ?? null)} aria-label="Show the token">
            {#if previews[keyOf(e)]}
              <img src={previews[keyOf(e)]} alt="" />
            {:else}
              <img src={cardImage(e.scryfall_id, "art_crop")} alt="" class="art" />
            {/if}
          </button>
        {:else}
          <img src={cardImage(e.scryfall_id, "small")} alt="" loading="lazy" />
        {/if}
        <div class="what">
          <span class="name">{e.name}</span>
          <small>
            {KIND[e.kind]}{e.kind === "card" || e.kind === "token" ? ` · ${e.set_code} ${e.collector_number}` : ""}{e.faces > 1
              ? " · two faces"
              : ""}{e.deck_name ? ` · for ${e.deck_name}` : ""}
          </small>
        </div>
        <div class="controls">
          <button disabled={e.qty <= 1} onclick={() => change(e, { qty: e.qty - 1 })} aria-label="One less">−</button>
          <span class="qty">{e.qty}</span>
          <button onclick={() => change(e, { qty: e.qty + 1 })} aria-label="One more">+</button>
          {#if e.kind === "card"}
            <select value={e.lang} onchange={(ev) => change(e, { lang: (ev.currentTarget as HTMLSelectElement).value })} aria-label="Language">
              {#each PROXY_LANGS as l}<option value={l}>{l}</option>{/each}
            </select>
          {/if}
          <button class="remove" onclick={async () => (await removeProxies([e.id]), load())} aria-label="Remove">×</button>
        </div>
      </li>
    {/each}
  </ul>
</div>

{#if big}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="overlay" onclick={() => (big = null)}>
    <img src={big} alt="Token preview" />
  </div>
{/if}

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
    margin-bottom: 0.8rem;
  }
  button,
  select {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    padding: 0.4rem 0.7rem;
    font: inherit;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .primary {
    background: var(--a1);
    color: var(--on-accent);
    border-color: var(--a1);
  }
  .lang {
    font-size: 0.85rem;
    color: var(--text-soft);
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.4rem 0;
    border-bottom: 1px solid var(--surface);
    flex-wrap: wrap;
  }
  li.off {
    opacity: 0.55;
  }
  img {
    width: 2.6rem;
    border-radius: 3px;
  }
  img.art {
    width: 3.6rem;
  }
  .thumb {
    padding: 0;
    border: none;
    background: none;
  }
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.8);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 20;
  }
  .overlay img {
    width: auto;
    max-width: 92vw;
    max-height: 92vh;
    border-radius: 0;
  }
  .what {
    flex: 1;
    min-width: 9rem;
  }
  .name {
    display: block;
  }
  small {
    color: var(--muted);
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 0.3rem;
  }
  .controls button {
    padding: 0.25rem 0.6rem;
  }
  .qty {
    min-width: 1.4rem;
    text-align: center;
  }
  .remove {
    color: var(--danger);
  }
  .message {
    color: var(--text-soft);
  }
  .message button {
    margin-left: 0.5rem;
  }
  .hint {
    color: var(--muted);
  }
  .error {
    color: var(--danger);
  }
</style>
