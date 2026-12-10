<script lang="ts">
  // Proxies tab: the proxy list. Tick the entries to print now; Print makes an A4 PDF
  // (9 cards a page, 63 × 88 mm, cut marks). The others wait in the list.
  import { onMount } from "svelte";
  import {
    cardImage,
    chooseSavePath,
    keep,
    printProxies,
    proxyList,
    remember,
    removeProxies,
    selectAllProxies,
    updateProxy,
    PROXY_LANGS,
    type ProxyEntry,
    type Sheet,
  } from "$lib/api";

  let entries = $state<ProxyEntry[]>([]);
  let error = $state("");
  let busy = $state(false);
  let message = $state("");
  let printed = $state<Sheet | null>(null);
  let lang = $state<string>(remember("proxyLang", "en"));

  $effect(() => keep("proxyLang", lang));

  async function load() {
    try {
      entries = await proxyList();
      error = "";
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
      const day = new Date().toISOString().slice(0, 10);
      const path = await chooseSavePath(`proxies-${day}.pdf`, "PDF", "pdf");
      if (!path) return;
      message = "Making the PDF (downloading the high-resolution pictures the first time)…";
      printed = await printProxies(path);
      message = `Saved: ${printed.cards} card${printed.cards === 1 ? "" : "s"} on ${printed.pages} page${printed.pages === 1 ? "" : "s"}. Print at 100 % (actual size), not "fit to page".`;
      if (printed.fallback_english.length)
        message += ` In English (no printing in the chosen language): ${printed.fallback_english.join(", ")}.`;
    } catch (e) {
      message = String(e);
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
        <img
          src={cardImage(e.scryfall_id, e.kind === "zombie_copy" || e.kind === "copy_token" ? "art_crop" : "small")}
          alt=""
          loading="lazy"
          class:art={e.kind === "zombie_copy" || e.kind === "copy_token"}
        />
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
    background: #2a2a2f;
    color: inherit;
    border: 1px solid #3a3a40;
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
    background: #e0a526;
    color: #17171a;
    border-color: #e0a526;
  }
  .lang {
    font-size: 0.85rem;
    color: #b9b7b3;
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
    border-bottom: 1px solid #232327;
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
  .what {
    flex: 1;
    min-width: 9rem;
  }
  .name {
    display: block;
  }
  small {
    color: #8b8a88;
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
    color: #e07a6a;
  }
  .message {
    color: #b9b7b3;
  }
  .message button {
    margin-left: 0.5rem;
  }
  .hint {
    color: #8b8a88;
  }
  .error {
    color: #e07a6a;
  }
</style>
