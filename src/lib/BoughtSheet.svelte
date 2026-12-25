<script lang="ts">
  // "I bought it" (wishlist, shopping list): how many, which printing and finish, and where the cards
  // are now: the deck they were for (first choice) or a box. In a deck they replace its proxies.
  // The wishlist then asks for that many fewer.
  import { onMount } from "svelte";
  import { t } from "$lib/i18n";
  const tl = t.lists;
  import Minus from "@lucide/svelte/icons/minus";
  import Plus from "@lucide/svelte/icons/plus";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import Sheet from "$lib/Sheet.svelte";
  import { bought, cardImage, cardPrintings, keep, places, remember, type Place, type PrintingChoice } from "$lib/api";

  let {
    name,
    oracleId,
    scryfallId,
    qty: wanted = 1,
    decks = [],
    wishId = null,
    onclose,
    ondone,
  }: {
    name: string;
    oracleId: string;
    scryfallId: string;
    qty?: number;
    /** The decks the card was wanted for (the first is the default place). */
    decks?: { id: number; name: string }[];
    wishId?: number | null;
    onclose: () => void;
    ondone: (message: string) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let qty = $state(Math.max(1, wanted));
  // svelte-ignore state_referenced_locally
  let sid = $state(scryfallId);
  let label = $state("");
  let foil = $state(false);
  // svelte-ignore state_referenced_locally
  let to = $state<number | "box">(decks[0]?.id ?? "box");
  let boxes = $state<Place[]>([]);
  let box = $state<number | null>(remember("boughtBox", null));
  let printings = $state<PrintingChoice[] | null>(null);
  let choosing = $state(false);
  let busy = $state(false);
  let error = $state("");

  onMount(async () => {
    boxes = (await places()).filter((p) => p.kind === "box");
    if (box === null || !boxes.some((b) => b.id === box)) box = boxes[0]?.id ?? null;
  });

  async function showPrintings() {
    choosing = !choosing;
    if (!choosing || printings) return;
    try {
      printings = await cardPrintings(oracleId);
    } catch (e) {
      error = String(e);
      choosing = false;
    }
  }
  function pick(p: PrintingChoice) {
    sid = p.scryfall_id;
    label = `${p.set_code.toUpperCase()} #${p.collector_number}`;
    choosing = false;
  }

  const place = $derived(to === "box" ? box : to);
  const placeName = $derived(to === "box" ? tl.boxName(boxes.find((b) => b.id === box)?.name ?? "") : (decks.find((d) => d.id === to)?.name ?? ""));

  async function save() {
    if (place === null) return;
    busy = true;
    error = "";
    try {
      if (to === "box") keep("boughtBox", box);
      const r = await bought(sid, qty, foil, place, wishId);
      let m = tl.boughtWhere(qty > 1 ? `${qty} ${name}` : name, placeName);
      if (r.proxies_removed) m += ` ${tl.proxiesOut(r.proxies_removed)}`;
      ondone(m);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<Sheet label={tl.iBought} {onclose} width={520}>
  <div class="head">
    <img src={cardImage(sid, "art_crop")} alt="" />
    <span><strong>{name}</strong><small class="muted">{tl.boughtLead}</small></span>
  </div>

  <div class="row">
    <span>{tl.howMany}</span>
    <span class="qty">
      <button class="round q" disabled={qty <= 1} onclick={() => qty--} aria-label={tl.oneLess}><Minus size={15} /></button>
      <b>{qty}</b>
      <button class="round q" onclick={() => qty++} aria-label={tl.oneMore}><Plus size={15} /></button>
    </span>
  </div>
  <div class="row">
    <button class="mini" onclick={showPrintings}>{label || tl.printingDots}</button>
    <button class="mini" class:on={foil} aria-pressed={foil} onclick={() => (foil = !foil)}><Sparkles size={13} /> {tl.foil}</button>
  </div>
  {#if choosing}
    {#if !printings}
      <p class="muted small">{tl.loadingPrintings}</p>
    {:else}
      <div class="prints">
        {#each printings as p (p.scryfall_id)}
          <button class="print" class:on={p.scryfall_id === sid} onclick={() => pick(p)}>
            <img src={cardImage(p.scryfall_id, "normal")} alt="{p.set_name} #{p.collector_number}" loading="lazy" />
            <small>{p.set_code.toUpperCase()} #{p.collector_number}</small>
          </button>
        {/each}
      </div>
    {/if}
  {/if}

  <div class="choices" role="radiogroup" aria-label={tl.whereNow}>
    {#each decks as d (d.id)}
      <button role="radio" aria-checked={to === d.id} class:on={to === d.id} onclick={() => (to = d.id)}>
        <b>{tl.inDeck(d.name)}</b><small>{tl.deckFor}</small>
      </button>
    {/each}
    <button role="radio" aria-checked={to === "box"} class:on={to === "box"} onclick={() => (to = "box")}>
      <b>{tl.inABox}</b>
      {#if boxes.length}
        <select bind:value={box} onclick={(e) => e.stopPropagation()} aria-label={tl.box}>
          {#each boxes as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
        </select>
      {:else}
        <small>{tl.noBox}</small>
      {/if}
    </button>
  </div>
  {#if error}<p class="error">{error}</p>{/if}
  <div class="acts">
    <button class="primary" disabled={busy || place === null} onclick={save}>{tl.done}</button>
    <button onclick={onclose}>{t.common.cancel}</button>
  </div>
</Sheet>

<style>
  .head {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-bottom: 12px;
  }
  .head img {
    width: 64px;
    height: 47px;
    object-fit: cover;
    border-radius: calc(8px * var(--rs));
  }
  .head span {
    display: flex;
    flex-direction: column;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 8px 0;
  }
  .row > span:first-child {
    flex: 1;
  }
  .qty {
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
  .mini {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 4px 11px;
    border-radius: var(--r-pill);
    border: 1px solid var(--edge);
    background: none;
    color: var(--muted);
    font: inherit;
    font-size: 13px;
  }
  .mini.on {
    color: var(--a1);
    border-color: var(--a1);
  }
  .prints {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(110px, 1fr));
    gap: 8px;
    margin-bottom: 8px;
  }
  .print {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 3px;
    border: 2px solid transparent;
    border-radius: calc(10px * var(--rs));
    background: none;
    color: inherit;
  }
  .print.on {
    border-color: var(--a1);
  }
  .print img {
    width: 100%;
    aspect-ratio: 63 / 88;
    border-radius: calc(6px * var(--rs));
  }
  .choices {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 12px;
  }
  .choices button {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    text-align: left;
    padding: 12px 14px;
    border-radius: calc(14px * var(--rp));
    border: 1px solid var(--edge);
    background: var(--glass);
  }
  .choices button.on {
    border-color: var(--a1);
    background: color-mix(in srgb, var(--a1) 18%, transparent);
  }
  .choices small {
    color: var(--muted);
    font-size: 12.5px;
  }
  .choices select {
    padding: 6px 8px;
    border-radius: calc(8px * var(--rs));
    border: 1px solid var(--edge);
    background: var(--bg2);
    color: inherit;
    font: inherit;
  }
  .small {
    font-size: 12.5px;
  }
  .error {
    color: var(--danger);
  }
  .acts {
    display: flex;
    gap: 8px;
    margin-top: 14px;
  }
</style>
