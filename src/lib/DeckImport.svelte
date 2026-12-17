<script lang="ts">
  // Importing a decklist, step by step: into which deck (a new one, or one of yours), the list
  // (TXT files, a ManaBox CSV, or pasted text), the check, then the import.
  // Used by the Import tab, and inside a deck with that deck already chosen (`deckId`).
  // Into an existing deck the list is either added (cards already there are not doubled,
  // nothing moves) or replaces the deck's list.
  import { onMount } from "svelte";
  import {
    applyAddToDeck,
    applyDeckImport,
    canPair,
    listLocations,
    nameFromFile,
    previewAddToDeck,
    previewDeckImport,
    type AddPreview,
    type DeckPreview,
    type LocationSummary,
  } from "$lib/api";
  import type { WhereCard } from "$lib/WhereSheet.svelte";

  let {
    deckId = null,
    ondone,
    onadded,
  }: {
    deckId?: number | null;
    ondone: (message: string) => void;
    /** Cards added to an existing deck's list (main deck), so the deck can ask where they are. */
    onadded?: (cards: WhereCard[]) => void;
  } = $props();

  /** One list waiting to be imported; `crowned` = the line numbers chosen as commanders (null = as in the text). */
  type Item = {
    key: string;
    file: string; // "" for pasted text
    name: string; // name of the new deck
    text: string;
    crowned: number[] | null;
    showAll: boolean;
    physical: boolean;
    preview: DeckPreview | null;
    add: AddPreview | null;
    error: string;
  };

  let decks = $state<LocationSummary[]>([]);
  // svelte-ignore state_referenced_locally
  let target = $state<number | "new">(deckId ?? "new");
  let newName = $state("");
  let mode = $state<"add" | "replace">("add");
  let pasteText = $state("");
  let items = $state<Item[]>([]);
  let busy = $state("");

  const existing = $derived(target === "new" ? null : (decks.find((d) => d.id === target) ?? null));
  const adding = $derived(existing !== null && mode === "add");

  onMount(async () => {
    decks = (await listLocations()).filter((l) => l.kind === "deck");
  });

  // ---------- The list ----------

  async function pickFiles(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const files = [...(input.files ?? [])];
    input.value = "";
    const read = await Promise.all(files.map(async (f) => ({ file: f.name, text: await f.text() })));
    // A ManaBox list of a real deck: its cards are in the deck.
    items = read.map((f, i) => item(f.file, nameFromFile(f.file), f.text, true, i));
    await checkAll();
  }

  async function usePasted() {
    // A list from EDHREC or elsewhere: a plan, the cards are wherever they are.
    items = [item("", newName.trim() || "New deck", pasteText, false, 0)];
    pasteText = "";
    await checkAll();
  }

  function item(file: string, name: string, text: string, physical: boolean, i: number): Item {
    return { key: `${Date.now()}-${i}`, file, name, text, crowned: null, showAll: false, physical, preview: null, add: null, error: "" };
  }

  // ---------- The check ----------

  async function check(it: Item) {
    it.error = "";
    try {
      if (existing && mode === "add") {
        it.add = await previewAddToDeck(existing.id, it.text);
        it.preview = null;
      } else {
        const name = existing ? existing.name : target === "new" && items.length === 1 && !it.file ? newName.trim() || it.name : it.name;
        it.name = name;
        it.preview = await previewDeckImport(name, it.text, it.crowned);
        it.add = null;
      }
    } catch (e) {
      it.error = String(e);
    }
  }

  async function checkAll() {
    for (let i = 0; i < items.length; i++) {
      busy = `Checking ${i + 1} of ${items.length}…`;
      await check(items[i]);
    }
    busy = "";
  }

  // Changing the target deck or the way to import checks the lists again.
  async function retarget() {
    if (existing && items.length > 1) items = items.slice(0, 1);
    await checkAll();
  }

  /** Crown a card: it becomes the commander. The previous one is demoted, unless the two can lead together. */
  async function crown(it: Item, line: number) {
    const p = it.preview;
    if (!p) return;
    const current = it.crowned ?? p.lines.filter((l) => l.board === "commander").map((l) => l.line);
    if (current.includes(line)) {
      it.crowned = current.filter((l) => l !== line);
    } else {
      const idOf = (n: number) => p.lines.find((l) => l.line === n)?.scryfall_id ?? "";
      const both = current.length === 1 && (await canPair(idOf(current[0]), idOf(line)).catch(() => false));
      it.crowned = both ? [current[0], line] : [line];
    }
    busy = "Checking…";
    await check(it);
    busy = "";
  }

  function crownLines(it: Item) {
    const lines = it.preview?.lines.filter((l) => l.board !== "maybe") ?? [];
    return it.showAll ? lines : lines.filter((l) => l.can_lead || l.board === "commander");
  }

  /** How much of the list is already owned. */
  function owned(p: DeckPreview) {
    let boxes = 0,
      inDecks = 0,
      missing = 0;
    for (const l of p.lines.filter((l) => l.board !== "maybe")) {
      const inBox = Math.min(l.qty, l.in_boxes);
      const inDeck = Math.min(l.qty - inBox, l.in_decks);
      boxes += inBox;
      inDecks += inDeck;
      missing += l.qty - inBox - inDeck;
    }
    return { boxes, inDecks, missing };
  }

  function where(l: AddPreview["lines"][number]) {
    if (l.in_deck >= l.qty || (l.board === "maybe" && l.in_deck > 0)) return { cls: "here", text: "already in the deck" };
    if (l.in_boxes) return { cls: "box", text: `in a box (${l.in_boxes})` };
    if (l.in_other_decks) return { cls: "other", text: "in another deck" };
    return { cls: "missing", text: "not owned" };
  }
  const addSorted = (a: AddPreview) =>
    [...a.lines].sort((x, y) => Number(where(x).cls === "here") - Number(where(y).cls === "here"));

  // ---------- The import ----------

  const ready = $derived(items.length > 0 && items.every((it) => (adding ? it.add : it.preview)) && !busy);
  const buttonLabel = $derived.by(() => {
    if (!items.length) return "";
    if (existing && mode === "add") {
      const n = items[0].add?.new_cards ?? 0;
      return `Add ${n} card${n === 1 ? "" : "s"} to ${existing.name}`;
    }
    if (existing) return `Replace the list of ${existing.name}`;
    return items.length === 1 ? `Create the deck “${items[0].name}”` : `Create ${items.length} decks`;
  });

  async function run() {
    const done: string[] = [];
    const failed: Item[] = [];
    let added: WhereCard[] | null = null;
    for (let i = 0; i < items.length; i++) {
      const it = items[i];
      busy = `Importing ${i + 1} of ${items.length}…`;
      try {
        if (existing && mode === "add") {
          const n = await applyAddToDeck(existing.id, it.text);
          done.push(n ? `${n} card${n > 1 ? "s" : ""} added to ${existing.name}.` : `Nothing to add: ${existing.name} already has every card of the list.`);
          // The new main-deck cards: the deck then asks where they are.
          const fresh = (it.add?.lines ?? [])
            .filter((l) => l.board === "main" && l.qty > l.in_deck)
            .map((l) => ({
              oracle_id: l.oracle_id,
              name: l.name,
              scryfall_id: l.scryfall_id,
              qty: l.qty - l.in_deck,
              in_boxes: l.in_boxes,
              in_decks: l.in_other_decks ? [`${l.in_other_decks} other deck${l.in_other_decks > 1 ? "s" : ""}`] : [],
            }));
          if (n && fresh.length && onadded && deckId !== null) added = fresh;
        } else {
          await applyDeckImport(it.name, it.text, it.crowned, it.physical);
          done.push(existing ? `${existing.name}: list replaced.` : `Deck “${it.name}” created.`);
        }
      } catch (e) {
        it.error = String(e);
        failed.push(it);
      }
    }
    busy = "";
    items = failed;
    decks = (await listLocations()).filter((l) => l.kind === "deck");
    if (done.length) ondone(done.join(" ") + (failed.length ? ` ${failed.length} failed (see below).` : ""));
    if (added) onadded?.(added);
  }
</script>

<div class="flow">
  {#if deckId === null}
    <div class="step">
      <span class="n">1</span>
      <div>
        <label>
          Into which deck?
          <select bind:value={target} onchange={retarget} disabled={!!busy}>
            <option value="new">A new deck</option>
            {#each decks as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
          </select>
        </label>
        {#if target === "new"}
          <label class="name">
            Its name
            <input bind:value={newName} placeholder="New deck" onchange={() => items.length === 1 && !items[0].file && checkAll()} />
          </label>
          <p class="hint">Several TXT files at once make one deck each, named after the file.</p>
        {/if}
      </div>
    </div>
  {/if}

  {#if existing}
    <div class="step">
      <span class="n">{deckId === null ? 2 : 1}</span>
      <div class="modes">
        <label><input type="radio" bind:group={mode} value="add" onchange={retarget} /> Add to the deck <small>(cards already in it are not doubled)</small></label>
        <label><input type="radio" bind:group={mode} value="replace" onchange={retarget} /> Replace the deck's list</label>
      </div>
    </div>
  {/if}

  <div class="step">
    <span class="n">{(deckId === null ? 2 : 1) + (existing ? 1 : 0)}</span>
    <div>
      <label class="pick">
        Choose {existing ? "a file" : "files"} (TXT decklist{existing && mode === "add" ? " or ManaBox CSV" : ""})…
        <input type="file" multiple={!existing} onchange={pickFiles} disabled={!!busy} />
      </label>
      <p class="or">or paste a list (EDHREC: Export › Plain text):</p>
      <textarea bind:value={pasteText} rows="5" placeholder={"1 Sol Ring\n1 Arcane Signet\n…"}></textarea>
      <button disabled={!!busy || !pasteText.trim()} onclick={usePasted}>Check this list</button>
    </div>
  </div>

  {#if busy}<p class="busy">{busy}</p>{/if}

  {#each items as it, i (it.key)}
    <div class="pending">
      {#if it.file}<p class="file">{it.file}</p>{/if}
      {#if target === "new" && it.file}
        <label>Deck name <input bind:value={it.name} onchange={() => check(it)} /></label>
      {/if}
      {#if it.error}<p class="error">{it.error}</p>{/if}

      {#if it.add}
        {@const a = it.add}
        <p>{a.lines.reduce((n, l) => n + l.qty, 0)} cards in the list · <strong>{a.new_cards} new to this deck</strong></p>
        <ul class="lines">
          {#each addSorted(a) as l (l.oracle_id + l.board)}
            {@const w = where(l)}
            <li>
              <span>{l.qty > 1 ? `${l.qty} ` : ""}{l.name}{l.board === "maybe" ? " (maybeboard)" : ""}</span>
              <span class="tag {w.cls}">{w.text}</span>
            </li>
          {/each}
        </ul>
        {#if a.unmatched.length}<p class="error">No card found for: {a.unmatched.join("; ")}</p>{/if}
        {#if a.errors.length}<p class="error">Unreadable lines: {a.errors.join("; ")}</p>{/if}
      {:else if it.preview}
        {@const p = it.preview}
        {@const o = owned(p)}
        <p>
          {p.total_cards} cards ·
          {#if p.commanders.length}
            Commander: {p.commanders.join(" + ")}
          {:else}
            <span class="warn">no commander yet: tap a crown below</span>
          {/if}
          {#if p.exists && !existing}· <strong>a deck with this name exists: it will be replaced</strong>{/if}
        </p>
        <p class="hint">You own: {o.boxes} in boxes · {o.inDecks} in decks · {o.missing} missing (basic lands included).</p>
        <label class="tick">
          <input type="checkbox" bind:checked={it.physical} />
          These cards are already together in a real deck
        </label>
        <p class="hint">
          {it.physical
            ? "Each card is recorded as being in the deck (a ManaBox list of a deck you have built)."
            : "Only the list is recorded: each card shows where it is, and “Pull everything from boxes” fills the deck."}
        </p>
        <ul class="crowns">
          {#each crownLines(it) as l (l.line)}
            <li>
              <button
                class="crown"
                class:on={l.board === "commander"}
                title={l.board === "commander" ? "Commander (tap to demote)" : "Make this the commander"}
                aria-pressed={l.board === "commander"}
                disabled={!!busy}
                onclick={() => crown(it, l.line)}>♛</button
              >
              {l.qty > 1 ? `${l.qty} ` : ""}{l.name}
            </li>
          {:else}
            <li class="hint">No card here can lead a deck.</li>
          {/each}
        </ul>
        <button class="link" onclick={() => (it.showAll = !it.showAll)}>
          {it.showAll ? "Only possible commanders" : `Crown another card (all ${p.lines.length})`}
        </button>
        {#if p.unmatched.length}<p class="error">No card found for: {p.unmatched.join("; ")}</p>{/if}
        {#if p.errors.length}<p class="error">Unreadable lines: {p.errors.join("; ")}</p>{/if}
      {/if}
      <button class="link" onclick={() => items.splice(i, 1)}>Leave out</button>
    </div>
  {/each}

  {#if items.length}
    <button class="primary" disabled={!ready} onclick={run}>{buttonLabel}</button>
  {/if}
</div>

<style>
  .flow {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }
  .step {
    display: flex;
    gap: 0.6rem;
    align-items: flex-start;
  }
  .step > div {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .n {
    flex: none;
    width: 1.6rem;
    height: 1.6rem;
    border-radius: 50%;
    background: var(--a1);
    color: var(--on-accent);
    font-weight: 700;
    display: grid;
    place-items: center;
  }
  .modes label,
  .tick {
    display: block;
    padding: 0.2rem 0;
  }
  .modes small,
  .hint,
  .or,
  .file {
    color: var(--muted);
  }
  .or,
  .file {
    margin: 0;
    font-size: 0.9em;
  }
  .hint {
    font-size: 0.9em;
    margin: 0.2rem 0;
  }
  select,
  input:not([type="file"]):not([type="checkbox"]):not([type="radio"]) {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    padding: 0.35rem 0.5rem;
    font: inherit;
    margin-left: 0.4rem;
    max-width: 60%;
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    font-family: monospace;
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
  }
  .pick {
    display: block;
    padding: 0.6rem 1rem;
    border: 1px dashed var(--faint);
    border-radius: 6px;
    cursor: pointer;
    text-align: center;
  }
  .pick input {
    display: none;
  }
  .pending {
    padding: 0.75rem;
    background: var(--surface);
    border-radius: 8px;
  }
  .pending p {
    margin: 0.4rem 0;
  }
  button {
    background: var(--line);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 6px;
    padding: 0.5rem 0.9rem;
    font: inherit;
    cursor: pointer;
    align-self: flex-start;
  }
  button:disabled {
    opacity: 0.5;
  }
  button.primary {
    background: var(--a1);
    color: var(--on-accent);
    border: none;
    font-weight: 600;
  }
  button.link {
    background: none;
    border: none;
    padding: 0.2rem 0;
    color: var(--muted);
    text-decoration: underline;
    display: block;
  }
  .busy,
  .warn {
    color: var(--a1);
  }
  .error {
    color: var(--danger);
    font-size: 0.9rem;
  }
  .lines,
  .crowns {
    list-style: none;
    padding: 0;
    margin: 0.4rem 0;
    max-height: 18rem;
    overflow-y: auto;
  }
  .lines li {
    display: flex;
    justify-content: space-between;
    gap: 0.5rem;
    padding: 0.15rem 0;
    border-bottom: 1px solid var(--line);
  }
  .crowns li {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.1rem 0;
  }
  .crown {
    font-size: 1.2rem;
    line-height: 1;
    padding: 0.2rem 0.4rem;
    background: none;
    border: 1px solid transparent;
    opacity: 0.35;
  }
  .crown.on {
    opacity: 1;
    color: #d4a017;
    border-color: #d4a017;
    border-radius: 0.3rem;
  }
  .tag {
    font-size: 0.8em;
    white-space: nowrap;
    padding: 0 0.4rem;
    border-radius: 0.3rem;
  }
  .tag.here {
    opacity: 0.5;
  }
  .tag.box {
    background: #2a7a3a55;
  }
  .tag.other {
    background: #c9a22755;
  }
  .tag.missing {
    background: #b3333355;
  }
</style>
