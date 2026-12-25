<script lang="ts">
  // "Where are they?" for several cards of a deck at once: here (from the boxes), a proxy, in a box,
  // owned (a copy not recorded yet), or to the maybeboard / main deck. One step to undo.
  import { t } from "$lib/i18n";
  const tsl = t.slots;
  import Sheet from "$lib/Sheet.svelte";
  import { keep, markOwned, places, remember, setCardsPlace, setSlotsBoard, type Place, type SlotView } from "$lib/api";
  import { cnText } from "$lib/cardnames.svelte";

  type To = "here" | "proxy" | "box" | "owned" | "maybe" | "main";
  let {
    deckId,
    slots,
    boards = true,
    onclose,
    ondone,
  }: {
    deckId: number;
    slots: SlotView[];
    /** Offer the maybeboard and the main deck too. */
    boards?: boolean;
    onclose: () => void;
    ondone: (message: string) => unknown;
  } = $props();

  const basic = (s: SlotView) => /^Basic /.test(s.type_line);
  const n = (f: (s: SlotView) => boolean) => slots.filter((s) => !basic(s) && f(s)).length;
  const fromBoxes = $derived(n((s) => s.here < s.qty && s.elsewhere.some((e) => e.kind === "box")));
  const short = $derived(n((s) => s.here + s.proxies < s.qty));
  const inside = $derived(n((s) => s.here + s.proxies > 0));
  const real = $derived(slots.filter((s) => !basic(s)).reduce((k, s) => k + s.here, 0));
  const unrecorded = $derived(n((s) => s.here < s.qty && !s.elsewhere.length));
  const choices = $derived(
    (
      [
        ["here", tsl.placeHere, tsl.placeHereNote(fromBoxes), fromBoxes],
        ["proxy", tsl.proxy, tsl.placeProxyNote(short), short],
        ["box", tsl.inABox, tsl.placeBoxNote(inside), inside],
        ["owned", tsl.placeOwned, tsl.placeOwnedNote(unrecorded), unrecorded],
        ...(boards
          ? [
              ["maybe", tsl.maybeboard, tsl.placeMaybeNote, slots.filter((s) => s.board === "main").length],
              ["main", tsl.mainDeck, tsl.placeMainNote, slots.filter((s) => s.board === "maybe").length],
            ]
          : []),
      ] as [To, string, string, number][]
    ).filter(([to, , , k]) => k > 0 || (to !== "main" && to !== "maybe")),
  );

  let choice = $state<To | null>(null);
  let boxes = $state<Place[]>([]);
  let box = $state<number | null>(remember("removeToBox", null));
  let busy = $state(false);
  let error = $state("");
  places()
    .then((p) => {
      boxes = p.filter((x) => x.kind === "box");
      if (!boxes.some((b) => b.id === box)) box = boxes[0]?.id ?? null;
    })
    .catch((e) => (error = String(e)));
  const needsBox = $derived(choice === "box" && real > 0);

  const listed = (names: string[]) => [names.slice(0, 3).map(cnText).join(", "), Math.max(0, names.length - 3)] as const;
  async function apply() {
    if (!choice) return;
    busy = true;
    error = "";
    try {
      const oracles = [...new Set(slots.map((s) => s.oracle_id))];
      let m: string;
      if (choice === "maybe" || choice === "main") {
        const from = choice === "maybe" ? "main" : "maybe";
        const ids = slots.filter((s) => s.board === from).map((s) => s.slot_id);
        await setSlotsBoard(deckId, ids, choice);
        m = (choice === "maybe" ? tsl.toMaybe : tsl.toMain)(tsl.nCards(ids.length));
      } else if (choice === "owned") {
        const r = await markOwned(deckId, oracles);
        const parts = [r.added ? tsl.recordedOwned(r.added) : "", r.made_real ? tsl.nowReal(r.made_real) : ""].filter(Boolean);
        m = parts.length ? parts.join(", ") + "." : tsl.nothingToMark;
        if (r.skipped.length) m += ` ${tsl.leftAlone(...listed(r.skipped))}`;
      } else {
        if (needsBox) keep("removeToBox", box);
        const r = await setCardsPlace(deckId, oracles, choice, needsBox ? box : null);
        m = tsl.placed[choice](r.changed);
        if (r.skipped.length) m += ` ${(choice === "proxy" ? tsl.realStay : tsl.noneInBox)(...listed(r.skipped))}`;
      }
      await ondone(m);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<Sheet label={tsl.whereAre(slots.length)} {onclose} width={560}>
  <h3 class="sheet-title">{tsl.whereAre(slots.length)}</h3>
  <div class="choices" role="radiogroup" aria-label={tsl.whereAre(slots.length)}>
    {#each choices as [to, label, note, k] (to)}
      <button role="radio" aria-checked={choice === to} class:on={choice === to} disabled={!k} onclick={() => (choice = to)}>
        <b>{label}</b><small>{note}</small>
      </button>
    {/each}
  </div>
  {#if needsBox}
    <label class="boxpick">
      {tsl.realGo(real)}
      <select bind:value={box}>
        {#each boxes as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
      </select>
    </label>
    {#if !boxes.length}<p class="error">{tsl.boxFirst}</p>{/if}
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
  <div class="sheet-acts">
    <button class="primary" disabled={busy || !choice || (needsBox && box === null)} onclick={apply}>{tsl.apply}</button>
    <button onclick={onclose}>{t.common.cancel}</button>
  </div>
</Sheet>

<style>
  .sheet-title {
    margin: 0 0 10px;
  }
  .choices {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .choices button {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    text-align: left;
    padding: 10px 14px;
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
  .boxpick {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin: 12px 0 0;
  }
  .sheet-acts {
    display: flex;
    gap: 8px;
    margin-top: 14px;
  }
  .error {
    color: var(--danger);
  }
</style>
