<script lang="ts">
  import { cubicOut } from "svelte/easing";
  import { stillMotion } from "$lib/prefs.svelte";
  // Opening a card in the list: its details slide open and the art grows from the row's thumbnail.
  const motion = (ms: number) => (typeof window !== "undefined" && stillMotion() ? 0 : ms);
  // Folding a card's details: between their full height and `from` (0 when opening; the row's height
  // when closing, so the row takes their place without a jump).
  function fold(node: Element, { from, duration }: { from: number; duration: number }) {
    const h = (node as HTMLElement).offsetHeight;
    return {
      duration,
      easing: cubicOut,
      css: (t: number) => `height: ${from + (h - from) * t}px; overflow: hidden`,
    };
  }
  // The art between the row's thumbnail (62 px wide, top left) and the full width: its real size
  // changes, so the text under it moves with it; the name over the art fades in last, out first.
  function grow(_node: Element, { duration }: { duration: number }) {
    return {
      duration,
      easing: cubicOut,
      css: (t: number) =>
        `width: calc(62px + (100% - 62px) * ${t}); margin: ${5 * (1 - t)}px 0 0 ${5 * (1 - t)}px; ` +
        `border-radius: ${7 * (1 - t)}px; overflow: hidden; --t: ${Math.max(0, 2 * t - 1)}`,
    };
  }

  // A deck's card list (round 13): rows with the art, the name (may wrap), the mana cost and the status pill in
  // fixed columns. Tap opens the card in place (bigger art, type line, power/toughness, rules text with reminder
  // text in italics, flavour, where the copies are, set and artist); tap again closes. Long press (right click on
  // the PC) opens the card's menu. PC: double click = choose the printing.
  import Info from "@lucide/svelte/icons/info";
  import Heart from "@lucide/svelte/icons/heart";
  import Printer from "@lucide/svelte/icons/printer";
  import ArrowLeftRight from "@lucide/svelte/icons/arrow-left-right";
  import ImagePlus from "@lucide/svelte/icons/image-plus";
  import Crown from "@lucide/svelte/icons/crown";
  import Copy from "@lucide/svelte/icons/copy";
  import ArrowDownToLine from "@lucide/svelte/icons/arrow-down-to-line";
  import Package from "@lucide/svelte/icons/package";
  import Check from "@lucide/svelte/icons/check";
  import Minus from "@lucide/svelte/icons/minus";
  import Plus from "@lucide/svelte/icons/plus";
  import ListChecks from "@lucide/svelte/icons/list-checks";
  import Trash from "@lucide/svelte/icons/trash-2";
  import type { Picker } from "$lib/picker.svelte";
  import SelectBar from "$lib/SelectBar.svelte";
  import {
    addProxy,
    addToProxies,
    addToWishlist,
    bringHere,
    cardDetail,
    cardImage,
    cardPrintings,
    keep,
    markOwned,
    places,
    proxyLang,
    remember,
    removeManyFromDeck,
    oneLessInDeck,
    setSlotBoard,
    setSlotPrinting,
    type CardDetail,
    type DeckView,
    type MoveResult,
    type Place,
    type PrintingChoice,
    type SlotView,
  } from "$lib/api";
  import { TYPE_ORDER, plural, typeGroup } from "$lib/grouping";
  import ManaCost from "$lib/ManaCost.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import RemoveFromDeck from "$lib/RemoveFromDeck.svelte";
  import WhereSheet from "$lib/WhereSheet.svelte";
  import Sheet from "$lib/Sheet.svelte";
  import { press } from "$lib/press";
  import { swipeAside } from "$lib/pager";
  import { preload } from "$lib/images";
  import { slotPill, slotWhere } from "$lib/slots";
  import { scrollBox } from "$lib/tabs";
  import { tick, untrack } from "svelte";
  import RulesText from "$lib/RulesText.svelte";

  let {
    deck,
    onlyNotHere = false,
    onchange,
    notify,
    focused = null,
    onfocus,
    onorder,
    picker,
  }: {
    deck: DeckView;
    onlyNotHere?: boolean;
    onchange: () => Promise<void>;
    notify: (message: string) => void;
    /** Two panes: the card shown in the left pane (its row is highlighted). */
    focused?: number | null;
    /** Two panes: a tap shows the card in the left pane instead of opening it in the list, with the
     *  list's order (for the pane's next / previous). */
    onfocus?: (s: SlotView, order: SlotView[]) => void;
    /** The list's order (sections, then rows), whenever it changes. */
    onorder?: (order: SlotView[]) => void;
    /** Choosing several cards for one action ("Select" in the deck's chips, or a card's menu). */
    picker?: Picker<number>;
  } = $props();

  let open = $state<number | null>(null); // slot shown in place
  // The slot folding back (it keeps its open look until then), and the row's height to fold back to.
  let closing = $state<number | null>(null);
  let rowH = $state(56);
  let details = $state<Record<string, CardDetail>>({});
  let menu = $state<SlotView | null>(null);
  let printingsFor = $state<SlotView | null>(null);
  let printings = $state<PrintingChoice[] | null>(null);
  let fullDetail = $state<string | null>(null);
  let busy = $state(false);

  // Type sections, in deck order: commander first, lands after spells, maybeboard last.
  const SECTIONS = ["Commander", ...TYPE_ORDER.filter((t) => t !== "Other"), "Land", "Other", "Maybe"];
  const sectionOf = (s: SlotView) =>
    s.board === "commander"
      ? "Commander"
      : s.board === "maybe"
        ? "Maybe"
        : /\bLand\b/.test(s.type_line.split(" // ")[0])
          ? "Land"
          : typeGroup(s.type_line);
  const sectionLabel = (k: string) => (k === "Commander" ? "Commander" : k === "Maybe" ? "Maybeboard" : k === "Land" ? "Lands" : plural(k));

  const sections = $derived.by(() => {
    const map = new Map<string, SlotView[]>();
    for (const s of deck.slots) {
      if (onlyNotHere && (s.status === "here" || s.board === "maybe")) continue;
      const k = sectionOf(s);
      map.set(k, [...(map.get(k) ?? []), s]);
    }
    return SECTIONS.filter((k) => map.has(k)).map((k) => {
      const cards = map.get(k)!;
      return { key: k, cards, count: cards.reduce((n, c) => n + c.qty, 0) };
    });
  });

  const pill = slotPill;
  const where = slotWhere;

  // An open card: a sideways swipe on it opens the previous or next card of the list in its place
  // (no folding: the new one comes in from the side, at the same spot on the screen).
  let instant = $state(false);
  let listEl: HTMLElement | undefined = $state();
  const order = $derived(sections.flatMap((sec) => sec.cards));
  $effect(() => onorder?.(order));
  const at = $derived(order.findIndex((x) => x.slot_id === open));
  const canStep = (dir: 1 | -1) => at >= 0 && at + dir >= 0 && at + dir < order.length;
  const rowOf = (id: number) => listEl?.querySelector<HTMLElement>(`li[data-slot="${id}"]`) ?? null;
  async function stepOpen(dir: 1 | -1) {
    if (!canStep(dir) || open === null) return;
    const next = order[at + dir];
    const was = open;
    const top0 = rowOf(was)?.getBoundingClientRect().top ?? 0;
    instant = true;
    closing = null;
    // Both rows change their outline at once (not eased), or the rows would creep by a few pixels.
    const rows = [rowOf(was), rowOf(next.slot_id)].filter((x): x is HTMLElement => !!x);
    for (const x of rows) x.style.transition = "none";
    open = next.slot_id;
    if (!details[next.oracle_id]) cardDetail(next.oracle_id).then((d) => (details[next.oracle_id] = d)).catch(() => {});
    await tick();
    // The old card's details leave the page at once (Svelte removes them a frame later), so the new
    // card can be kept at the same spot in this very frame: no rows jumping.
    const old = rowOf(was)?.querySelector<HTMLElement>(".detail");
    if (old) old.style.display = "none";
    const li = rowOf(next.slot_id);
    if (li) {
      scrollBox(li).scrollBy(0, li.getBoundingClientRect().top - top0);
    }
    requestAnimationFrame(() => {
      for (const x of rows) x.style.transition = "";
    });
    instant = false;
  }

  // The neighbours of the open card: their pictures and details fetched ahead, for a swipe.
  $effect(() => {
    for (const dir of [1, -1] as const) {
      const n = at >= 0 ? order[at + dir] : undefined;
      if (!n) continue;
      preload(cardImage(n.scryfall_id, "art_crop"));
      if (!details[n.oracle_id]) cardDetail(n.oracle_id).then((d) => (details[n.oracle_id] = d)).catch(() => {});
    }
  });

  async function toggle(s: SlotView) {
    open = open === s.slot_id ? null : s.slot_id;
    if (open !== null && !details[s.oracle_id]) {
      try {
        details[s.oracle_id] = await cardDetail(s.oracle_id);
      } catch {
        /* the row still opens with what it knows */
      }
    }
  }

  const stats = (d: CardDetail | undefined) => {
    if (!d) return null;
    const f = d.faces[0] ?? d;
    if (d.power !== null || f.power) return `${d.power ?? f.power} / ${d.toughness ?? f.toughness}`;
    if (d.loyalty ?? f.loyalty) return `Loyalty ${d.loyalty ?? f.loyalty}`;
    if (d.defense) return `Defence ${d.defense}`;
    return null;
  };

  async function act(what: () => Promise<unknown>, done: string) {
    busy = true;
    try {
      const r = (await what()) as (Partial<MoveResult> & { note?: string }) | undefined;
      let m = done + (r?.note ?? "");
      if (r?.proxies_removed) m += ` ${r.proxies_removed} proxy taken out of the deck.`;
      if (r?.added_to_list) m += " Added to the deck's list.";
      menu = null;
      notify(m);
      await onchange();
    } catch (e) {
      notify(String(e));
    } finally {
      busy = false;
    }
  }

  async function choosePrinting(s: SlotView) {
    menu = null;
    printingsFor = s;
    printings = null;
    try {
      printings = await cardPrintings(s.oracle_id);
    } catch (e) {
      notify(String(e));
      printingsFor = null;
    }
  }
  async function pickPrinting(p: PrintingChoice) {
    const s = printingsFor!;
    printingsFor = null;
    await act(() => setSlotPrinting(deck.id, s.slot_id, p.scryfall_id), `${s.name}: ${p.set_name} printing shown.`);
  }

  // ---------- Several cards at once ----------
  const picking = $derived(!!picker?.on);
  const orderIds = $derived(order.map((x) => x.slot_id));
  // Cards that left the list (removed, or hidden by "Only not here") are no longer chosen.
  $effect(() => {
    const ids = orderIds;
    if (picker?.on) untrack(() => picker.keepOnly(ids));
  });
  const chosen = $derived(picker ? deck.slots.filter((x) => picker.has(x.slot_id)) : []);
  const oracles = (list: SlotView[]) => [...new Set(list.map((x) => x.oracle_id))];
  const plural2 = (n: number, one: string, many = one + "s") => `${n} ${n === 1 ? one : many}`;

  async function bulk(what: () => Promise<string>) {
    busy = true;
    try {
      notify(await what());
      await onchange();
    } catch (e) {
      notify(String(e));
    } finally {
      busy = false;
    }
  }
  const markChosenOwned = () =>
    bulk(async () => {
      const r = await markOwned(deck.id, oracles(chosen));
      const parts = [];
      if (r.added) parts.push(`${plural2(r.added, "card")} recorded as owned`);
      if (r.made_real) parts.push(`${plural2(r.made_real, "proxy", "proxies")} now real`);
      let m = parts.length ? parts.join(", ") + "." : "Nothing to mark: those cards are already here.";
      if (r.skipped.length)
        m += ` Left alone (a copy is in a box or another deck, or a basic land): ${r.skipped.slice(0, 3).join(", ")}${r.skipped.length > 3 ? ` and ${r.skipped.length - 3} more` : ""}.`;
      picker?.stop();
      return m;
    });
  const chosenToWishlist = () =>
    bulk(async () => {
      const want = chosen.filter((x) => x.here < x.qty);
      for (const x of want) await addToWishlist(x.oracle_id, Math.max(1, x.qty - x.here), deck.id);
      picker?.stop();
      return want.length ? `${plural2(want.length, "card")} added to the wishlist.` : "Every chosen card is already here.";
    });
  const chosenToProxies = () =>
    bulk(async () => {
      for (const x of chosen) await addToProxies("card", x.scryfall_id, 1, deck.id, proxyLang());
      picker?.stop();
      return `${plural2(chosen.length, "card")} added to the proxy list.`;
    });

  // − / + on a card (main deck): + asks "Where is it?" for the extra copy; − drops a proxy first,
  // else a real copy goes to a box (asked in the menu, the last box used chosen).
  let moreOf = $state<SlotView | null>(null);
  let fewerAsk = $state(false);
  $effect(() => {
    if (!menu) fewerAsk = false;
  });
  const fewerNeedsBox = (s: SlotView) => !/^Basic /.test(s.type_line) && s.proxies === 0 && s.here > s.qty - 1;
  async function fewer(s: SlotView) {
    if (fewerNeedsBox(s) && !fewerAsk) {
      fewerAsk = true;
      boxes = (await places()).filter((p) => p.kind === "box");
      if (box === null || !boxes.some((b) => b.id === box)) box = boxes[0]?.id ?? null;
      return;
    }
    const toBox = fewerNeedsBox(s) ? box : null;
    if (toBox !== null) keep("removeToBox", toBox);
    fewerAsk = false;
    await act(async () => {
      const r = await oneLessInDeck(deck.id, s.slot_id, toBox);
      if (r.moved) return { note: ` The copy went to box ${boxes.find((b) => b.id === toBox)?.name ?? ""}.` };
      if (r.discarded) return { note: s.proxies ? " A proxy was taken out." : "" };
    }, `${s.name}: ${s.qty - 1} in the deck.`);
  }

  // Removing: real copies in the deck go to a box, chosen once for all of them.
  let removing = $state(false);
  let boxes = $state<Place[]>([]);
  let box = $state<number | null>(remember("removeToBox", null));
  const realChosen = $derived(chosen.filter((x) => x.here > 0 && !/^Basic /.test(x.type_line)).reduce((n, x) => n + x.here, 0));
  async function askRemove() {
    removing = true;
    boxes = (await places()).filter((p) => p.kind === "box");
    if (box === null || !boxes.some((b) => b.id === box)) box = boxes[0]?.id ?? null;
  }
  const removeChosen = () =>
    bulk(async () => {
      const toBox = realChosen ? box : null;
      if (toBox !== null) keep("removeToBox", toBox);
      const n = oracles(chosen).length;
      const r = await removeManyFromDeck(deck.id, oracles(chosen), toBox);
      removing = false;
      picker?.stop();
      let m = `${plural2(n, "card")} removed from ${deck.name}.`;
      if (r.moved) m += ` ${plural2(r.moved, "copy", "copies")} moved to box ${boxes.find((b) => b.id === toBox)?.name ?? ""}.`;
      if (r.discarded) m += ` ${plural2(r.discarded, "proxy or basic land", "proxies and basic lands")} dropped.`;
      return m;
    });
</script>

{#snippet cardText(s: SlotView, d: CardDetail | undefined)}
  <div class="text">
    <div class="type">
      <span>{s.type_line}</span>
      {#if stats(d)}<span class="pt">{stats(d)}</span>{/if}
    </div>
    {#if d}
      {#each d.faces.length ? d.faces : [d] as f, fi (fi)}
        {#if d.faces.length > 1}<p class="face">{f.name}{#if f.type_line} · {f.type_line}{/if}</p>{/if}
        <RulesText text={f.oracle_text} />
      {/each}
      {#if d.flavor_text}<p class="flavour">{d.flavor_text}</p>{/if}
    {/if}
    <div class="where"><span class="status {s.status}">{pill(s)}</span><small>{where(s)}</small></div>
    <small class="credit">{s.set_code} #{s.collector_number}{#if s.artist} · Art: {s.artist}{/if}</small>
  </div>
{/snippet}

{#snippet row(s: SlotView)}
  <li class:open={open === s.slot_id || closing === s.slot_id} class:focused={focused === s.slot_id} class:picked={picker?.has(s.slot_id)} data-slot={s.slot_id}>
    <button
      class="row"
      use:press={() => (picking ? picker!.toggle(s.slot_id) : (menu = s))}
      aria-pressed={picking ? picker!.has(s.slot_id) : undefined}
      onclick={(e) => {
        if (picking) return picker!.toggle(s.slot_id);
        if (onfocus) return onfocus(s, order);
        rowH = e.currentTarget.offsetHeight;
        toggle(s);
      }} ondblclick={() => choosePrinting(s)}>
      <span class="thumb">
        <img src={cardImage(s.scryfall_id, "art_crop")} alt="" loading="lazy" />
        {#if picking}<span class="chk" class:on={picker!.has(s.slot_id)}>{#if picker!.has(s.slot_id)}<Check size={16} />{/if}</span>{/if}
      </span>
      <span class="name">{#if s.qty > 1}<b class="qty">{s.qty}</b>{/if}{s.name}</span>
      <span class="cost"><ManaCost cost={s.mana_cost} /></span>
      <span class="status {s.status}">{pill(s)}</span>
    </button>
    {#if open === s.slot_id && !picking}
      {@const d = details[s.oracle_id]}
      <div
        class="detail"
        in:fold={{ from: 0, duration: instant ? 0 : motion(260) }}
        out:fold={{ from: rowH, duration: instant ? 0 : motion(240) }}
        use:swipeAside={{ can: canStep, go: stepOpen, slide: true }}
        onoutrostart={() => !instant && (closing = s.slot_id)}
        onoutroend={() => closing === s.slot_id && (closing = null)}
      >
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="big" onclick={() => (open = null)} in:grow={{ duration: instant ? 0 : motion(260) }} out:grow={{ duration: instant ? 0 : motion(240) }}>
          <img src={cardImage(s.scryfall_id, "art_crop")} alt={s.name} />
          <span class="big-name"><strong>{s.name}</strong><ManaCost cost={s.mana_cost} /></span>
        </div>
        {@render cardText(s, d)}
        <!-- The neighbours, beside it: a swipe reveals them (and slides one in). -->
        {#each [-1, 1] as dir (dir)}
          {@const n = at >= 0 ? order[at + dir] : undefined}
          {#if n}
            <div class="peek" class:prev={dir === -1} aria-hidden="true">
              <div class="big">
                <img src={cardImage(n.scryfall_id, "art_crop")} alt="" />
                <span class="big-name"><strong>{n.name}</strong><ManaCost cost={n.mana_cost} /></span>
              </div>
              {@render cardText(n, details[n.oracle_id])}
            </div>
          {/if}
        {/each}
      </div>
    {/if}
  </li>
{/snippet}

<div class="list glass" bind:this={listEl}>
  {#if onlyNotHere && sections.length === 0}
    <p class="muted empty">Every card of this deck is here.</p>
  {/if}
  {#each sections as sec (sec.key)}
    {@const ids = sec.cards.map((x) => x.slot_id)}
    <h3>
      {sectionLabel(sec.key)}
      <span class="hright">
        <span class="muted">{sec.count}</span>
        {#if picking}
          {@const all = picker!.allOf(ids)}
          {@const some = !all && picker!.someOf(ids)}
          <button class="chk" class:on={all || some} class:some onclick={() => picker!.setMany(ids, !all)} aria-label={all ? `Unselect the ${sectionLabel(sec.key)}` : `Select the ${sectionLabel(sec.key)}`}>
            {#if all}<Check size={16} />{:else if some}<Minus size={16} />{/if}
          </button>
        {/if}
      </span>
    </h3>
    <ul>
      {#each sec.cards as s (s.slot_id)}{@render row(s)}{/each}
    </ul>
  {/each}
</div>

{#if menu}
  {@const s = menu}
  <Sheet label={s.name} onclose={() => (menu = null)}>
    <div class="menu-head">
      <img src={cardImage(s.scryfall_id, "art_crop")} alt="" />
      <span><strong>{s.name}</strong><small class="muted">{pill(s)} · {where(s).toLowerCase()}</small></span>
    </div>
    <div class="menu">
      <button onclick={() => ((fullDetail = s.oracle_id), (menu = null))}><Info size={19} /> Card details</button>
      {#if s.board === "main"}
        <div class="qty">
          <span>Copies in the deck</span>
          <button class="round" disabled={busy || s.qty <= 1} onclick={() => fewer(s)} aria-label="One fewer"><Minus size={18} /></button>
          <b>{s.qty}</b>
          <button class="round" disabled={busy} onclick={() => ((moreOf = s), (menu = null))} aria-label="One more"><Plus size={18} /></button>
        </div>
        {#if fewerAsk}
          <div class="fewer">
            <label class="boxpick">
              The real copy goes to box
              <select bind:value={box}>
                {#each boxes as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
              </select>
            </label>
            {#if !boxes.length}<p class="error">Create a box first (Settings › Import): real cards need somewhere to go.</p>{/if}
            <div class="sheet-acts">
              <button class="primary" disabled={busy || box === null} onclick={() => fewer(s)}>One fewer</button>
              <button onclick={() => (fewerAsk = false)}>Cancel</button>
            </div>
          </div>
        {/if}
      {/if}
      {#if picker}<button onclick={() => (picker.start(s.slot_id), (menu = null), (open = null))}><ListChecks size={19} /> Select several…</button>{/if}
      <button disabled={busy} onclick={() => act(() => addToWishlist(s.oracle_id, Math.max(1, s.qty - s.here), deck.id), `${s.name} added to the wishlist.`)}
        ><Heart size={19} /> Add to wishlist</button
      >
      <button disabled={busy} onclick={() => act(() => addToProxies("card", s.scryfall_id, 1, deck.id, proxyLang()), `${s.name} added to the proxy list.`)}
        ><Printer size={19} /> Add to proxy list</button
      >
      {#if s.here + s.proxies < s.qty}
        <button disabled={busy} onclick={() => act(() => addProxy(deck.id, s.oracle_id), `${s.name}: proxy recorded.`)}><Copy size={19} /> Mark as proxy</button>
      {/if}
      {#if s.here < s.qty}
        {#each s.elsewhere as e (e.location_id)}
          <button disabled={busy} onclick={() => act(() => bringHere(deck.id, s.oracle_id, e.location_id), `${s.name}: moved here from ${e.name}.`)}>
            {#if e.kind === "box"}<Package size={19} /> Pull it from box {e.name}{:else}<ArrowLeftRight size={19} /> Take it from {e.name}{/if}
            {#if e.qty > 1}<small class="muted">({e.qty} there)</small>{/if}
          </button>
        {/each}
      {/if}
      <button onclick={() => choosePrinting(s)}><ImagePlus size={19} /> Choose the printing…</button>
      {#if s.board !== "commander"}
        <button disabled={busy} onclick={() => act(() => setSlotBoard(deck.id, s.slot_id, "commander"), `${s.name} is the commander.`)}
          ><Crown size={19} /> Make it the commander</button
        >
        {#if deck.commanders.length === 1}
          <button disabled={busy} onclick={() => act(() => setSlotBoard(deck.id, s.slot_id, "commander", true), `${s.name} is the second commander.`)}
            ><Crown size={19} /> Add as second commander (partner)</button
          >
        {/if}
      {/if}
      {#if s.board === "main"}
        <button disabled={busy} onclick={() => act(() => setSlotBoard(deck.id, s.slot_id, "maybe"), `${s.name} moved to the maybeboard.`)}
          ><ArrowDownToLine size={19} /> Move to the maybeboard</button
        >
      {:else}
        <button disabled={busy} onclick={() => act(() => setSlotBoard(deck.id, s.slot_id, "main"), `${s.name} moved to the main deck.`)}
          ><ArrowDownToLine size={19} /> Move to the main deck</button
        >
      {/if}
      <div class="remove">
        <RemoveFromDeck
          deckId={deck.id}
          deckName={deck.name}
          oracleId={s.oracle_id}
          cardName={s.name}
          real={s.here}
          proxies={s.proxies}
          basic={/^Basic /.test(s.type_line)}
          onremoved={(m) => ((menu = null), notify(m), onchange())}
        />
      </div>
    </div>
  </Sheet>
{/if}

{#if picker?.on}
  <SelectBar {picker} keys={orderIds}>
    <button class="primary" disabled={busy || !chosen.length} onclick={markChosenOwned}><Check size={16} /> Mark as owned</button>
    <button disabled={busy || !chosen.length} onclick={chosenToWishlist}><Heart size={16} /> Wishlist</button>
    <button disabled={busy || !chosen.length} onclick={chosenToProxies}><Printer size={16} /> Proxy list</button>
    <button class="danger" disabled={busy || !chosen.length} onclick={askRemove}><Trash size={16} /> Remove…</button>
  </SelectBar>
{/if}

{#if moreOf}
  {@const m = moreOf}
  <WhereSheet
    {deck}
    cards={[{ oracle_id: m.oracle_id, name: m.name, scryfall_id: m.scryfall_id, qty: 1, in_boxes: m.elsewhere.filter((e) => e.kind === "box").reduce((n, e) => n + e.qty, 0), in_decks: m.elsewhere.filter((e) => e.kind === "deck").map((e) => e.name) }]}
    title={`One more ${m.name}: where is it?`}
    onclose={() => (moreOf = null)}
    ondone={async (msg) => ((moreOf = null), notify(msg), await onchange())}
  />
{/if}

{#if removing}
  <Sheet label="Remove from the deck" onclose={() => (removing = false)}>
    <h3 class="sheet-title">Remove {plural2(oracles(chosen).length, "card")} from {deck.name}?</h3>
    <p class="muted small">The deck's list stops asking for them. Proxies and basic lands in the deck are dropped.</p>
    {#if realChosen}
      <label class="boxpick">
        {plural2(realChosen, "real copy", "real copies")} in the deck go to box
        <select bind:value={box}>
          {#each boxes as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
        </select>
      </label>
      {#if !boxes.length}<p class="error">Create a box first (Settings › Import): real cards need somewhere to go.</p>{/if}
    {/if}
    <div class="sheet-acts">
      <button class="danger" disabled={busy || (realChosen > 0 && box === null)} onclick={removeChosen}>Remove</button>
      <button onclick={() => (removing = false)}>Cancel</button>
    </div>
  </Sheet>
{/if}

{#if printingsFor}
  <Sheet label="Choose the printing" onclose={() => (printingsFor = null)} width={640}>
    <h3 class="sheet-title">{printingsFor.name}: choose the printing</h3>
    <p class="muted small">The art this deck shows for the card, and the one printed for a proxy.</p>
    {#if !printings}
      <p class="muted">Loading the printings…</p>
    {:else}
      <div class="prints">
        {#each printings as p (p.scryfall_id)}
          <button class="print" class:on={p.scryfall_id === printingsFor.scryfall_id} onclick={() => pickPrinting(p)}>
            <img src={cardImage(p.scryfall_id, "normal")} alt="{p.set_name} #{p.collector_number}" loading="lazy" />
            <small>{p.set_code.toUpperCase()} #{p.collector_number}{p.owned ? ` · ${p.owned} owned` : ""}</small>
          </button>
        {/each}
      </div>
    {/if}
  </Sheet>
{/if}

{#if fullDetail}
  <CardDetailView
    page="decks"
    oracleId={fullDetail}
    list={[...new Set(sections.flatMap((sec) => sec.cards.map((c) => c.oracle_id)))]}
    onclose={() => (fullDetail = null)}
    {onchange}
  />
{/if}

<style>
  .list {
    border-radius: 20px;
    padding: 6px 14px 10px;
  }
  h3 {
    display: flex;
    justify-content: space-between;
    margin: 14px 0 4px;
    font-size: 17px;
    font-weight: 600;
  }
  h3 span {
    font-weight: 400;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    border-bottom: 1px solid var(--edge);
  }
  li:last-child {
    border-bottom: none;
  }
  .row {
    width: 100%;
    display: grid;
    grid-template-columns: 62px minmax(0, 1fr) 78px 76px;
    align-items: center;
    gap: 10px;
    padding: 6px 0;
    background: none;
    border: none;
    border-radius: 0;
    text-align: left;
    -webkit-touch-callout: none;
    user-select: none;
  }
  .thumb {
    position: relative;
    display: block;
    width: 62px;
    height: 44px;
  }
  .thumb .chk {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    background: rgba(0, 0, 0, 0.45);
    border-color: #fff;
  }
  .thumb .chk.on {
    background: linear-gradient(135deg, var(--a1), var(--a2));
    border-color: transparent;
  }
  li.picked {
    background: color-mix(in srgb, var(--a1) 12%, transparent);
    border-radius: 10px;
  }
  .hright {
    display: inline-flex;
    align-items: center;
    gap: 10px;
  }
  .boxpick {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin: 10px 0;
  }
  .sheet-acts {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }
  .sheet-acts .danger {
    color: var(--danger);
  }
  .row img {
    width: 62px;
    height: 44px;
    object-fit: cover;
    border-radius: 7px;
    background: var(--surface-2);
  }
  .name {
    font-size: 15px;
    line-height: 1.25;
  }
  .qty {
    margin-right: 6px;
    color: var(--a1);
  }
  .cost {
    justify-self: end;
    font-size: 13px;
  }
  .status {
    justify-self: stretch;
    text-align: center;
    font-size: 12px;
    padding: 2px 4px;
    border-radius: 999px;
    border: 1px solid currentColor;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .status.here {
    color: #3ccf9a;
  }
  .status.proxy {
    color: var(--a1);
  }
  .status.in_box {
    color: #5aa6cf;
  }
  .status.other_deck {
    color: #c9a95e;
  }
  .status.missing {
    color: var(--danger);
  }
  li {
    transition:
      margin 240ms cubic-bezier(0.2, 0.8, 0.2, 1),
      border-color 240ms,
      box-shadow 240ms;
  }
  /* The previous and next cards wait beside the open one (outside the frame, which clips them). */
  .detail {
    position: relative;
  }
  .peek {
    position: absolute;
    top: 0;
    left: calc(100% + 14px);
    width: 100%;
    pointer-events: none;
  }
  .peek.prev {
    left: auto;
    right: calc(100% + 14px);
  }
  /* Two panes: the card shown in the left pane. */
  li.focused {
    border: 1px solid var(--a1);
    border-radius: 14px;
    box-shadow: 0 0 14px var(--glow);
    background: color-mix(in srgb, var(--a1) 12%, transparent);
    margin: 4px -6px;
    padding: 0 6px;
  }
  li.open {
    border: 1px solid var(--a1);
    border-radius: 16px;
    box-shadow: 0 0 14px var(--glow);
    margin: 6px -6px;
    padding: 0;
    overflow: hidden;
  }
  li.open .row {
    display: none;
  }
  .big {
    position: relative;
    cursor: pointer;
  }
  .big img {
    display: block;
    width: 100%;
    aspect-ratio: 626 / 457;
    object-fit: cover;
  }
  .big::after,
  .big-name {
    opacity: var(--t, 1);
  }
  .big::after {
    content: "";
    position: absolute;
    inset: 55% 0 0;
    background: linear-gradient(180deg, transparent, rgba(5, 8, 20, 0.85));
  }
  .big-name {
    position: absolute;
    z-index: 1;
    left: 12px;
    right: 12px;
    bottom: 10px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    color: #fff;
  }
  .big-name strong {
    font-size: 18px;
    font-weight: 600;
  }
  .text {
    padding: 10px 14px 12px;
  }
  .type {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    font-size: 14px;
    color: var(--muted);
  }
  .pt {
    flex: none;
    padding: 2px 10px;
    border: 1px solid var(--edge);
    border-radius: 8px;
    color: var(--text);
    font-weight: 600;
  }
  .text p {
    margin: 8px 0;
    font-size: 15px;
    line-height: 1.45;
  }
  .face {
    font-weight: 600;
  }
  .flavour {
    font-style: italic;
    color: var(--muted);
    border-top: 1px solid var(--edge);
    padding-top: 8px;
  }
  .where {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 10px 0 4px;
  }
  .where .status {
    flex: none;
    width: 76px;
  }
  .where small,
  .credit {
    font-size: 13px;
    color: var(--muted);
  }
  .empty {
    padding: 12px 0;
  }
  .menu-head {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--edge);
  }
  .menu-head img {
    width: 62px;
    height: 44px;
    object-fit: cover;
    border-radius: 7px;
  }
  .menu-head span {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .menu {
    display: grid;
    padding-top: 4px;
  }
  .menu > button {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 4px;
    background: none;
    border: none;
    border-radius: 10px;
    text-align: left;
    font-size: 16px;
  }
  .menu > button :global(svg) {
    color: var(--a1);
    flex: none;
  }
  .remove {
    padding: 8px 4px;
  }
  .qty {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 4px;
  }
  .qty span {
    flex: 1;
    font-size: 16px;
  }
  .qty b {
    min-width: 2ch;
    text-align: center;
    font-size: 18px;
  }
  .fewer {
    padding: 4px 4px 10px;
  }
  .remove :global(.remove) {
    background: none;
    border: none;
    padding: 4px 0;
    color: var(--danger);
    font-size: 16px;
  }
  .sheet-title {
    margin: 0 0 4px;
  }
  .small {
    font-size: 13px;
    margin: 0 0 10px;
  }
  .prints {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
    gap: 10px;
  }
  .print {
    display: grid;
    gap: 4px;
    padding: 4px;
    border-radius: 10px;
    background: none;
  }
  .print.on {
    border-color: var(--a1);
    box-shadow: 0 0 10px var(--glow);
  }
  .print img {
    width: 100%;
    aspect-ratio: 488 / 680;
    border-radius: 7px;
    background: var(--surface-2);
  }
  .print small {
    font-size: 12px;
    color: var(--muted);
    text-align: center;
  }
  /* Card names stay on one line (cut with … when too long); the cost takes only the room it needs. */
  .row {
    grid-template-columns: 62px minmax(0, 1fr) auto 76px;
  }
  .row .name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Small phones (360 points): a smaller picture and status, to leave the name more room. */
  @media (max-width: 400px) {
    .row {
      grid-template-columns: 46px minmax(0, 1fr) auto 68px;
      gap: 8px;
    }
    .row img {
      width: 46px;
      height: 34px;
    }
    .row .name {
      font-size: 14px;
    }
  }
</style>
