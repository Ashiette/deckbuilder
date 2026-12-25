<script lang="ts">
  // Full view of one card, in a sheet (phone; a dialog on the PC): its art with name and cost, the whole
  // card on demand, rules text, flavour, the copies owned and where they are, and the decks whose list asks
  // for it. A copy row shows that printing; once chosen it can be made a proxy (or real) or moved.
  import { prefs, type CardPage } from "$lib/prefs.svelte";
  const tcd = t.card;
  import { locale, t } from "$lib/i18n";
  import { onDataChanged } from "$lib/undo.svelte";
  import { onMount, untrack, type Snippet } from "svelte";
  import { swipeAside } from "$lib/pager";
  import { pinch } from "$lib/pinch";
  import { portal } from "$lib/portal";
  import Printer from "@lucide/svelte/icons/printer";
  import Copy from "@lucide/svelte/icons/copy";
  import Heart from "@lucide/svelte/icons/heart";
  import Pin from "@lucide/svelte/icons/pin";
  import RotateCw from "@lucide/svelte/icons/rotate-cw";
  import Image from "@lucide/svelte/icons/image";
  import X from "@lucide/svelte/icons/x";
  import Sheet from "$lib/Sheet.svelte";
  import RulesText from "$lib/RulesText.svelte";
  import Hammer from "@lucide/svelte/icons/hammer";
  import Layers from "@lucide/svelte/icons/layers";
  import PackagePlus from "@lucide/svelte/icons/package-plus";
  import Pips from "$lib/Pips.svelte";
  import WhereSheet, { type WhereCard } from "$lib/WhereSheet.svelte";
  import BoughtSheet from "$lib/BoughtSheet.svelte";
  import { buildDeckWith } from "$lib/buildwith.svelte";
  import { deckList, deckView, type DeckView, type HomeDeck } from "$lib/api";
  import { addToProxies, addToWishlist, cardDetail, cardImage, ensureCard, bringHere, cardRulings, moveCopy, openUrl, type Ruling, places, proxyLang, setProxy, type CardDetail, type MoveResult, type OwnedCopy, type Place } from "$lib/api";
  import ManaCost from "$lib/ManaCost.svelte";
  import RemoveFromDeck from "$lib/RemoveFromDeck.svelte";

  let {
    oracleId,
    onclose,
    onshow,
    onchange,
    scryfallId = null,
    list = [],
    printingFor,
    action,
    pictures = null,
    start = 0,
    page = "lists",
    context,
  }: {
    /** The page it opened from: Settings › Cards says how a card shows there (the art or the whole
     *  card; all the details, or only the picture with "All the details" for the rest). */
    page?: CardPage;
    /** A panel under the picture about the card shown (Build: how EDHREC decks use it, where it is). */
    context?: Snippet<[string]>;
    oracleId: string;
    /** Only pictures, in the same sheet (pinch, swipe down, Back; sideways or ← → for the previous or
     *  next), with no text: the proxy list. Nothing is loaded then. */
    pictures?: string[] | null;
    /** The picture shown first. */
    start?: number;
    onclose: () => void;
    /** A swipe went to another card of the list. */
    onshow?: (oracleId: string) => void;
    onchange?: () => void;
    /** A printing to show when no copy is owned (e.g. an EDHREC suggestion). */
    scryfallId?: string | null;
    /** The cards of the list it was opened from, in order: a sideways swipe goes to the previous or next. */
    list?: string[];
    /** The printing to show for another card of that list, when none is owned. */
    printingFor?: (oracleId: string) => string | null;
    /** The screen's own main action for the card shown (Build: Pick; a deck's Build: Add to deck),
     *  kept at the bottom of the sheet so a card can be taken without closing it. */
    action?: (oracleId: string) => { label: string; done?: boolean; run: () => unknown } | null;
  } = $props();
  // The card shown: the one opened, then whichever a swipe went to.
  let current = $state(untrack(() => oracleId));
  const act0 = $derived(action?.(current) ?? null);
  const at = $derived(list.indexOf(current));
  let pic = $state(untrack(() => start));
  const picture = $derived(pictures ? (pictures[pic] ?? null) : null);
  const can = (dir: 1 | -1) =>
    pictures ? pic + dir >= 0 && pic + dir < pictures.length : at >= 0 && at + dir >= 0 && at + dir < list.length;
  let fallback = $state(untrack(() => scryfallId));
  async function step(dir: 1 | -1) {
    if (!can(dir)) return;
    if (pictures) return void (pic += dir);
    const next = list[at + dir];
    try {
      const nextPrinting = printingFor?.(next) ?? null;
      const nd = await detailOf(next, nextPrinting);
      current = next;
      onshow?.(next);
      fallback = nextPrinting;
      d = nd;
      shown = nd.copies.find((c) => !c.is_proxy)?.scryfall_id ?? nd.copies[0]?.scryfall_id ?? fallback ?? nd.prices[0]?.scryfall_id ?? "";
      back = false;
      whole = startWhole();
      allPrintings = false;
      rulings = null;
      rulingsOpen = false;
      rulingsError = "";
      message = "";
    } catch (e) {
      error = String(e);
    }
  }
  const look = () => prefs.card(page);
  let short = $state(untrack(() => look().details === "brief"));
  const startWhole = () => look().picture === "card" || short;
  let whole = $state(untrack(startWhole)); // the whole card instead of the art
  // The picture button: switches now, and is remembered (for this page, or every page; Settings › Cards).
  function flipPicture() {
    whole = !whole;
    prefs.setCard(page, { picture: whole ? "card" : "art" });
  }
  // Pinching the picture handles it like paper: the spot under the fingers stays under them, so it
  // grows, shrinks and moves with them; it goes back in place when they lift.
  let paperAt = $state<string | null>(null);
  // While pinching, a copy of the picture is lifted above everything (the sheet would cut it off) at
  // the original's place on the screen; the original waits underneath, hidden.
  let heroEl: HTMLElement | undefined = $state();
  let lifted = $state<{ src: string; left: number; top: number; width: number; height: number; round: string } | null>(null);
  let settling = $state(false);
  function paper(k: number, cx: number, cy: number, x0: number, y0: number) {
    const img = heroEl?.querySelector<HTMLImageElement>("img");
    if (!img || !heroEl || settling) return;
    if (!lifted) {
      const r = img.getBoundingClientRect();
      lifted = { src: img.currentSrc || img.src, left: r.left, top: r.top, width: r.width, height: r.height, round: getComputedStyle(img).borderRadius };
    }
    // Fingers' points from the hero to the picture's own corner.
    const h = heroEl.getBoundingClientRect();
    const ox = lifted.left - h.left;
    const oy = lifted.top - h.top;
    const s = Math.min(4, Math.max(0.8, k));
    paperAt = `translate(${cx - ox - s * (x0 - ox)}px, ${cy - oy - s * (y0 - oy)}px) scale(${s})`;
  }
  function letGo() {
    if (!lifted) return;
    settling = true;
    paperAt = "none"; // the copy glides back to its place, then gives way to the original
    setTimeout(() => {
      lifted = null;
      paperAt = null;
      settling = false;
    }, 270);
  }

  let d = $state<CardDetail | null>(null);
  let error = $state("");
  let fetching = $state(false);
  let shown = $state(""); // scryfall id of the printing shown
  let back = $state(false);
  let where = $state<Place[]>([]);
  let busy = $state(false);
  let message = $state("");
  // Cardmarket prices (Scryfall's): the printing shown, and the cheapest known printing.
  const price = $derived(d?.prices.find((p) => p.scryfall_id === shown) ?? null);
  const cheapest = $derived(d?.prices.find((p) => p.eur != null) ?? null);
  let allPrintings = $state(false);
  // Rulings: asked for on demand (then kept offline 30 days).
  let rulings = $state<Ruling[] | null>(null);
  let rulingsOpen = $state(false);
  let rulingsError = $state("");
  async function toggleRulings() {
    rulingsOpen = !rulingsOpen;
    if (rulingsOpen && !rulings) {
      try {
        rulings = await cardRulings(current);
      } catch (e) {
        rulingsError = String(e);
      }
    }
  }
  /** Where a real copy could come from for a deck that lacks one: a box first, else another deck. */
  function spareFor(deckId: number): OwnedCopy | null {
    const real = d?.copies.filter((c) => !c.is_proxy && c.location_id !== deckId) ?? [];
    return real.find((c) => c.location_kind === "box") ?? real[0] ?? null;
  }

  /** The card's details; a card the database doesn't have (an opponent's commander) is fetched first. */
  async function detailOf(oracle: string, printing: string | null) {
    try {
      return await cardDetail(oracle);
    } catch {
      fetching = true;
      try {
        await ensureCard(oracle, printing);
      } finally {
        fetching = false;
      }
      return await cardDetail(oracle);
    }
  }

  async function load() {
    if (picture) return;
    d = await detailOf(current, fallback);
    if (!d.copies.some((c) => c.scryfall_id === shown)) {
      shown = d.copies.find((c) => !c.is_proxy)?.scryfall_id ?? d.copies[0]?.scryfall_id ?? fallback ?? d.prices[0]?.scryfall_id ?? "";
    }
  }

  async function open() {
    error = "";
    try {
      if (!picture) await Promise.all([load(), places().then((p) => (where = p))]);
    } catch (e) {
      error = String(e);
    }
  }
  onMount(open);

  async function act(what: () => Promise<unknown>, done: string) {
    busy = true;
    message = "";
    try {
      const r = (await what()) as Partial<MoveResult> | undefined;
      const removed = r?.proxies_removed ?? 0;
      message = done;
      if (removed) message += ` ${tcd.proxyOut(removed)}`;
      if (r?.added_to_list) message += ` ${tcd.addedToList}`;
      await load();
      onchange?.();
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }

  function moveTo(c: OwnedCopy, ev: Event) {
    const sel = ev.currentTarget as HTMLSelectElement;
    const to = Number(sel.value);
    sel.value = "";
    const place = where.find((p) => p.id === to);
    if (place) act(() => moveCopy(c.copy_id, to), tcd.movedTo(place.name));
  }

  const toggleProxy = (c: OwnedCopy) =>
    act(
      () => setProxy(c.copy_id, !c.is_proxy),
      tcd.marked(c.qty > 1, c.is_proxy),
    );

  // "1 owned, now in Ratadrabik; also listed in 2 other decks"
  const summary = $derived.by(() => {
    if (!d) return "";
    const real = d.copies.filter((c) => !c.is_proxy);
    const owned = real.reduce((n, c) => n + c.qty, 0);
    const holders = [...new Set(real.map((c) => c.location_name))];
    const proxyDecks = [...new Set(d.copies.filter((c) => c.is_proxy).map((c) => c.location_name))];
    const others = d.wanted_by.filter((w) => !holders.includes(w.name)).length;
    let s = tcd.owned(owned);
    if (holders.length) s += tcd.nowIn(holders.join(", "));
    if (proxyDecks.length) s += tcd.proxyIn(proxyDecks.join(", "));
    if (others) s += tcd.alsoListed(others);
    return s;
  });

  async function toProxies(kind: "card" | "copy_token") {
    if (!shown || !d) return;
    try {
      await addToProxies(kind, shown, 1, null, proxyLang());
      message = kind === "card" ? tcd.addedProxies(shownName) : tcd.addedToken(shownName);
    } catch (e) {
      message = String(e);
    }
  }

  async function toWishlist(pin: boolean) {
    if (!d) return;
    try {
      await addToWishlist(d.oracle_id, 1, null, pin ? shown : null);
      message = pin ? tcd.addedWishPinned(shownName) : tcd.addedWish(shownName);
    } catch (e) {
      message = String(e);
    }
  }

  const hasBack = $derived((d?.copies.find((c) => c.scryfall_id === shown)?.has_back ?? false) || (d?.faces.length ?? 0) > 1);
  const isToken = $derived(/Creature|Artifact|Enchantment|Planeswalker/.test(d?.type_line ?? ""));
  const statsOf = (f: { power: string | null; toughness: string | null; loyalty: string | null }) =>
    f.power != null ? `${f.power} / ${f.toughness}` : f.loyalty != null ? tcd.loyalty(f.loyalty) : null;
  const euros = (n: number) => n.toLocaleString(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + " €";


  // French name, type line and text when known; "English text" shows Scryfall's English (the
  // oracle wording, newer than some French printings).
  let english = $state(false);
  const fr = $derived(english ? null : (d?.french ?? null));
  const faces = $derived.by(() => {
    if (!d) return [];
    const list = d.faces.length
      ? d.faces
      : [{ name: d.name, mana_cost: d.mana_cost, type_line: d.type_line, oracle_text: d.oracle_text, power: d.power, toughness: d.toughness, loyalty: d.loyalty }];
    if (!fr) return list;
    const frFaces = d.faces.length ? fr.faces : [fr];
    return list.map((f, i) => ({
      ...f,
      name: frFaces[i]?.name ?? f.name,
      type_line: frFaces[i]?.type_line ?? f.type_line,
      oracle_text: frFaces[i]?.oracle_text ?? f.oracle_text,
    }));
  });
  const shownName = $derived(d ? (fr?.name ?? d.name) : "");
  const shownType = $derived(d ? (fr?.type_line ?? d.type_line) : "");
  // Undo changed the data: show it again.
  onMount(() => onDataChanged(load));

  // "Add to a deck…": the decks (those the card's colours fit first), then "Where is it?" as in a deck.
  let deckChoice = $state<HomeDeck[] | null>(null);
  let whereDeck = $state<DeckView | null>(null);
  let whereCard = $state<WhereCard[]>([]);
  // "I got one": a new copy recorded in a box (the "I bought it" sheet).
  let gotOne = $state(false);
  const fits = (deck: string, card: string | undefined) => [...(card ?? "")].every((c) => deck.includes(c));
  async function chooseDeck() {
    if (!d) return;
    const card = d.color_identity;
    try {
      const all = await deckList();
      deckChoice = all.sort((a, b) => Number(fits(b.color_identity, card)) - Number(fits(a.color_identity, card)) || a.name.localeCompare(b.name));
    } catch (e) {
      message = String(e);
    }
  }
  async function pickDeck(id: number) {
    if (!d) return;
    const real = d.copies.filter((c) => !c.is_proxy);
    try {
      whereDeck = await deckView(id);
      whereCard = [
        {
          oracle_id: d.oracle_id,
          name: d.name,
          scryfall_id: shown,
          qty: 1,
          in_boxes: real.filter((c) => c.location_kind === "box").reduce((n, c) => n + c.qty, 0),
          in_decks: [...new Set(real.filter((c) => c.location_kind === "deck" && c.location_id !== id).map((c) => c.location_name))],
        },
      ];
      deckChoice = null;
    } catch (e) {
      message = String(e);
    }
  }
</script>

{#if lifted}
  <img
    class="paper"
    use:portal
    src={lifted.src}
    alt=""
    class:settle={settling}
    style:left="{lifted.left}px"
    style:top="{lifted.top}px"
    style:width="{lifted.width}px"
    style:height="{lifted.height}px"
    style:border-radius={lifted.round}
    style:transform={paperAt ?? "none"}
  />
{/if}
<svelte:window
  onkeydown={(e) => {
    // ← → : the previous or next card of the list (not while typing).
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    if (e.target instanceof Element && e.target.closest("input, textarea, select, [contenteditable]")) return;
    const dir = e.key === "ArrowRight" ? 1 : -1;
    if (can(dir)) (e.preventDefault(), step(dir));
  }}
/>
<Sheet label={d ? shownName : tcd.card} {onclose} width={620}>
  <!-- Swipe sideways: the previous or next card of the list this was opened from. -->
  <div class="aside" use:swipeAside={{ can, go: step }}>
  {#if picture}
    <div class="hero whole" bind:this={heroEl} use:pinch={{ onmove: paper, onend: letGo }} class:zooming={lifted !== null}>
      <img class="card" src={picture} alt="" />
      <span class="hero-btns"><button class="round" onclick={onclose} aria-label={t.common.close}><X size={18} /></button></span>
    </div>
  {:else if error}
    <!-- Offline, a card not stored yet: its picture when there is one, and another try. -->
    {#if !d && fallback}<div class="hero"><img class="art" src={cardImage(fallback, "art_crop")} alt="" /></div>{/if}
    <p class="error">{error}</p>
    {#if !d}<button class="pill" onclick={open}>{tcd.tryAgain}</button>{/if}
  {:else if !d && fetching}
    <p class="muted">{t.common.loading}</p>
  {:else if d}
    <!-- Pinch the picture to look closer; it goes back when the fingers lift. -->
    <div
      class="hero"
      class:whole
      bind:this={heroEl}
      use:pinch={{ onmove: paper, onend: letGo }}
      class:zooming={lifted !== null}
    >
      {#if shown}
        {#if whole}
          <img class="card" src={cardImage(shown, "normal", back)} alt={shownName} />
        {:else}
          <img class="art" src={cardImage(shown, "art_crop", back)} alt={shownName} />
          <span class="name"><strong>{shownName}</strong><ManaCost cost={d.mana_cost} /></span>
        {/if}
      {:else}
        <span class="name plain"><strong>{shownName}</strong><ManaCost cost={d.mana_cost} /></span>
      {/if}
      <span class="hero-btns">
        {#if shown}<button class="round" onclick={flipPicture} aria-label={whole ? tcd.showArt : tcd.showWhole} title={whole ? tcd.theArt : tcd.theWhole}><Image size={18} /></button>{/if}
        {#if shown && hasBack}<button class="round" onclick={() => (back = !back)} aria-label={tcd.turnOver} title={tcd.turnOver}><RotateCw size={18} /></button>{/if}
        <button class="round" onclick={onclose} aria-label={t.common.close}><X size={18} /></button>
      </span>
    </div>

    {#if context}{@render context(current)}{/if}
    {#if short}
      <div class="brief">
        <strong>{shownName}</strong>
        <small class="muted">{shownType}</small>
        <button class="link" onclick={() => ((short = false), (whole = look().picture === "card"))}>{tcd.allDetails}</button>
      </div>
    {:else}
    <div class="text">
      {#each faces as f, i (i)}
        {#if faces.length > 1}<p class="face">{f.name} <ManaCost cost={f.mana_cost} /></p>{/if}
        <div class="type">
          <span>{f.type_line}</span>
          {#if statsOf(f)}<span class="pt">{statsOf(f)}</span>{/if}
          {#if i === 0 && d.defense}<span class="pt">{tcd.defence(d.defense)}</span>{/if}
        </div>
        <RulesText text={f.oracle_text} />
      {/each}
      {#if d.french}<button class="link langswitch" onclick={() => (english = !english)}>{english ? tcd.frenchText : tcd.englishText}</button>{/if}
      {#if fr ? fr.flavor_text : d.flavor_text}<p class="flavour">{fr ? fr.flavor_text : d.flavor_text}</p>{/if}
      {#if d.game_changer || d.commander_legality === "banned"}
        <p class="tags">
          {#if d.game_changer}<span class="tag gc">Game Changer</span>{/if}
          {#if d.commander_legality === "banned"}<span class="tag ban">{tcd.banned}</span>{/if}
        </p>
      {/if}
    </div>

    {#if d.prices.length}
      <div class="market glass">
        <div class="market-row">
          <span class="market-main">
            <small class="muted">Cardmarket{price ? ` · ${price.set_code.toUpperCase()}` : ""}</small>
            <b>{price?.eur != null ? euros(price.eur) : cheapest?.eur != null ? tcd.from(euros(cheapest.eur)) : tcd.noPrice}</b>
            {#if price?.eur_foil != null}<small class="muted">{tcd.foil(euros(price.eur_foil))}</small>{/if}
          </span>
          {#if cheapest && price && cheapest.scryfall_id !== price.scryfall_id && cheapest.eur != null}
            <span class="market-main">
              <small class="muted">{tcd.cheapest(cheapest.set_code.toUpperCase())}</small>
              <b>{euros(cheapest.eur)}</b>
            </span>
          {/if}
          <button class="pill" onclick={() => openUrl((price ?? cheapest ?? d!.prices[0]).cardmarket_url).catch((e) => (message = String(e)))}>Cardmarket ›</button>
        </div>
        {#if d.prices.length > 1}
          <button class="link" onclick={() => (allPrintings = !allPrintings)}>{allPrintings ? tcd.fewer : tcd.printingsKnown(d.prices.length)}</button>
          {#if allPrintings}
            <table>
              <tbody>
                {#each d.prices as p (p.scryfall_id)}
                  <tr class:on={p.scryfall_id === shown}>
                    <td><button class="link" onclick={() => ((shown = p.scryfall_id), (back = false))}>{p.set_code.toUpperCase()} · {p.set_name}</button></td>
                    <td class="num">{p.eur != null ? euros(p.eur) : "–"}</td>
                    <td class="num muted">{p.eur_foil != null ? euros(p.eur_foil) : ""}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
            <p class="muted small">{tcd.printingsNote}</p>
          {/if}
        {/if}
      </div>
    {/if}

    {#if shown}
      <div class="chips">
        <button class="pill" onclick={() => toProxies("card")}><Printer size={15} /> {tcd.proxyList}</button>
        {#if isToken}<button class="pill" onclick={() => toProxies("copy_token")}><Copy size={15} /> {tcd.copyToken}</button>{/if}
        <button class="pill" onclick={() => toWishlist(false)}><Heart size={15} /> {tcd.wishlist}</button>
        <button class="pill" onclick={() => toWishlist(true)}><Pin size={15} /> {tcd.wishPrinting}</button>
        <button class="pill" onclick={chooseDeck}><Layers size={15} /> {tcd.addToDeck}</button>
        <button class="pill" onclick={() => (gotOne = true)}><PackagePlus size={15} /> {tcd.gotOne}</button>
        {#if d.can_lead}{@const id = d.oracle_id}<button class="pill" onclick={() => (buildDeckWith(id), onclose())}><Hammer size={15} /> {tcd.buildWith}</button>{/if}
      </div>
    {/if}
    {#if message}<button class="message glass" onclick={() => (message = "")}>{message}</button>{/if}

    <h3>{tcd.yourCopies}</h3>
    <p class="muted small">{summary}</p>
    <div class="copies">
      {#each d.copies as c (c.copy_id)}
        {@const on = c.scryfall_id === shown}
        <div class="copy glass" class:on>
          <button class="copy-row" onclick={() => ((shown = c.scryfall_id), (back = false))}>
            <img src={cardImage(c.scryfall_id, "art_crop")} alt="" loading="lazy" />
            <span class="copy-text">
              <span>{c.qty > 1 ? `${c.qty}× ` : ""}{c.set_code} #{c.collector_number} · {c.set_name}</span>
              <small class="muted">
                {c.location_kind === "deck" ? tcd.deck : tcd.box} {c.location_name} · {t.collection.rarities[c.rarity] ?? c.rarity}{c.finish !== "normal" ? ` · ${tcd.finishes[c.finish] ?? c.finish}` : ""}{c.lang && c.lang !== "en" ? ` · ${c.lang}` : ""}
              </small>
            </span>
            {#if c.is_proxy}<span class="proxy">{tcd.proxy}</span>{/if}
            {#if c.price_eur != null}<span class="price">{euros(c.price_eur)}</span>{/if}
          </button>
          {#if on}
            <div class="controls">
              {#if c.qty === 1}
                <label class="pill"><input type="checkbox" checked={c.is_proxy} disabled={busy} onchange={() => toggleProxy(c)} /> {tcd.proxy}</label>
              {:else}
                <button class="pill" disabled={busy} onclick={() => toggleProxy(c)}>{tcd.makeOne(c.is_proxy)}</button>
              {/if}
              <select disabled={busy} onchange={(e) => moveTo(c, e)} aria-label={tcd.moveOneTo}>
                <option value="">{tcd.moveOne}</option>
                <optgroup label={tcd.decks}>
                  {#each where.filter((p) => p.kind === "deck" && p.id !== c.location_id) as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
                </optgroup>
                <optgroup label={tcd.boxes}>
                  {#each where.filter((p) => p.kind === "box" && p.id !== c.location_id) as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
                </optgroup>
              </select>
            </div>
          {/if}
        </div>
      {:else}
        <p class="muted small">{tcd.notOwned}</p>
      {/each}
    </div>

    {#if d.wanted_by.length}
      <h3>{tcd.inDecklists}</h3>
      <div class="lists">
        {#each d.wanted_by as w (w.deck_id)}
          {@const here = d.copies.filter((c) => c.location_id === w.deck_id)}
          {@const held = here.filter((c) => !c.is_proxy).reduce((n, c) => n + c.qty, 0)}
          {@const spare = held < w.qty ? spareFor(w.deck_id) : null}
          <div class="list-row">
            <span class="list-name">
              {w.name}{w.qty > 1 ? ` (${w.qty})` : ""}
              <small class="muted">{held >= w.qty ? tcd.here : here.some((c) => c.is_proxy) ? tcd.proxy : tcd.notInDeck}</small>
            </span>
            {#if spare}
              <button
                class="pill bring"
                disabled={busy}
                onclick={() => act(() => bringHere(w.deck_id, d!.oracle_id, spare.location_id), tcd.movedFromTo(spare.location_name, w.name))}
                title={tcd.bringTitle}
              >
                {tcd.bringOne(spare.location_name)}
              </button>
            {/if}
            <RemoveFromDeck
              deckId={w.deck_id}
              deckName={w.name}
              oracleId={d.oracle_id}
              cardName={shownName}
              real={here.filter((c) => !c.is_proxy).reduce((n, c) => n + c.qty, 0)}
              proxies={here.filter((c) => c.is_proxy).reduce((n, c) => n + c.qty, 0)}
              basic={/^Basic /.test(d.type_line)}
              onremoved={async (m) => {
                message = m;
                await load();
                onchange?.();
              }}
            />
          </div>
        {/each}
      </div>
    {/if}

    <button class="rulings-head" onclick={toggleRulings} aria-expanded={rulingsOpen}>
      <h3>{tcd.rulings}</h3><span class="muted">{rulingsOpen ? "‹" : "›"}</span>
    </button>
    {#if rulingsOpen}
      {#if rulingsError}
        <p class="error small">{rulingsError}</p>
      {:else if !rulings}
        <p class="muted small">{tcd.askingScryfall}</p>
      {:else if !rulings.length}
        <p class="muted small">{tcd.noRulings}</p>
      {:else}
        {#each rulings as r, i (i)}
          <div class="ruling">
            <small class="muted">{r.published_at}{r.source === "wotc" ? " · Wizards of the Coast" : ""}</small>
            <RulesText text={r.comment} />
          </div>
        {/each}
      {/if}
    {/if}

    <p class="credit muted">{tcd.credit}</p>
    {/if}
  {:else}
    <p class="muted">{t.common.loading}</p>
  {/if}
  </div>
  {#if act0}
    <div class="act-bar">
      <button class="primary" class:done={act0.done} onclick={() => act0.run()}>{act0.label}</button>
    </div>
  {/if}
</Sheet>

{#if deckChoice && d}
  {@const card = d.color_identity}
  <Sheet label={tcd.addToADeck} onclose={() => (deckChoice = null)} width={480}>
    <h3 class="pick-title">{tcd.addNameTo(shownName)}</h3>
    <ul class="pick-decks">
      {#each deckChoice as k (k.id)}
        <li>
          <button onclick={() => pickDeck(k.id)}>
            {#if k.commanders[0]}<img src={cardImage(k.commanders[0].scryfall_id, "art_crop")} alt="" />{:else}<span class="noart"></span>{/if}
            <span class="pick-name"
              ><strong>{k.name}{k.planned ? tcd.planned : ""}</strong>
              {#if !fits(k.color_identity, card)}<small class="muted">{tcd.outside}</small>{/if}</span
            >
            <Pips identity={k.color_identity} />
          </button>
        </li>
      {/each}
    </ul>
  </Sheet>
{/if}
{#if whereDeck}
  <WhereSheet
    deck={whereDeck}
    cards={whereCard}
    onclose={() => (whereDeck = null)}
    ondone={(m) => ((message = m), (whereDeck = null), load())}
  />
{/if}
{#if gotOne && d}
  <BoughtSheet name={shownName} oracleId={d.oracle_id} scryfallId={shown} onclose={() => (gotOne = false)} ondone={(m) => ((message = m), (gotOne = false), load())} />
{/if}

<style>
  .pick-title {
    margin: 0 0 10px;
  }
  .pick-decks {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .pick-decks button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 6px;
    border: none;
    border-radius: calc(12px * var(--rs));
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
  }
  .pick-decks img,
  .noart {
    width: 56px;
    height: 41px;
    object-fit: cover;
    border-radius: calc(8px * var(--rs));
    flex: none;
    background: var(--glass);
  }
  .pick-name {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .brief {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 12px 4px 8px;
  }
  .brief strong {
    font-size: 1.2rem;
    font-weight: 500;
  }
  .brief .link {
    align-self: flex-start;
    margin-top: 8px;
  }
  .paper {
    position: fixed;
    z-index: 400;
    object-fit: cover;
    transform-origin: 0 0;
    pointer-events: none;
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.55);
  }
  .paper.settle {
    transition: transform 260ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .hero.zooming img {
    visibility: hidden;
  }
  /* While pinching, the name and the buttons get out of the way of the art. */
  .hero .name,
  .hero .hero-btns {
    transition: opacity 180ms;
  }
  .hero.zooming .name,
  .hero.zooming .hero-btns {
    opacity: 0;
    pointer-events: none;
  }


  /* The screen's main action, always in reach at the bottom of the sheet. */
  .act-bar {
    position: sticky;
    bottom: 0;
    z-index: 2;
    padding: 12px 0 4px;
    background: linear-gradient(180deg, transparent, var(--bg) 35%);
  }
  .act-bar button {
    width: 100%;
    padding: 13px;
    border-radius: var(--r-pill);
    font-weight: 700;
    font-size: 16px;
  }
  .act-bar button.done {
    background: color-mix(in srgb, var(--a1) 20%, transparent);
    color: var(--text);
    border: 1px solid color-mix(in srgb, var(--a1) 55%, transparent);
  }
  .aside {
    touch-action: pan-y;
  }
  .hero {
    position: relative;
    margin: 0 -16px;
    min-height: 64px;
  }
  .hero .art {
    display: block;
    width: 100%;
    aspect-ratio: 626 / 457;
    object-fit: cover;
  }
  .hero:not(.whole) .art + .name::before {
    content: "";
    position: absolute;
    inset: -80px -16px -12px; /* the art's whole width, not just the name's */
    z-index: -1;
    background: linear-gradient(180deg, transparent, rgba(5, 8, 20, 0.85));
  }
  .hero.whole {
    display: grid;
    place-items: center;
    padding: 8px 0;
  }
  .card {
    width: min(78%, 340px);
    border-radius: 4.5% / 3.2%;
  }
  .name {
    position: absolute;
    z-index: 1;
    left: 16px;
    right: 16px;
    bottom: 10px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    color: #fff;
  }
  .name.plain {
    position: static;
    padding: 8px 16px;
    color: var(--text);
  }
  .name strong {
    font-size: 21px;
    font-weight: 600;
  }
  .hero-btns {
    position: absolute;
    z-index: 2;
    top: 10px;
    right: 12px;
    display: flex;
    gap: 6px;
  }
  .hero-btns .round {
    width: 38px;
    height: 38px;
    background: rgba(0, 0, 0, 0.5);
    color: #fff;
    border-color: rgba(255, 255, 255, 0.25);
  }
  .text {
    padding-top: 8px;
  }
  .face {
    display: flex;
    justify-content: space-between;
    font-weight: 600;
    margin: 12px 0 4px;
  }
  .type {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    color: var(--muted);
    font-size: 14px;
  }
  .pt {
    flex: none;
    padding: 2px 10px;
    border: 1px solid var(--edge);
    border-radius: calc(8px * var(--rs));
    color: var(--text);
    font-weight: 600;
  }
  .langswitch {
    display: block;
    margin: 4px 0 8px;
    font-size: 0.85em;
  }
  .flavour {
    font-style: italic;
    color: var(--muted);
    border-top: 1px solid var(--edge);
    padding-top: 8px;
    margin: 8px 0;
    font-size: 14px;
  }
  .tags {
    display: flex;
    gap: 6px;
    margin: 8px 0;
  }
  .tag {
    font-size: 12px;
    padding: 2px 10px;
    border-radius: var(--r-pill);
    border: 1px solid currentColor;
  }
  .gc {
    color: var(--warn);
  }
  .ban {
    color: var(--danger);
  }
  .market {
    border-radius: calc(16px * var(--rp));
    padding: 10px 12px;
    margin: 12px 0 0;
  }
  .market-row {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .market-main {
    display: flex;
    flex-direction: column;
  }
  .market-main b {
    font-size: 19px;
    font-weight: 700;
  }
  .market-row .pill {
    margin-left: auto;
    cursor: pointer;
    white-space: nowrap;
  }
  .market .link {
    background: none;
    border: none;
    padding: 6px 0 0;
    color: var(--a1);
    font-size: 14px;
  }
  .market table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
    margin-top: 6px;
  }
  .market td {
    padding: 4px 0;
    border-top: 1px solid var(--edge);
  }
  .market td .link {
    padding: 0;
    color: var(--text);
    text-align: left;
  }
  .market tr.on td .link {
    color: var(--a1);
  }
  .market .num {
    text-align: right;
    white-space: nowrap;
    padding-left: 10px;
  }
  .chips {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    scrollbar-width: none;
    margin: 12px 0 4px;
  }
  .chips .pill {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
    white-space: nowrap;
  }
  .message {
    display: block;
    width: 100%;
    text-align: left;
    border-radius: calc(14px * var(--rp));
    margin-top: 8px;
  }
  h3 {
    margin: 18px 0 4px;
    font-size: 17px;
    font-weight: 600;
  }
  .small {
    font-size: 13px;
    margin: 0 0 8px;
  }
  .copies,
  .lists {
    display: grid;
    gap: 8px;
  }
  .copy {
    border-radius: calc(14px * var(--rp));
    overflow: hidden;
  }
  .copy.on {
    border-color: var(--a1);
  }
  .copy-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px 0 0;
    background: none;
    border: none;
    border-radius: 0;
    text-align: left;
  }
  .copy-row img {
    width: 64px;
    height: 48px;
    object-fit: cover;
    flex: none;
  }
  .copy-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    font-size: 14px;
    padding: 6px 0;
  }
  .copy-text small {
    font-size: 12px;
  }
  .proxy {
    font-size: 12px;
    color: var(--a1);
    border: 1px solid currentColor;
    border-radius: var(--r-pill);
    padding: 1px 8px;
  }
  .price {
    font-size: 14px;
    white-space: nowrap;
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    padding: 8px 12px 10px;
    border-top: 1px solid var(--edge);
  }
  .controls .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
  }
  .list-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    padding: 8px 0;
    border-bottom: 1px solid var(--edge);
  }
  .list-row :global(.remove) {
    background: none;
    border: none;
    color: var(--danger);
    padding: 0;
  }
  .list-name {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .list-name small {
    font-size: 12px;
  }
  .bring {
    margin-left: auto;
    cursor: pointer;
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 55%;
  }
  .rulings-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 100%;
    background: none;
    border: none;
    padding: 0;
    color: var(--text);
    text-align: left;
  }
  .ruling {
    border-bottom: 1px solid var(--edge);
    padding: 6px 0;
  }
  .ruling :global(p) {
    margin: 4px 0;
    font-size: 14px;
  }
  .credit {
    font-size: 12px;
    margin: 14px 0 0;
  }
  .error {
    color: var(--danger);
  }
</style>
