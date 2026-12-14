<script lang="ts">
  // Lists › Wishlist (rounds 18 and 39): cards to buy. Prices are Scryfall's euro prices (Cardmarket trend).
  // Nothing is sent to Cardmarket: "Open on Cardmarket" opens the card's page in the browser, and the copy
  // and save buttons give a list to paste into a Cardmarket wants list by hand.
  // Panels: Buy first (starred), one per deck, No deck; deck chips keep only some decks. Tap a card for
  // its options (a sheet on the phone, the pane beside the list elsewhere). Keys: ↑ ↓, Enter, S, + −, Del, Esc.
  import { onMount, untrack } from "svelte";
  import Star from "@lucide/svelte/icons/star";
  import Copy from "@lucide/svelte/icons/copy";
  import Download from "@lucide/svelte/icons/download";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import List from "@lucide/svelte/icons/list";
  import CircleAlert from "@lucide/svelte/icons/circle-alert";
  import Check from "@lucide/svelte/icons/check";
  import Minus from "@lucide/svelte/icons/minus";
  import ListChecks from "@lucide/svelte/icons/list-checks";
  import Trash from "@lucide/svelte/icons/trash-2";
  import { Picker } from "$lib/picker.svelte";
  import SelectBar from "$lib/SelectBar.svelte";
  import {
    cardImage,
    chooseSavePath,
    deckList,
    keep,
    remember,
    removeWishes,
    saveText,
    setWishBuyFirst,
    updateWish,
    wishlist,
    wishlistText,
    type HomeDeck,
    type WishEntry,
  } from "$lib/api";
  import { euros } from "$lib/euros";
  import { onDataChanged } from "$lib/undo.svelte";
  import { swipeAway } from "$lib/swipeaway";
  import { screen } from "$lib/size.svelte";
  import { tabActive } from "$lib/tabs";
  import { forList, reveal, stepIn } from "$lib/listkeys";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import ListPanes from "$lib/ListPanes.svelte";
  import Sheet from "$lib/Sheet.svelte";
  import WishCard from "$lib/WishCard.svelte";

  let { shown = true, oncount }: { shown?: boolean; oncount?: (n: number) => void } = $props();
  const active = tabActive();

  let entries = $state<WishEntry[]>([]);
  let decks = $state<HomeDeck[]>([]);
  let loaded = $state(false);
  let error = $state("");
  let message = $state("");
  let detail = $state<string | null>(null);
  let confirmClear = $state(false);
  // Deck chips: the decks left out ("none" = No deck), remembered; a new deck shows.
  type DeckKey = number | "none";
  let hidden = $state<DeckKey[]>(remember("wishHidden", []));
  $effect(() => keep("wishHidden", hidden));
  let folded = $state<string[]>(remember("wishFolded", []));
  $effect(() => keep("wishFolded", folded));

  async function load() {
    try {
      [entries, decks] = await Promise.all([wishlist(), deckList()]);
      error = "";
    } catch (e) {
      error = String(e);
    }
    loaded = true;
  }
  onMount(load);
  onMount(() => onDataChanged(load));

  const keyOf = (e: WishEntry): DeckKey => e.deck_id ?? "none";
  const deckOf = (id: number | null) => decks.find((d) => d.id === id) ?? null;
  const artOf = (d: HomeDeck | null) => (d?.commanders[0]?.scryfall_id ? cardImage(d.commanders[0].scryfall_id, "art_crop") : null);

  // The chips: decks with wished cards (A–Z), then No deck.
  const chips = $derived.by(() => {
    const seen = new Map<DeckKey, string>();
    for (const e of entries) seen.set(keyOf(e), e.deck_name ?? "No deck");
    return [...seen]
      .sort(([a, x], [b, y]) => (a === "none" ? 1 : b === "none" ? -1 : x.localeCompare(y)))
      .map(([key, name]) => ({ key, name, art: key === "none" ? null : artOf(deckOf(key)) }));
  });
  const visible = $derived(entries.filter((e) => !hidden.includes(keyOf(e))));
  const someHidden = $derived(chips.some((c) => hidden.includes(c.key)));
  function toggleChip(k: DeckKey) {
    hidden = hidden.includes(k) ? hidden.filter((x) => x !== k) : [...hidden, k];
  }

  type Section = { key: string; kind: "buy" | "deck" | "none"; name: string; deck: HomeDeck | null; rows: WishEntry[] };
  const sections = $derived.by(() => {
    const out: Section[] = [];
    const buy = visible.filter((e) => e.buy_first);
    if (buy.length) out.push({ key: "buy", kind: "buy", name: "Buy first", deck: null, rows: buy });
    for (const c of chips) {
      const rows = visible.filter((e) => !e.buy_first && keyOf(e) === c.key);
      if (!rows.length) continue;
      out.push(
        c.key === "none"
          ? { key: "none", kind: "none", name: "No deck", deck: null, rows }
          : { key: `d${c.key}`, kind: "deck", name: c.name, deck: deckOf(c.key), rows },
      );
    }
    return out;
  });
  const flat = $derived(sections.filter((s) => !folded.includes(s.key)).flatMap((s) => s.rows));

  const sum = (l: WishEntry[]) => l.reduce((n, e) => n + (e.price ?? 0) * e.qty, 0);
  const qty = (l: WishEntry[]) => l.reduce((n, e) => n + e.qty, 0);
  const allCards = $derived(qty(entries));
  $effect(() => void (loaded && oncount?.(allCards)));
  const unpriced = $derived(visible.filter((e) => e.price == null).length);
  const shownDecks = $derived(chips.filter((c) => !hidden.includes(c.key)).length);
  const bought = $derived(entries.filter((e) => e.owned > 0));

  // The card open: the pane beside the list (the first card when none is chosen), a sheet on the phone.
  let focusId = $state<number | null>(null);
  let lastAt = 0;
  const focus = $derived(entries.find((e) => e.id === focusId) ?? null);
  const paneEntry = $derived(focus ?? (screen.panes ? (flat[0] ?? null) : null));
  const paneAt = $derived(paneEntry ? flat.indexOf(paneEntry) : -1);
  $effect(() => {
    if (paneAt >= 0) lastAt = paneAt;
  });
  // The open card went (removed, or joined another entry): the one now in its place.
  $effect(() => {
    if (focusId != null && loaded && !entries.some((e) => e.id === focusId)) focusId = flat[Math.min(lastAt, flat.length - 1)]?.id ?? null;
  });
  const can = (d: 1 | -1) => paneAt + d >= 0 && paneAt + d < flat.length;
  function step(d: 1 | -1) {
    if (!can(d)) return;
    focusId = flat[paneAt + d].id;
    reveal(`[data-wish="${focusId}"]`);
  }

  const pin = (e: WishEntry) => (e.pinned ? e.scryfall_id : null);
  async function act(what: () => Promise<unknown>, done = "") {
    message = "";
    try {
      await what();
      message = done;
      await load();
    } catch (x) {
      message = String(x);
    }
  }
  const star = (e: WishEntry) => act(() => setWishBuyFirst([e.id], !e.buy_first));

  // Several cards at once: Select (or a whole panel's tick), then Buy first / Not first / Remove.
  const picker = new Picker<number>();
  const picking = $derived(picker.on);
  const visibleIds = $derived(visible.map((e) => e.id));
  $effect(() => {
    const ids = entries.map((e) => e.id);
    if (picker.on) untrack(() => picker.keepOnly(ids));
  });
  const chosenCount = $derived(entries.filter((e) => picker.has(e.id)).reduce((n, e) => n + e.qty, 0));
  const removeChosen = () => {
    const n = chosenCount;
    return act(() => removeWishes([...picker.ids]), `${n} card${n === 1 ? "" : "s"} removed from the wishlist.`).then(() => picker.stop());
  };
  const starChosen = (on: boolean) => act(() => setWishBuyFirst([...picker.ids], on)).then(() => picker.stop());
  const remove = (e: WishEntry) => act(() => removeWishes([e.id]));

  const day = () => new Date().toISOString().slice(0, 10);
  async function copy(ids: number[], what: string) {
    try {
      await navigator.clipboard.writeText(await wishlistText(ids));
      message = `${what} copied: paste it into a Cardmarket wants list (Wants › Add cards from a list).`;
    } catch (e) {
      message = String(e);
    }
  }
  async function save(ids: number[], name: string) {
    try {
      const slug = name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
      const path = await chooseSavePath(`wishlist-${slug}-${day()}.txt`, "Text", "txt");
      if (!path) return;
      await saveText(path, await wishlistText(ids));
      message = "Saved.";
    } catch (e) {
      message = String(e);
    }
  }
  const fold = (k: string) => (folded = folded.includes(k) ? folded.filter((x) => x !== k) : [...folded, k]);

  function sub(e: WishEntry, s: Section) {
    const parts = [e.pinned ? `${e.set_code.toUpperCase()} #${e.collector_number}` : "Any printing"];
    if (s.kind === "buy") parts.push(e.deck_name ? `for ${e.deck_name}` : "no deck");
    if (e.owned) parts.push(`${e.owned} owned`);
    return parts.join(" · ");
  }

  function keys(e: KeyboardEvent) {
    if (!shown || !active()) return;
    if (e.key === "Escape") {
      if (focusId != null && !document.querySelector("[role=dialog], .overlay")) focusId = null;
      return;
    }
    if (!forList(e)) return;
    const cur = paneEntry;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const next = stepIn(flat, focus ?? null, e.key === "ArrowDown" ? 1 : -1);
      if (next) (focusId = next.id), reveal(`[data-wish="${next.id}"]`);
    } else if (!cur) return;
    else if (e.key === "Enter") detail = cur.oracle_id;
    else if (e.key.toLowerCase() === "s") star(cur);
    else if (e.key === "Delete" || e.key === "Backspace") remove(cur);
    else if (e.key === "+" || e.key === "=") act(() => updateWish(cur.id, cur.qty + 1, pin(cur)));
    else if ((e.key === "-" || e.key === "_") && cur.qty > 1) act(() => updateWish(cur.id, cur.qty - 1, pin(cur)));
  }
</script>

<svelte:window onkeydown={keys} />

{#snippet card(e: WishEntry, layout: "sheet" | "pane" | "bleed")}
  <WishCard
    entry={e}
    {decks}
    {layout}
    closable={focusId != null}
    onclose={() => (focusId = null)}
    onchanged={load}
    ondetails={(o) => (detail = o)}
    {can}
    {step}
    keys={screen.size === "pc" && !screen.finger}
  />
{/snippet}

{#snippet pane()}
  {#if paneEntry}
    {@render card(paneEntry, screen.size === "pc" ? "bleed" : "pane")}
  {:else}
    <p class="muted empty-pane">Tap a card for its options.</p>
  {/if}
{/snippet}

{#snippet list()}
  {#if error}
    <p class="error">{error}</p>
  {:else if loaded && !entries.length}
    <p class="muted">
      The wishlist is empty. Add cards from a card's details (“Add to wishlist”), from a deck (“Add missing cards to the
      wishlist”) or from Shopping.
    </p>
  {:else if loaded}
    <div class="lpanel ltotal">
      <span class="lsum">
        <small>
          {someHidden ? `${shownDecks} of ${chips.length} · ${qty(visible)} of ${allCards} cards` : `Everything · ${allCards} card${allCards === 1 ? "" : "s"}`}
        </small>
        <b>{euros(sum(visible))}</b>
        {#if unpriced}<small>{unpriced} without a price</small>{/if}
      </span>
      <button class="pill big" onclick={() => copy(visible.map((e) => e.id), someHidden ? "These cards" : "The wishlist")}
        ><Copy size={16} /> {someHidden ? "Copy these" : "Copy all"}</button
      >
      <button class="lrb" onclick={() => save(visible.map((e) => e.id), someHidden ? "some decks" : "all")} aria-label="Save as a text file"
        ><Download size={16} /></button
      >
      <button class="lrb" class:on={picking} onclick={() => (picking ? picker.stop() : picker.start())} aria-pressed={picking} aria-label="Select several" title="Select several"
        ><ListChecks size={16} /></button
      >
    </div>
    {#if chips.length > 1}
      <div class="dchips">
        <button class="dchip" class:on={!someHidden} onclick={() => (hidden = [])}>All</button>
        {#each chips as c (c.key)}
          <button class="dchip" class:on={someHidden && !hidden.includes(c.key)} class:off={hidden.includes(c.key)} onclick={() => toggleChip(c.key)}>
            {#if c.art}<img decoding="async" src={c.art} alt="" />{/if}{c.name}
          </button>
        {/each}
      </div>
    {/if}
    {#each bought.slice(0, 2) as b (b.id)}
      <p class="lnote alert">
        <CircleAlert size={13} />
        {b.name}: you own {b.owned} now (bought?).
        {#if b.owned < b.qty}
          <button onclick={() => act(() => updateWish(b.id, b.qty - b.owned, pin(b)))}>Lower to {b.qty - b.owned}</button>
        {:else}
          <button onclick={() => remove(b)}>Remove it</button>
        {/if}
      </p>
    {/each}
    {#if bought.length > 2}
      <p class="lnote alert">
        {bought.length - 2} more you own now.
        <button onclick={() => act(() => removeWishes(bought.filter((b) => b.owned >= b.qty).map((b) => b.id)), "Removed.")}
          >Remove those fully owned</button
        >
      </p>
    {/if}
    {#if message}<button class="msg" onclick={() => (message = "")}>{message}</button>{/if}

    {#each sections as s (s.key)}
      {@const open = !folded.includes(s.key)}
      {@const art = artOf(s.deck)}
      <div class="lpanel" class:gold={s.kind === "buy"}>
        <div class="lhead">
          <span class="lic" class:gold-ic={s.kind === "buy"}>
            {#if s.kind === "buy"}<Star size={20} />{:else if art}<img decoding="async" src={art} alt="" />{:else}<List size={18} />{/if}
          </span>
          <button class="ltt plain" onclick={() => fold(s.key)}>
            <b>{s.name}</b>
            <small>
              {qty(s.rows)} card{qty(s.rows) === 1 ? "" : "s"} · {euros(sum(s.rows))}{s.deck?.missing ? ` · ${s.deck.missing} missing${screen.size === "phone" ? "" : " in the deck"}` : ""}
            </small>
          </button>
          <button class="lrb" onclick={() => copy(s.rows.map((e) => e.id), s.name)} aria-label="Copy {s.name}"><Copy size={15} /></button>
          <button class="lrb" onclick={() => save(s.rows.map((e) => e.id), s.name)} aria-label="Save {s.name}"><Download size={15} /></button>
          {#if picking}
            {@const ids = s.rows.map((e) => e.id)}
            {@const all = picker.allOf(ids)}
            {@const some = !all && picker.someOf(ids)}
            <button class="chk" class:on={all || some} class:some onclick={() => picker.setMany(ids, !all)} aria-label={all ? `Unselect ${s.name}` : `Select ${s.name}`}>
              {#if all}<Check size={16} />{:else if some}<Minus size={16} />{/if}
            </button>
          {/if}
          <button class="chev plain" class:shut={!open} onclick={() => fold(s.key)} aria-label={open ? "Fold" : "Unfold"}><ChevronDown size={18} /></button>
        </div>
        {#if open}
          {#each s.rows as e (e.id)}
            <div class="lrow" class:sel={picking ? picker.has(e.id) : screen.panes && paneEntry?.id === e.id} data-wish={e.id} use:swipeAway={() => remove(e)}>
              {#if picking}
                <button class="chk" class:on={picker.has(e.id)} onclick={() => picker.toggle(e.id)} aria-label="Select {e.name}" aria-pressed={picker.has(e.id)}>
                  {#if picker.has(e.id)}<Check size={16} />{/if}
                </button>
              {:else}
                <button class="star plain" class:on={e.buy_first} onclick={() => star(e)} aria-label={e.buy_first ? "Not first" : "Buy first"}
                  ><Star size={19} /></button
                >
              {/if}
              <button class="rowmain plain" onclick={() => (picking ? picker.toggle(e.id) : (focusId = e.id))}>
                <img class="lth" src={cardImage(e.scryfall_id, "art_crop")} alt="" loading="lazy" />
                <span class="lt"><span>{e.name}</span><small>{sub(e, s)}</small></span>
                <span class="lpr">{e.price != null ? euros(e.price) : "–"}<small>×{e.qty}</small></span>
              </button>
            </div>
          {/each}
        {/if}
      </div>
    {/each}
    {#if !sections.length}
      <p class="lnote">No card for the decks chosen. <button onclick={() => (hidden = [])}>Show all</button></p>
    {/if}

    <p class="lnote foot">
      {#if confirmClear}
        <button class="danger" onclick={() => act(() => removeWishes(entries.map((e) => e.id)), "Wishlist emptied.").then(() => (confirmClear = false))}
          >Empty the whole wishlist</button
        >
        · <button onclick={() => (confirmClear = false)}>Keep it</button>
      {:else}
        Star a card to put it in Buy first; swipe a card sideways to remove it, or select several with <ListChecks size={13} />. <button onclick={() => (confirmClear = true)}>Empty the wishlist…</button>
      {/if}
    </p>
  {/if}
{/snippet}

<ListPanes {list} {pane} />

{#if picking && shown}
  <SelectBar {picker} keys={visibleIds}>
    <button onclick={() => starChosen(true)} disabled={!picker.count}><Star size={16} /> Buy first</button>
    <button onclick={() => starChosen(false)} disabled={!picker.count}>Not first</button>
    <button class="danger" onclick={removeChosen} disabled={!picker.count}><Trash size={16} /> Remove</button>
  </SelectBar>
{/if}

{#if !screen.panes && focus}
  <Sheet label={focus.name} onclose={() => (focusId = null)}>
    {@render card(focus, "sheet")}
  </Sheet>
{/if}

{#if detail}
  <CardDetailView
    page="lists"
    oracleId={detail}
    list={[...new Set(flat.map((e) => e.oracle_id))]}
    printingFor={(o) => entries.find((e) => e.oracle_id === o)?.scryfall_id ?? null}
    onclose={() => ((detail = null), load())}
  />
{/if}

<style>
  .plain {
    background: none;
    border: none;
    padding: 0;
    color: inherit;
    text-align: left;
    border-radius: 0;
  }
  .ltt.plain {
    font: inherit;
  }
  .big {
    padding: 9px 14px;
    font-size: 14px;
  }
  .gold-ic {
    color: #e0b64a !important;
  }
  .chev {
    display: grid;
    place-items: center;
    width: 28px;
    color: var(--muted);
    transition: transform 0.2s;
  }
  .chev.shut {
    transform: rotate(-90deg);
  }
  .lrb.on {
    background: linear-gradient(135deg, var(--a1), var(--a2));
    color: var(--on-accent, #fff);
    border-color: transparent;
  }
  .star {
    display: flex;
    color: var(--faint);
    flex: none;
    padding: 4px 0;
  }
  .star.on {
    color: #e0b64a;
  }
  .star.on :global(svg) {
    fill: #e0b64a;
  }
  .rowmain {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: 1;
    min-width: 0;
  }
  .alert {
    color: var(--a1);
    display: flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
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
    margin: 14px 4px 24px;
  }
  .foot .danger {
    color: var(--danger);
  }
  .empty-pane {
    padding: 24px;
    text-align: center;
  }
</style>
