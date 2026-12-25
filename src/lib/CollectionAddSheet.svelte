<script lang="ts">
  // "+ Add cards" (Collection): record cards you got (bought, opened, traded) without a CSV.
  // Choose the box (or a new one), find cards (the ones the app knows as you type, every card on
  // Scryfall with Enter), tap to add them; each line has its copies, foil and printing.
  import { cn } from "$lib/cardnames.svelte";
  import { onMount } from "svelte";
  import SearchIcon from "@lucide/svelte/icons/search";
  import Minus from "@lucide/svelte/icons/minus";
  import Plus from "@lucide/svelte/icons/plus";
  import X from "@lucide/svelte/icons/x";
  import ScanLine from "@lucide/svelte/icons/scan-line";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import Sheet from "$lib/Sheet.svelte";
  import { t } from "$lib/i18n";
  const ta = t.collection.add;
  import { addToBox, cardImage, cardPrintings, findCards, keep, places, remember, type Place, type PrintingChoice, type Suggestion } from "$lib/api";

  let { onclose, onscan, ondone }: { onclose: () => void; onscan: () => void; ondone: (message: string) => void } = $props();

  type Line = { oracle_id: string; name: string; scryfall_id: string; label: string; qty: number; foil: boolean };
  let boxes = $state<Place[]>([]);
  let box = $state<number | "new" | null>(remember("addToBox", null));
  let newBox = $state("");
  let q = $state("");
  let local = $state<Suggestion[]>([]);
  let online = $state<Suggestion[] | null>(null);
  let lines = $state<Line[]>([]);
  let busy = $state("");
  let error = $state("");
  let printingsFor = $state<Line | null>(null);
  let printings = $state<PrintingChoice[] | null>(null);
  let input: HTMLInputElement | undefined = $state();

  onMount(async () => {
    input?.focus();
    boxes = (await places()).filter((p) => p.kind === "box");
    if (box === null || (box !== "new" && !boxes.some((b) => b.id === box))) box = boxes[0]?.id ?? "new";
  });

  // As you type: the cards the app already knows (a short pause first).
  let timer: ReturnType<typeof setTimeout> | undefined;
  function typed() {
    online = null;
    clearTimeout(timer);
    const query = q.trim();
    if (query.length < 2) return void (local = []);
    timer = setTimeout(async () => {
      try {
        const r = await findCards(query, false);
        if (q.trim() === query) local = r;
      } catch (e) {
        error = String(e);
      }
    }, 200);
  }
  async function scryfall() {
    const query = q.trim();
    if (query.length < 2) return;
    busy = ta.searching;
    error = "";
    try {
      online = (await findCards(query, true)).filter((c) => !local.some((l) => l.oracle_id === c.oracle_id));
    } catch (e) {
      error = String(e);
    } finally {
      busy = "";
    }
  }

  const where = (c: Suggestion) =>
    c.owned === 0 ? ta.none : [c.in_boxes ? ta.inBoxes(c.in_boxes) : "", c.in_decks.length ? t.collection.inPlaces(c.in_decks.join(", ")) : ""].filter(Boolean).join(" · ");
  const count = (c: Suggestion) => lines.filter((l) => l.oracle_id === c.oracle_id).reduce((n, l) => n + l.qty, 0);

  // Tapping a card adds one copy (another tap, one more).
  function add(c: Suggestion) {
    const l = lines.find((x) => x.oracle_id === c.oracle_id && !x.foil);
    if (l) l.qty++;
    else lines.push({ oracle_id: c.oracle_id!, name: c.name, scryfall_id: c.scryfall_id ?? "", label: "", qty: 1, foil: false });
  }
  const total = $derived(lines.reduce((n, l) => n + l.qty, 0));
  const boxName = $derived(box === "new" ? newBox.trim() : (boxes.find((b) => b.id === box)?.name ?? ""));

  async function choosePrinting(l: Line) {
    printingsFor = l;
    printings = null;
    try {
      printings = await cardPrintings(l.oracle_id);
    } catch (e) {
      error = String(e);
      printingsFor = null;
    }
  }
  function pickPrinting(p: PrintingChoice) {
    if (!printingsFor) return;
    printingsFor.scryfall_id = p.scryfall_id;
    printingsFor.label = `${p.set_code.toUpperCase()} #${p.collector_number}`;
    printingsFor = null;
  }

  async function save() {
    busy = ta.adding;
    error = "";
    try {
      const [id, n] = await addToBox(
        box === "new" ? null : box,
        box === "new" ? newBox.trim() : null,
        lines.map((l) => [l.scryfall_id, l.qty, l.foil]),
      );
      keep("addToBox", id);
      ondone(ta.done(n, boxName));
    } catch (e) {
      error = String(e);
    } finally {
      busy = "";
    }
  }
</script>

{#snippet result(c: Suggestion)}
  <li>
    <button class="res" class:on={count(c) > 0} onclick={() => add(c)}>
      <img src={cardImage(c.scryfall_id ?? "", "art_crop")} alt="" loading="lazy" />
      <span class="nm"><b>{cn(c.name, c.oracle_id)}</b><small class="muted">{where(c)}</small></span>
      <span class="badge">{count(c) ? `+${count(c)}` : ""}<Plus size={16} /></span>
    </button>
  </li>
{/snippet}

<Sheet label={t.collection.addCards} {onclose} width={600}>
  <h3 class="sheet-title">{ta.title}</h3>
  <button class="pill scan" onclick={onscan}><ScanLine size={16} /> {t.scan.withCamera}</button>
  <label class="boxrow">
    {ta.intoBox}
    <select bind:value={box} aria-label={ta.box}>
      {#each boxes as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
      <option value="new">{ta.newBox}</option>
    </select>
    {#if box === "new"}<input class="newbox" bind:value={newBox} placeholder={ta.itsName} aria-label={ta.newBoxName} />{/if}
  </label>

  {#if lines.length}
    <h4>{ta.toAdd(total)}</h4>
    <ul class="lines">
      {#each lines as l, i (i)}
        <li>
          <img src={cardImage(l.scryfall_id, "art_crop")} alt="" />
          <span class="nm">
            <b>{cn(l.name, l.oracle_id)}</b>
            <span class="opts">
              <button class="mini" onclick={() => choosePrinting(l)}>{l.label || ta.printing}</button>
              <button class="mini" class:on={l.foil} aria-pressed={l.foil} onclick={() => (l.foil = !l.foil)}><Sparkles size={13} /> {t.collection.foil}</button>
            </span>
          </span>
          <span class="qty">
            <button class="round q" onclick={() => (l.qty > 1 ? l.qty-- : lines.splice(i, 1))} aria-label={l.qty > 1 ? ta.oneFewer : ta.takeOff}>
              {#if l.qty > 1}<Minus size={15} />{:else}<X size={15} />{/if}
            </button>
            <b>{l.qty}</b>
            <button class="round q" onclick={() => l.qty++} aria-label={ta.oneMore}><Plus size={15} /></button>
          </span>
        </li>
      {/each}
    </ul>
  {/if}

  <form class="find" onsubmit={(e) => (e.preventDefault(), scryfall())}>
    <SearchIcon size={16} />
    <input bind:this={input} type="search" bind:value={q} oninput={typed} placeholder={ta.cardName} aria-label={ta.cardName} enterkeyhint="search" />
  </form>
  {#if q.trim().length >= 2}
    {#if local.length}
      <ul class="results">{#each local as c (c.oracle_id)}{@render result(c)}{/each}</ul>
    {/if}
    {#if online === null}
      <button class="pill more" disabled={!!busy} onclick={scryfall}><SearchIcon size={15} /> {busy || ta.searchEvery}</button>
    {:else if online.length}
      <h4>{ta.everyCard}</h4>
      <ul class="results">{#each online as c (c.oracle_id)}{@render result(c)}{/each}</ul>
    {:else}
      <p class="muted small">{ta.nothingElse}</p>
    {/if}
  {:else if !lines.length}
    <p class="muted small">{ta.tapHint}</p>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
  <div class="acts">
    <button class="primary" disabled={!!busy || !lines.length || !boxName} onclick={save}>
      {lines.length ? ta.addN(total, boxName) : t.collection.addCards}
    </button>
    <button onclick={onclose}>{t.common.cancel}</button>
  </div>
</Sheet>

{#if printingsFor}
  <Sheet label={ta.choosePrinting} onclose={() => (printingsFor = null)} width={640}>
    <h3 class="sheet-title">{ta.whichPrinting(cn(printingsFor.name, printingsFor.oracle_id))}</h3>
    {#if !printings}
      <p class="muted">{ta.loadingPrintings}</p>
    {:else}
      <div class="prints">
        {#each printings as p (p.scryfall_id)}
          <button class="print" class:on={p.scryfall_id === printingsFor.scryfall_id} onclick={() => pickPrinting(p)}>
            <img src={cardImage(p.scryfall_id, "normal")} alt="{p.set_name} #{p.collector_number}" loading="lazy" />
            <small>{p.set_code.toUpperCase()} #{p.collector_number}{p.owned ? ` · ${t.collection.owned(p.owned)}` : ""}</small>
          </button>
        {/each}
      </div>
    {/if}
  </Sheet>
{/if}

<style>
  .sheet-title {
    margin: 0 0 10px;
  }
  .scan {
    min-height: 44px;
    padding: 0 16px;
    margin-bottom: 12px;
    font-size: 15px;
  }
  .boxrow {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-bottom: 12px;
  }
  .boxrow select,
  .newbox {
    padding: 8px 10px;
    border-radius: calc(10px * var(--rs));
    border: 1px solid var(--edge);
    background: var(--glass);
    color: inherit;
    font: inherit;
  }
  .newbox {
    flex: 1;
    min-width: 140px;
  }
  .find {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    margin-top: 10px;
    border-radius: var(--r-pill);
    border: 1px solid var(--edge);
    background: var(--glass);
  }
  .find input {
    flex: 1;
    min-width: 0;
    border: none;
    background: none;
    padding: 10px 0;
    font: inherit;
    color: inherit;
    outline: none;
  }
  h4 {
    margin: 12px 0 4px;
    font-size: 13px;
    color: var(--muted);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .res {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 6px;
    border: none;
    border-radius: calc(10px * var(--rs));
    background: none;
    text-align: left;
    color: inherit;
    font: inherit;
  }
  .res.on {
    background: color-mix(in srgb, var(--a1) 14%, transparent);
  }
  img {
    width: 56px;
    height: 41px;
    object-fit: cover;
    border-radius: calc(8px * var(--rs));
    flex: none;
  }
  .nm {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .nm b {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .badge {
    flex: none;
    display: flex;
    align-items: center;
    gap: 2px;
    color: var(--a1);
    font-weight: 700;
    font-size: 13px;
  }
  .lines li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 0;
    border-bottom: 1px solid var(--edge);
  }
  .opts {
    display: flex;
    gap: 6px;
  }
  .mini {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 9px;
    border-radius: var(--r-pill);
    border: 1px solid var(--edge);
    background: none;
    color: var(--muted);
    font: inherit;
    font-size: 12px;
  }
  .mini.on {
    color: var(--a1);
    border-color: var(--a1);
  }
  .qty {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .qty b {
    min-width: 2ch;
    text-align: center;
  }
  .round.q {
    width: 32px;
    height: 32px;
  }
  .more {
    margin-top: 10px;
  }
  .small {
    font-size: 12.5px;
  }
  .error {
    color: var(--danger);
  }
  .acts {
    position: sticky;
    bottom: 0;
    display: flex;
    gap: 8px;
    margin-top: 12px;
    padding: 10px 0 4px;
    background: var(--bg);
  }
  .prints {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
    gap: 10px;
  }
  .print {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 4px;
    border: 2px solid transparent;
    border-radius: calc(12px * var(--rs));
    background: none;
    color: inherit;
  }
  .print.on {
    border-color: var(--a1);
  }
  .print img {
    width: 100%;
    height: auto;
    aspect-ratio: 63 / 88;
    border-radius: calc(7px * var(--rs));
  }
</style>
