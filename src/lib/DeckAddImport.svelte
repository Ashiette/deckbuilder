<script lang="ts">
  // Adding a list to an existing deck (the deck's "Import cards", Settings › Import into a deck):
  // 1. the list (pasted, or a TXT / ManaBox CSV file), 2. the check (what is new, where you have it,
  // what was not found), 3. "Where are they?" (WhereSheet, as for "+ Add card"), which adds them.
  // A card already in the deck is not doubled: only the copies missing from it come in.
  import FileText from "@lucide/svelte/icons/file-text";
  import ClipboardPaste from "@lucide/svelte/icons/clipboard-paste";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import { addToDeckList, cardImage, deckView, keep, previewAddToDeck, remember, type AddPreview, type DeckView } from "$lib/api";
  import WhereSheet, { type WhereCard } from "$lib/WhereSheet.svelte";

  let { deckId, ondone, onreplace }: { deckId: number; ondone: (message: string) => void; onreplace?: () => void } = $props();

  type Line = AddPreview["lines"][number];
  let source = $state<"paste" | "file">(remember("importSource", "paste"));
  let text = $state("");
  let fileName = $state("");
  let preview = $state<AddPreview | null>(null);
  let deck = $state<DeckView | null>(null);
  let busy = $state("");
  let error = $state("");
  let asking = $state(false);
  let showSame = $state(false);
  $effect(() => keep("importSource", source));

  const missing = (l: Line) => Math.max(0, l.qty - l.in_deck);
  const fresh = $derived((preview?.lines ?? []).filter((l) => l.board === "main" && missing(l) > 0));
  const maybe = $derived((preview?.lines ?? []).filter((l) => l.board === "maybe" && l.in_deck === 0));
  const same = $derived((preview?.lines ?? []).filter((l) => !fresh.includes(l) && !maybe.includes(l)));
  const freshCount = $derived(fresh.reduce((n, l) => n + missing(l), 0));
  const notFound = $derived([...(preview?.unmatched ?? []), ...(preview?.errors ?? [])]);

  const whereText = (l: Line) =>
    l.in_boxes ? `${l.in_boxes} in ${l.in_boxes > 1 ? "boxes" : "a box"}` : l.in_other_decks ? `in ${l.in_other_decks} other deck${l.in_other_decks > 1 ? "s" : ""}` : "not owned";
  const whereCls = (l: Line) => (l.in_boxes ? "box" : l.in_other_decks ? "deck" : "none");

  async function pick(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    input.value = "";
    if (!f) return;
    fileName = f.name;
    text = await f.text();
    await check();
  }

  async function check() {
    if (!text.trim()) return;
    busy = "Checking the list…";
    error = "";
    try {
      [preview, deck] = await Promise.all([previewAddToDeck(deckId, text), deckView(deckId)]);
    } catch (e) {
      error = String(e);
    } finally {
      busy = "";
    }
  }

  const whereCards = $derived<WhereCard[]>(
    fresh.map((l) => ({
      oracle_id: l.oracle_id,
      name: l.name,
      scryfall_id: l.scryfall_id,
      qty: missing(l),
      in_boxes: l.in_boxes,
      in_decks: l.in_other_decks ? [`${l.in_other_decks} other deck${l.in_other_decks > 1 ? "s" : ""}`] : [],
    })),
  );

  // Maybeboard cards only go on the list; then the deck is done.
  async function finish(message: string) {
    asking = false;
    try {
      for (const l of maybe) for (let i = 0; i < l.qty; i++) await addToDeckList(deckId, l.oracle_id, "maybe");
    } catch (e) {
      error = String(e);
      return;
    }
    ondone(message + (maybe.length ? ` ${maybe.length} on the maybeboard.` : ""));
  }

  async function next() {
    if (fresh.length) asking = true;
    else await finish(`${maybe.length ? "" : "Nothing new: "}${deck?.name ?? "The deck"} already has every card of the list.`);
  }
</script>

<div class="imp">
  {#if !preview}
    <div class="seg" role="tablist" aria-label="Where the list comes from">
      <button role="tab" aria-selected={source === "paste"} class:on={source === "paste"} onclick={() => (source = "paste")}><ClipboardPaste size={16} /> Paste</button>
      <button role="tab" aria-selected={source === "file"} class:on={source === "file"} onclick={() => (source = "file")}><FileText size={16} /> File</button>
    </div>
    {#if source === "paste"}
      <textarea bind:value={text} rows="8" placeholder={"1 Sol Ring\n1 Arcane Signet\n2 Counterspell\n…"} aria-label="The list"></textarea>
      <p class="hint">One card a line, the number first. From EDHREC: Export › Plain text.</p>
      <button class="primary" disabled={!!busy || !text.trim()} onclick={check}>{busy || "Check the list"}</button>
    {:else}
      <label class="drop">
        <FileText size={26} />
        <b>{busy || "Choose a file"}</b>
        <small>A TXT decklist or a ManaBox CSV</small>
        <input type="file" accept=".txt,.csv,text/plain,text/csv" onchange={pick} disabled={!!busy} />
      </label>
    {/if}
    {#if onreplace}<button class="link" onclick={onreplace}>Replace the deck's whole list instead…</button>{/if}
  {:else}
    <button class="back" onclick={() => ((preview = null), (showSame = false))}><ChevronLeft size={18} /> {fileName || "Change the list"}</button>
    <div class="sum">
      <span class="chip new"><b>{freshCount}</b> new</span>
      {#if same.length}<span class="chip"><b>{same.length}</b> already in the deck</span>{/if}
      {#if maybe.length}<span class="chip"><b>{maybe.length}</b> maybeboard</span>{/if}
      {#if notFound.length}<span class="chip bad"><b>{notFound.length}</b> not found</span>{/if}
    </div>

    {#if notFound.length}
      <div class="warn">
        <TriangleAlert size={18} />
        <span><b>Not found, left out:</b> {notFound.join(" · ")}</span>
      </div>
    {/if}

    {#if fresh.length}
      <h4>New to the deck</h4>
      <ul>
        {#each fresh as l (l.oracle_id)}
          <li>
            <img src={cardImage(l.scryfall_id, "art_crop")} alt="" loading="lazy" />
            <span class="nm"><b>{l.name}{missing(l) > 1 ? ` ×${missing(l)}` : ""}</b></span>
            <span class="tag {whereCls(l)}">{whereText(l)}</span>
          </li>
        {/each}
      </ul>
    {/if}
    {#if maybe.length}
      <h4>Maybeboard</h4>
      <ul>
        {#each maybe as l (l.oracle_id)}
          <li>
            <img src={cardImage(l.scryfall_id, "art_crop")} alt="" loading="lazy" />
            <span class="nm"><b>{l.name}</b></span>
            <span class="tag {whereCls(l)}">{whereText(l)}</span>
          </li>
        {/each}
      </ul>
    {/if}
    {#if same.length}
      <button class="link" onclick={() => (showSame = !showSame)}>{showSame ? "Hide" : "Show"} the {same.length} already in the deck</button>
      {#if showSame}
        <ul class="same">
          {#each same as l (l.oracle_id + l.board)}<li><span class="nm">{l.name}</span></li>{/each}
        </ul>
      {/if}
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
    <div class="acts">
      <button class="primary" disabled={!!busy} onclick={next}>
        {fresh.length ? `Next · where ${freshCount > 1 ? "are they" : "is it"}?` : maybe.length ? "Add to the maybeboard" : "Done"}
      </button>
    </div>
  {/if}
  {#if error && !preview}<p class="error">{error}</p>{/if}
</div>

{#if asking && deck}
  <WhereSheet
    {deck}
    cards={whereCards}
    title={freshCount > 1 ? `Where are these ${freshCount} cards?` : ""}
    onclose={() => (asking = false)}
    ondone={finish}
  />
{/if}

<style>
  .imp {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .seg {
    display: flex;
    padding: 4px;
    border-radius: 999px;
    background: var(--glass-strong);
    border: 1px solid var(--edge);
  }
  .seg button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 8px;
    border: none;
    border-radius: 999px;
    background: none;
    color: var(--muted);
    font: inherit;
  }
  .seg button.on {
    background: color-mix(in srgb, var(--a1) 22%, transparent);
    color: var(--text);
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    padding: 12px;
    border-radius: 14px;
    border: 1px solid var(--edge);
    background: var(--glass);
    color: inherit;
    font: 14px/1.5 ui-monospace, monospace;
    resize: vertical;
  }
  .hint {
    margin: -4px 2px 0;
    font-size: 12.5px;
    color: var(--muted);
  }
  .drop {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 28px 16px;
    border: 1.5px dashed var(--faint);
    border-radius: 16px;
    cursor: pointer;
    color: var(--text);
  }
  .drop :global(svg) {
    color: var(--a1);
  }
  .drop small {
    color: var(--muted);
  }
  .drop input {
    display: none;
  }
  .link {
    align-self: flex-start;
    background: none;
    border: none;
    padding: 2px 0;
    color: var(--muted);
    text-decoration: underline;
    font: inherit;
    font-size: 13.5px;
  }
  .back {
    align-self: flex-start;
    display: flex;
    align-items: center;
    gap: 4px;
    background: none;
    border: none;
    padding: 2px 0;
    color: var(--a1);
    font: inherit;
  }
  .sum {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    padding: 5px 11px;
    border-radius: 999px;
    border: 1px solid var(--edge);
    background: var(--glass);
    font-size: 13px;
  }
  .chip.new {
    border-color: var(--a1);
  }
  .chip.bad {
    color: var(--danger);
  }
  .warn {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    font-size: 13.5px;
  }
  .warn :global(svg) {
    color: var(--danger);
    flex: none;
    margin-top: 1px;
  }
  h4 {
    margin: 6px 0 0;
    font-size: 13px;
    color: var(--muted);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 0;
    border-bottom: 1px solid var(--edge);
  }
  li img {
    width: 52px;
    height: 38px;
    object-fit: cover;
    border-radius: 7px;
    flex: none;
  }
  .nm {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .same li {
    padding: 4px 0;
    color: var(--muted);
    font-size: 14px;
  }
  .tag {
    flex: none;
    font-size: 12px;
    padding: 3px 9px;
    border-radius: 999px;
    border: 1px solid var(--edge);
  }
  .tag.box {
    color: var(--win);
  }
  .tag.deck {
    color: var(--info);
  }
  .tag.none {
    color: var(--danger);
  }
  .acts {
    position: sticky;
    bottom: 0;
    padding: 10px 0 4px;
    background: var(--bg);
  }
  .acts .primary {
    width: 100%;
  }
  .error {
    color: var(--danger);
  }
</style>
