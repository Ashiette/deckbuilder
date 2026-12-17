<script lang="ts">
  // "Gather from boxes": putting a deck together by hand, one box at a time. The cards the deck
  // still needs (proxies count as needed: a real copy replaces them) listed under each box that holds
  // them; tick each one as you take it out. Ticks are kept if you leave; "Done with <box>" moves that
  // box's ticked cards into the deck (one undoable step).
  import { onMount } from "svelte";
  import Check from "@lucide/svelte/icons/check";
  import Package from "@lucide/svelte/icons/package";
  import Sheet from "$lib/Sheet.svelte";
  import { cardImage, deckView, gatherFromBoxes, keep, pullFromBoxes, remember, type DeckView, type SlotView } from "$lib/api";

  let { deckId, onclose, onchange }: { deckId: number; onclose: () => void; onchange?: () => void } = $props();

  let deck = $state<DeckView | null>(null);
  // svelte-ignore state_referenced_locally
  const store = `gather-${deckId}`;
  // "card|box" → copies ticked.
  let ticks = $state<Record<string, number>>(remember(store, {}));
  let busy = $state(false);
  let message = $state("");
  let error = $state("");

  async function load() {
    try {
      deck = await deckView(deckId);
    } catch (e) {
      error = String(e);
    }
  }
  onMount(load);
  $effect(() => keep(store, ticks));

  // Per card (main and commander boards together): copies still to bring.
  type Need = { s: SlotView; need: number };
  const needs = $derived.by(() => {
    const m = new Map<string, Need>();
    for (const s of deck?.slots ?? []) {
      if (s.board === "maybe") continue;
      const n = m.get(s.oracle_id);
      if (n) n.need += s.qty;
      else m.set(s.oracle_id, { s, need: s.qty });
    }
    for (const n of m.values()) n.need = Math.max(0, n.need - n.s.here);
    return [...m.values()].filter((n) => n.need > 0);
  });
  const key = (oracle: string, box: number) => `${oracle}|${box}`;
  const ticked = (oracle: string, box: number) => ticks[key(oracle, box)] ?? 0;
  const tickedElsewhere = (oracle: string, box: number) =>
    Object.entries(ticks).reduce((t, [k, v]) => (k.startsWith(`${oracle}|`) && k !== key(oracle, box) ? t + v : t), 0);

  // Boxes, the one with the most cards to take first; in each, the cards by name.
  type Row = { s: SlotView; can: number };
  const boxes = $derived.by(() => {
    const m = new Map<number, { id: number; name: string; rows: Row[] }>();
    for (const { s, need } of needs) {
      for (const e of s.elsewhere.filter((e) => e.kind === "box")) {
        const can = Math.min(e.qty, need - tickedElsewhere(s.oracle_id, e.location_id));
        if (can <= 0 && !ticked(s.oracle_id, e.location_id)) continue;
        const b = m.get(e.location_id) ?? { id: e.location_id, name: e.name, rows: [] };
        b.rows.push({ s, can: Math.max(can, ticked(s.oracle_id, e.location_id)) });
        m.set(e.location_id, b);
      }
    }
    const list = [...m.values()];
    for (const b of list) b.rows.sort((x, y) => x.s.name.localeCompare(y.s.name));
    return list.sort((a, b) => b.rows.length - a.rows.length || a.name.localeCompare(b.name));
  });
  const boxTicked = (id: number) => Object.entries(ticks).reduce((t, [k, v]) => (k.endsWith(`|${id}`) ? t + v : t), 0);
  const allTicked = $derived(Object.values(ticks).reduce((t, v) => t + v, 0));
  const toTake = $derived(needs.reduce((t, n) => t + (n.s.elsewhere.some((e) => e.kind === "box") ? n.need : 0), 0));

  // A tap: one more copy taken (up to what the deck needs from this box), then back to none.
  function tap(r: Row, box: number) {
    const k = key(r.s.oracle_id, box);
    const now = ticks[k] ?? 0;
    if (now >= r.can) delete ticks[k];
    else ticks[k] = now + 1;
  }
  function tickBox(id: number, rows: Row[]) {
    const all = rows.every((r) => ticked(r.s.oracle_id, id) >= r.can);
    for (const r of rows) {
      if (all) delete ticks[key(r.s.oracle_id, id)];
      else ticks[key(r.s.oracle_id, id)] = r.can;
    }
  }

  async function move(only: number | null) {
    const items: [string, number, number][] = Object.entries(ticks)
      .map(([k, v]) => {
        const [oracle, box] = k.split("|");
        return [oracle, Number(box), v] as [string, number, number];
      })
      .filter(([, box, v]) => v > 0 && (only === null || box === only));
    if (!items.length) return;
    busy = true;
    message = "";
    try {
      const r = await gatherFromBoxes(deckId, items);
      for (const [oracle, box] of items) delete ticks[key(oracle, box)];
      message = `${r.moved} card${r.moved === 1 ? "" : "s"} now in ${deck?.name}.${r.proxies_removed ? ` ${r.proxies_removed} prox${r.proxies_removed === 1 ? "y" : "ies"} taken out.` : ""}`;
      await load();
      onchange?.();
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }
  async function everything() {
    busy = true;
    message = "";
    try {
      const r = await pullFromBoxes(deckId);
      ticks = {};
      message = `${r.moved} card${r.moved === 1 ? "" : "s"} pulled from boxes.`;
      await load();
      onchange?.();
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }
  // Ticks for cards no longer needed (moved some other way) are forgotten.
  $effect(() => {
    if (!deck) return;
    for (const k of Object.keys(ticks)) {
      const [oracle] = k.split("|");
      if (!needs.some((n) => n.s.oracle_id === oracle)) delete ticks[k];
    }
  });
</script>

<Sheet label="Gather from boxes" {onclose} width={600}>
  <h3 class="title">Gather from boxes</h3>
  {#if error}
    <p class="error">{error}</p>
  {:else if !deck}
    <p class="muted">Loading…</p>
  {:else if !boxes.length}
    <p class="done"><Check size={18} /> Nothing left to take from a box for {deck.name}.</p>
  {:else}
    <p class="muted intro">
      {toTake} card{toTake === 1 ? "" : "s"} for {deck.name} in {boxes.length} box{boxes.length === 1 ? "" : "es"}. Tick each card as you take it out; your ticks are kept
      until you move them.
    </p>
    {#if message}<p class="message" role="status">{message}</p>{/if}
    {#each boxes as b (b.id)}
      {@const n = boxTicked(b.id)}
      {@const all = b.rows.every((r) => ticked(r.s.oracle_id, b.id) >= r.can)}
      <section class="box lpanel">
        <header>
          <Package size={16} />
          <strong>{b.name}</strong>
          <span class="muted">{n}/{b.rows.reduce((t, r) => t + r.can, 0)}</span>
          <button class="link" onclick={() => tickBox(b.id, b.rows)}>{all ? "Untick all" : "Tick all"}</button>
        </header>
        <ul>
          {#each b.rows as r (r.s.oracle_id)}
            {@const t = ticked(r.s.oracle_id, b.id)}
            <li>
              <button class="row" class:on={t >= r.can} class:part={t > 0 && t < r.can} aria-pressed={t >= r.can} onclick={() => tap(r, b.id)}>
                <span class="tick">{#if t >= r.can}<Check size={15} />{:else if t}{t}{/if}</span>
                <img src={cardImage(r.s.scryfall_id, "art_crop")} alt="" loading="lazy" />
                <span class="nm">{r.s.name}{r.can > 1 ? ` ×${r.can}` : ""}</span>
              </button>
            </li>
          {/each}
        </ul>
        <button class="primary boxdone" disabled={busy || !n} onclick={() => move(b.id)}>
          Done with {b.name}{n ? ` · move ${n}` : ""}
        </button>
      </section>
    {/each}
    <div class="acts">
      {#if allTicked}<button class="pill" disabled={busy} onclick={() => move(null)}>Move every ticked card ({allTicked})</button>{/if}
      <button class="pill" disabled={busy} onclick={everything}>Move everything without ticking</button>
    </div>
  {/if}
</Sheet>

<style>
  .title {
    margin: 0 0 6px;
  }
  .intro {
    margin: 0 0 12px;
    font-size: 13.5px;
  }
  .done {
    display: flex;
    gap: 8px;
    align-items: center;
    color: var(--good, #3ddc97);
  }
  .message {
    margin: 0 0 10px;
    font-size: 13.5px;
  }
  .box {
    padding: 10px 12px 12px;
    margin-bottom: 12px;
  }
  .box header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
  }
  .box header strong {
    flex: 1;
  }
  .link {
    border: none;
    background: none;
    color: var(--a1);
    font: inherit;
    font-size: 13px;
    padding: 4px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 4px;
    border: none;
    border-radius: 10px;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
  }
  .row.on .nm {
    color: var(--muted);
    text-decoration: line-through;
  }
  .row.on img {
    opacity: 0.5;
  }
  .tick {
    flex: none;
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 7px;
    border: 2px solid var(--edge);
    font-size: 12px;
    font-weight: 700;
  }
  .row.on .tick {
    background: var(--a1);
    border-color: var(--a1);
    color: var(--on-accent);
  }
  .row.part .tick {
    border-color: var(--a1);
    color: var(--a1);
  }
  img {
    width: 52px;
    height: 38px;
    object-fit: cover;
    border-radius: 7px;
    flex: none;
  }
  .nm {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .boxdone {
    width: 100%;
    margin-top: 8px;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .error {
    color: var(--danger);
  }
</style>
