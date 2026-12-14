<script lang="ts">
  import { prefs } from "$lib/prefs.svelte";
  // Lists › Proxies (round 39): the proxy list in panels (Cards, Tokens, Copies, Ratadrabik copies), each
  // with a box ticking or unticking the whole panel. Make the PDF prints the ticked entries on A4 (9 cards
  // a page, 63 × 88 mm, cut marks); the others wait in the list. Beside the list (tablet, PC): the sheet as
  // it will print, page by page. "Remove ticked" empties what is ticked. Keys: ↑ ↓ entry, Enter its picture (← → the others), Space tick, + − how many, Del remove, P make the PDF, Esc.
  import { onMount } from "svelte";
  import Printer from "@lucide/svelte/icons/printer";
  import Trash from "@lucide/svelte/icons/trash-2";
  import Check from "@lucide/svelte/icons/check";
  import Minus from "@lucide/svelte/icons/minus";
  import Plus from "@lucide/svelte/icons/plus";
  import X from "@lucide/svelte/icons/x";
  import Languages from "@lucide/svelte/icons/languages";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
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
  import { onDataChanged } from "$lib/undo.svelte";
  import { swipeAway } from "$lib/swipeaway";
  import { screen } from "$lib/size.svelte";
  import { tabActive } from "$lib/tabs";
  import { forList, reveal, stepIn } from "$lib/listkeys";
  import ListPanes from "$lib/ListPanes.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";

  let { shown = true, oncount }: { shown?: boolean; oncount?: (n: number) => void } = $props();
  const active = tabActive();

  let entries = $state<ProxyEntry[]>([]);
  let loaded = $state(false);
  let error = $state("");
  let busy = $state(false);
  let message = $state("");
  let printed = $state<Sheet | null>(null);
  // The language for new proxies: Settings › Proxies, also changed here.
  const lang = $derived(prefs.proxyLang);

  // Copy tokens are drawn here (tokenCard.ts): picture per entry kind + card, as a PNG.
  const isDrawn = (e: ProxyEntry) => e.kind === "zombie_copy" || e.kind === "copy_token";
  const keyOf = (e: ProxyEntry) => `${e.kind}/${e.scryfall_id}`;
  const drawings = new Map<string, Promise<Blob>>();
  let previews = $state<Record<string, string>>({});
  // The picture sheet: the entry opened (its place in the list); swipe or ← → for the others.
  let big = $state<number | null>(null);
  const pictureOf = (e: ProxyEntry) => (isDrawn(e) ? (previews[keyOf(e)] ?? cardImage(e.scryfall_id, "large")) : cardImage(e.scryfall_id, "large"));

  function drawing(e: ProxyEntry): Promise<Blob> {
    const key = keyOf(e);
    if (!drawings.has(key)) {
      const p = (async () => {
        // The token painter (and its fonts) loads the first time a copy token is drawn.
        const [{ drawTokenCard, footerFor, toPng }, data] = await Promise.all([import("$lib/tokenCard"), tokenCardData(e.kind, e.scryfall_id)]);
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
    loaded = true;
  }
  onMount(load);
  onMount(() => onDataChanged(load));

  async function change(e: ProxyEntry, c: { qty?: number; selected?: boolean; lang?: string }) {
    await updateProxy(e.id, c);
    await load();
  }
  async function tickMany(list: ProxyEntry[], on: boolean) {
    for (const e of list) if (e.selected !== on) await updateProxy(e.id, { selected: on });
    await load();
  }
  const remove = async (e: ProxyEntry) => (await removeProxies([e.id]), load());
  // Removes every ticked entry (Tick all first to empty the list); Undo brings them back.
  async function removeTicked() {
    const n = ticked.length;
    await removeProxies(ticked.map((e) => e.id));
    message = `${n} entr${n === 1 ? "y" : "ies"} removed from the proxy list.`;
    await load();
  }

  const ticked = $derived(entries.filter((e) => e.selected));
  const cards = $derived(ticked.reduce((n, e) => n + e.qty * e.faces, 0));
  const pages = $derived(Math.ceil(cards / 9));
  $effect(() => void (loaded && oncount?.(cards)));

  const SECTIONS: { kind: ProxyEntry["kind"]; name: string }[] = [
    { kind: "card", name: "Cards" },
    { kind: "token", name: "Tokens" },
    { kind: "copy_token", name: "Copies" },
    { kind: "zombie_copy", name: "Ratadrabik copies" },
  ];
  const sections = $derived(SECTIONS.map((s) => ({ ...s, rows: entries.filter((e) => e.kind === s.kind) })).filter((s) => s.rows.length));
  const flat = $derived(sections.flatMap((s) => s.rows));

  function sub(e: ProxyEntry) {
    const parts: string[] = [];
    if (e.kind === "token") parts.push("official token");
    if (e.kind === "copy_token") parts.push("copy, not legendary");
    if (e.kind === "zombie_copy") parts.push("Zombie 2/2 copy");
    if (e.faces > 1) parts.push("two faces");
    if (e.deck_name) parts.push(`for ${e.deck_name}`);
    return parts.join(" · ");
  }

  // The sheet as it will print: the ticked entries in the list's order, each copy (and back face) a cell.
  type Cell = { src: string; drawn: boolean };
  const cells = $derived.by(() => {
    const out: Cell[] = [];
    for (const e of ticked) {
      for (let i = 0; i < e.qty; i++) {
        if (isDrawn(e)) out.push({ src: previews[keyOf(e)] ?? cardImage(e.scryfall_id, "art_crop"), drawn: true });
        else {
          out.push({ src: cardImage(e.scryfall_id, "normal"), drawn: false });
          if (e.faces > 1) out.push({ src: cardImage(e.scryfall_id, "normal", true), drawn: false });
        }
      }
    }
    return out;
  });
  let page = $state(0);
  $effect(() => {
    if (page > 0 && page >= pages) page = Math.max(0, pages - 1);
  });

  async function print() {
    if (busy || !cards) return;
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
      if (sheet.fallback_english.length) message += ` In English (no printing in the chosen language): ${sheet.fallback_english.join(", ")}.`;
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

  // The entry chosen with the keys (tick, how many, remove).
  let focusId = $state<number | null>(null);
  const focus = $derived(entries.find((e) => e.id === focusId) ?? null);
  function keys(e: KeyboardEvent) {
    if (!shown || !active()) return;
    if (e.key === "Escape") {
      if (big === null && !document.querySelector("[role=dialog]")) focusId = null;
      return;
    }
    if (!forList(e)) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const next = stepIn(flat, focus, e.key === "ArrowDown" ? 1 : -1);
      if (next) (focusId = next.id), reveal(`[data-proxy="${next.id}"]`);
    } else if (e.key.toLowerCase() === "p") print();
    else if (!focus) return;
    else if (e.key === " ") (e.preventDefault(), change(focus, { selected: !focus.selected }));
    else if (e.key === "Enter") big = flat.indexOf(focus);
    else if (e.key === "+" || e.key === "=") change(focus, { qty: focus.qty + 1 });
    else if ((e.key === "-" || e.key === "_") && focus.qty > 1) change(focus, { qty: focus.qty - 1 });
    else if (e.key === "Delete" || e.key === "Backspace") remove(focus);
  }
</script>

<svelte:window onkeydown={keys} />

{#snippet makeButtons(wide: boolean)}
  <button class="primary make" disabled={busy || cards === 0} onclick={print}>
    <Printer size={17} />
    {cards ? `Make the PDF · ${cards} card${cards === 1 ? "" : "s"}, ${pages} page${pages === 1 ? "" : "s"}` : "Tick cards to print"}
  </button>
  {#if printed}
    {#if wide}
      <button class="pill gone" onclick={removePrinted}><Trash size={15} /> Remove printed from the list</button>
    {:else}
      <button class="round gone" onclick={removePrinted} aria-label="Remove the printed entries from the list"><Trash size={18} /></button>
    {/if}
  {/if}
{/snippet}

{#snippet pane()}
  <div class="preview">
    <div class="phead">
      <span>Print preview</span>
      {#if pages > 1}
        <span class="pages">
          <button class="plain" disabled={page === 0} onclick={() => page--} aria-label="Previous page"><ChevronLeft size={16} /></button>
          page {page + 1} of {pages}
          <button class="plain" disabled={page >= pages - 1} onclick={() => page++} aria-label="Next page"><ChevronRight size={16} /></button>
        </span>
      {/if}
    </div>
    <div class="a4">
      {#each cells.slice(page * 9, page * 9 + 9) as c, i (page * 9 + i)}
        <img src={c.src} alt="" class:drawn={c.drawn} />
      {/each}
    </div>
    <p class="muted note">A4 · 63 × 88 mm · cut marks · pictures never altered{lang !== "en" ? " · shown in English here" : ""}</p>
    <div class="paneacts">{@render makeButtons(true)}</div>
  </div>
{/snippet}

{#snippet list()}
  <div class="top">
    <label class="lang">
      <Languages size={15} /> New proxies in
      <select bind:value={prefs.proxyLang}>
        {#each PROXY_LANGS as l}<option value={l}>{l.toUpperCase()}</option>{/each}
      </select>
    </label>
    {#if entries.length}
      <button class="pill" onclick={() => selectAllProxies(true).then(load)}>Tick all</button>
      <button class="pill" onclick={() => selectAllProxies(false).then(load)}>Untick all</button>
      {#if ticked.length}
        <button class="pill danger" onclick={removeTicked}><Trash size={14} /> Remove ticked ({ticked.length})</button>
      {/if}
    {/if}
  </div>
  {#if message}<button class="msg" onclick={() => (message = "")}>{message}</button>{/if}
  {#if error}<p class="error">{error}</p>{/if}
  {#if loaded && !entries.length && !error}
    <p class="lnote">
      The list is empty. Add cards from a card's details ("Add to proxy list"), a deck ("Add missing cards", or "Zombie copies" for
      Ratadrabik of Urborg) or a deck's tokens (Stats tab).
    </p>
  {/if}

  {#each sections as s (s.kind)}
    {@const on = s.rows.filter((e) => e.selected)}
    {@const all = on.length === s.rows.length}
    <div class="lpanel">
      <div class="lhead">
        <span class="ltt">
          <b>{s.name}</b>
          <small>{on.reduce((n, e) => n + e.qty, 0)} of {s.rows.reduce((n, e) => n + e.qty, 0)} ticked</small>
        </span>
        <button
          class="chk"
          class:on={on.length > 0}
          class:some={on.length > 0 && !all}
          onclick={() => tickMany(s.rows, !all)}
          aria-label={all ? `Untick all ${s.name}` : `Tick all ${s.name}`}
        >
          {#if all}<Check size={16} />{:else if on.length}<Minus size={16} />{/if}
        </button>
      </div>
      {#each s.rows as e (e.id)}
        <div class="lrow" class:sel={focusId === e.id} class:off={!e.selected} data-proxy={e.id} use:swipeAway={() => remove(e)}>
          <button class="chk" class:on={e.selected} onclick={() => change(e, { selected: !e.selected })} aria-label="Print this">
            {#if e.selected}<Check size={16} />{/if}
          </button>
          {#if isDrawn(e)}
            <button class="thumb" onclick={() => (big = flat.indexOf(e))} aria-label="Show the token">
              <img loading="lazy" decoding="async" src={previews[keyOf(e)] ?? cardImage(e.scryfall_id, "art_crop")} alt="" />
            </button>
          {:else}
            <button class="thumb" onclick={() => (big = flat.indexOf(e))} aria-label="Show the card">
              <img src={cardImage(e.scryfall_id, "small")} alt="" loading="lazy" />
            </button>
          {/if}
          <span class="lt"><span>{e.name}</span><small>{sub(e)}</small></span>
          {#if e.kind === "card"}
            <select class="tag" value={e.lang} onchange={(ev) => change(e, { lang: (ev.currentTarget as HTMLSelectElement).value })} aria-label="Language">
              {#each PROXY_LANGS as l}<option value={l}>{l.toUpperCase()}</option>{/each}
            </select>
          {/if}
          <span class="stepper">
            <button disabled={e.qty <= 1} onclick={() => change(e, { qty: e.qty - 1 })} aria-label="One less"><Minus size={14} /></button>
            <b>{e.qty}</b>
            <button onclick={() => change(e, { qty: e.qty + 1 })} aria-label="One more"><Plus size={14} /></button>
          </span>
          {#if !screen.finger}
            <button class="del" onclick={() => remove(e)} aria-label="Remove"><X size={15} /></button>
          {/if}
        </div>
      {/each}
    </div>
  {/each}
  {#if entries.length}
    <p class="lnote foot">Swipe an entry sideways to remove it.</p>
  {/if}
  {#if !screen.panes && entries.length}
    <div class="bottom">{@render makeButtons(false)}</div>
  {/if}
{/snippet}

<ListPanes {list} {pane} />

{#if big !== null}<CardDetailView oracleId="" pictures={flat.map(pictureOf)} start={big} onclose={() => (big = null)} />{/if}

<style>
  .pill.danger {
    color: var(--danger);
  }
  .top {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .lang {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--muted);
  }
  select {
    background: var(--glass-strong);
    color: var(--text);
    border: 1px solid var(--edge);
    border-radius: 999px;
    padding: 5px 10px;
    font: inherit;
    font-size: 13px;
  }
  select.tag {
    appearance: none;
    -webkit-appearance: none;
    text-align: center;
    border-radius: 6px;
    padding: 2px 6px;
    font-size: 11px;
    color: var(--muted);
    flex: none;
  }
  .lrow.off .lt,
  .lrow.off .thumb {
    opacity: 0.55;
  }
  .thumb {
    flex: none;
    background: none;
    border: none;
    padding: 0;
    display: flex;
  }
  .thumb img {
    width: 40px;
    height: 56px;
    object-fit: cover;
    object-position: top;
    border-radius: 4px;
  }
  .del {
    background: none;
    border: none;
    padding: 4px;
    color: var(--muted);
    flex: none;
  }
  .msg {
    display: block;
    margin: 10px 4px 0;
    background: none;
    border: none;
    padding: 0;
    text-align: left;
    color: var(--win);
    font-size: 13px;
  }
  .error {
    color: var(--danger);
  }
  .foot {
    margin-bottom: 16px;
  }
  @media (max-width: 420px) {
    .lrow .stepper button {
      width: 24px;
    }
    .lrow {
      gap: 8px;
    }
  }
  .bottom {
    position: sticky;
    bottom: calc(var(--bottom-h, 0px) + 12px + env(safe-area-inset-bottom));
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 8px 0;
    z-index: 3;
  }
  .make {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: 48px;
    font-size: 15px;
    border-radius: 999px;
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.35);
  }
  .round.gone {
    width: 48px;
    height: 48px;
    background: var(--bg2);
  }
  .preview {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 100%;
    box-sizing: border-box;
  }
  .phead {
    display: flex;
    align-items: center;
    font-size: 18px;
  }
  .phead > span:first-child {
    flex: 1;
  }
  .pages {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    font-size: 13px;
    color: var(--muted);
  }
  .plain {
    background: none;
    border: none;
    padding: 2px;
    color: inherit;
    display: grid;
  }
  /* As big as the pane allows: its width, or the height left under the title and above the buttons
     (the pane is the page's height minus about 260 px of title, note, buttons and margins). */
  .a4 {
    width: min(100%, max(220px, calc((var(--page-h, 100dvh) - 270px) * 210 / 297)));
    align-self: center;
    background: #fff;
    border-radius: 6px;
    aspect-ratio: 210 / 297;
    padding: 9% 8%;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 2.5%;
    align-content: start;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
  }
  .a4 img {
    width: 100%;
    aspect-ratio: 63 / 88;
    object-fit: cover;
    border-radius: 3px;
    outline: 1px dashed #bbb;
    outline-offset: 2px;
  }
  .a4 img.drawn {
    object-fit: contain;
    background: #222;
  }
  .note {
    font-size: 12.5px;
    text-align: center;
    margin: 0;
  }
  .paneacts {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .pill.gone {
    justify-content: center;
    padding: 9px 14px;
    font-size: 14px;
  }
</style>
