<script lang="ts">
  // Import tab: binder CSVs, deck TXTs, sorting out cards shared between decks,
  // and the list of boxes and decks already imported.
  import { onMount } from "svelte";
  import {
    applyBoxImport,
    applyDeckImport,
    canPair,
    deleteLocation,
    libraryStats,
    listLocations,
    nameFromFile,
    previewBoxImport,
    previewDeckImport,
    refreshCardData,
    type BoxPreview,
    type DeckPreview,
    type LibraryStats,
    type LocationSummary,
  } from "$lib/api";
  import SharedCards from "$lib/SharedCards.svelte";

  type Pending<P> = { file: string; name: string; text: string; preview: P | null; error: string };
  /** A deck waiting to be imported; `crowned` = the line numbers chosen as commanders (null = as in the text). */
  type PendingDeck = Pending<DeckPreview> & { crowned: number[] | null; showAll: boolean; physical: boolean };

  let locations = $state<LocationSummary[]>([]);
  let boxes = $state<Pending<BoxPreview>[]>([]);
  let decks = $state<PendingDeck[]>([]);
  let pasteName = $state("");
  let pasteText = $state("");
  let busy = $state("");
  let message = $state("");
  let stats = $state<LibraryStats | null>(null);
  let confirmDelete = $state<number | null>(null);
  let sharedKey = $state(0); // bumped to reload the shared-cards list

  const boxList = $derived(locations.filter((l) => l.kind === "box"));
  const deckList = $derived(locations.filter((l) => l.kind === "deck"));

  async function reload() {
    locations = await listLocations();
    stats = await libraryStats();
  }

  async function readFiles(input: HTMLInputElement, ext: string) {
    const files = [...(input.files ?? [])];
    input.value = "";
    const wrong = files.filter((f) => !f.name.toLowerCase().endsWith(ext));
    if (wrong.length) message = `Skipped (not ${ext}): ${wrong.map((f) => f.name).join(", ")}`;
    return Promise.all(
      files
        .filter((f) => f.name.toLowerCase().endsWith(ext))
        .map(async (f) => ({ file: f.name, name: nameFromFile(f.name), text: await f.text(), preview: null, error: "" })),
    );
  }

  async function previewAll<P>(list: Pending<P>[], fn: (name: string, text: string) => Promise<P>, label: string) {
    for (let i = 0; i < list.length; i++) {
      busy = `Checking ${label} ${i + 1} of ${list.length}: ${list[i].name}…`;
      try {
        list[i].preview = await fn(list[i].name, list[i].text);
        list[i].error = "";
      } catch (e) {
        list[i].error = String(e);
      }
    }
    busy = "";
  }

  async function pickBoxes(e: Event) {
    message = "";
    boxes = await readFiles(e.currentTarget as HTMLInputElement, ".csv");
    await previewAll(boxes, previewBoxImport, "box");
  }

  const deckPreview = (d: PendingDeck) => (name: string, text: string) => previewDeckImport(name, text, d.crowned);

  async function previewDecks(list: PendingDeck[]) {
    for (const d of list) await previewAll([d], deckPreview(d), "deck");
  }

  async function pickDecks(e: Event) {
    message = "";
    const files = await readFiles(e.currentTarget as HTMLInputElement, ".txt");
    decks = files.map((f) => ({ ...f, crowned: null, showAll: false, physical: true }));
    await previewDecks(decks);
  }

  /** A decklist pasted as text (EDHREC: Export > Plain text). */
  async function addPasted() {
    message = "";
    const d: PendingDeck = {
      file: `pasted-${Date.now()}`,
      name: pasteName.trim() || "New deck",
      text: pasteText,
      preview: null,
      error: "",
      crowned: null,
      showAll: false,
      physical: false,
    };
    decks.push(d);
    pasteText = "";
    pasteName = "";
    await previewDecks([decks[decks.length - 1]]);
  }

  /** Crown a card: it becomes the commander. The previous one is demoted, unless the two can lead together. */
  async function crown(d: PendingDeck, line: number) {
    const p = d.preview;
    if (!p) return;
    const current = d.crowned ?? p.lines.filter((l) => l.board === "commander").map((l) => l.line);
    if (current.includes(line)) {
      d.crowned = current.filter((l) => l !== line);
    } else {
      const idOf = (n: number) => p.lines.find((l) => l.line === n)?.scryfall_id ?? "";
      const keep = current.length === 1 && (await canPair(idOf(current[0]), idOf(line)).catch(() => false));
      d.crowned = keep ? [current[0], line] : [line];
    }
    await previewAll([d], deckPreview(d), "deck");
  }

  /** How much of the list is already owned, counting each card's copies once per line. */
  function owned(p: DeckPreview) {
    let boxes = 0,
      decks = 0,
      missing = 0;
    for (const l of p.lines.filter((l) => l.board !== "maybe")) {
      const inBox = Math.min(l.qty, l.in_boxes);
      const inDeck = Math.min(l.qty - inBox, l.in_decks);
      boxes += inBox;
      decks += inDeck;
      missing += l.qty - inBox - inDeck;
    }
    return { boxes, decks, missing };
  }

  /** Lines worth a crown first: the ones that can lead a deck, then (on request) everything else. */
  function crownLines(d: PendingDeck) {
    const lines = d.preview?.lines.filter((l) => l.board !== "maybe") ?? [];
    return d.showAll ? lines : lines.filter((l) => l.can_lead || l.board === "commander");
  }

  async function importAll<P, T extends Pending<P>>(
    list: T[],
    fn: (item: T) => Promise<LocationSummary[]>,
    label: string,
  ): Promise<T[]> {
    const failed: T[] = [];
    for (let i = 0; i < list.length; i++) {
      busy = `Importing ${label} ${i + 1} of ${list.length}: ${list[i].name}…`;
      try {
        locations = await fn(list[i]);
      } catch (e) {
        list[i].error = String(e);
        failed.push(list[i]);
      }
    }
    busy = "";
    message = `${list.length - failed.length} ${label}(s) imported.${failed.length ? ` ${failed.length} failed.` : ""}`;
    stats = await libraryStats();
    sharedKey++;
    return failed;
  }

  async function remove(id: number) {
    locations = await deleteLocation(id);
    confirmDelete = null;
    sharedKey++;
  }

  async function refresh() {
    busy = "Refreshing card data and prices…";
    try {
      const r = await refreshCardData(0);
      message = `Refreshed ${r.updated} of ${r.checked} printings.`;
      stats = await libraryStats();
    } catch (e) {
      message = `Error: ${e}`;
    }
    busy = "";
  }

  const diffCount = (p: BoxPreview) => p.diff.added.length + p.diff.removed.length + p.diff.changed.length;

  onMount(reload);
</script>

<div class="view">
  {#if busy}<p class="busy">{busy}</p>{/if}
  {#if message}<p class="message">{message}</p>{/if}

  <!-- ---------- Storage boxes ---------- -->
  <section>
    <h2>Storage boxes <small>ManaBox binder CSV</small></h2>
    <label class="pick">
      Choose CSV files…
      <input type="file" multiple onchange={pickBoxes} disabled={!!busy} />
    </label>

    {#each boxes as b, i (b.file)}
      <div class="pending">
        <label>Box name <input bind:value={b.name} onchange={() => previewAll([b], previewBoxImport, "box")} /></label>
        {#if b.error}<p class="error">{b.error}</p>{/if}
        {#if b.preview}
          {@const p = b.preview}
          <p>
            {p.total_cards} cards on {p.rows} lines.
            {#if p.exists}
              <strong>Replaces the existing box:</strong>
              {p.diff.added.length} new, {p.diff.removed.length} removed, {p.diff.changed.length} changed quantities.
            {:else}
              New box.
            {/if}
          </p>
          {#if p.exists && diffCount(p) > 0}
            <details>
              <summary>Show the differences</summary>
              <ul class="diff">
                {#each p.diff.added as d}<li class="add">+ {d.after} {d.name} ({d.set_code} {d.collector_number}{d.finish !== "normal" ? `, ${d.finish}` : ""})</li>{/each}
                {#each p.diff.removed as d}<li class="del">− {d.before} {d.name} ({d.set_code} {d.collector_number})</li>{/each}
                {#each p.diff.changed as d}<li>{d.name} ({d.set_code} {d.collector_number}): {d.before} → {d.after}</li>{/each}
              </ul>
            </details>
          {/if}
          {#if p.unknown.length}<p class="error">Unknown to Scryfall, will be skipped: {p.unknown.join("; ")}</p>{/if}
          {#if p.errors.length}<p class="error">Unreadable lines: {p.errors.join("; ")}</p>{/if}
        {/if}
        <button class="link" onclick={() => boxes.splice(i, 1)}>Leave out</button>
      </div>
    {/each}
    {#if boxes.length}
      <button
        class="primary"
        disabled={!!busy || boxes.some((b) => !b.preview)}
        onclick={async () => (boxes = await importAll(boxes, (b) => applyBoxImport(b.name, b.text), "box"))}
      >
        Import {boxes.length} box{boxes.length > 1 ? "es" : ""}
      </button>
    {/if}

    {#if boxList.length}
      <ul class="locations">
        {#each boxList as l (l.id)}
          <li>
            <span><strong>{l.name}</strong> · {l.cards} cards</span>
            {#if confirmDelete === l.id}
              <button class="danger" onclick={() => remove(l.id)}>Delete it</button>
              <button onclick={() => (confirmDelete = null)}>Keep</button>
            {:else}
              <button class="link" onclick={() => (confirmDelete = l.id)}>Delete…</button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <!-- ---------- Decks ---------- -->
  <section>
    <h2>Decks <small>TXT decklists (ManaBox, EDHREC…)</small></h2>
    <label class="pick">
      Choose TXT files…
      <input type="file" multiple onchange={pickDecks} disabled={!!busy} />
    </label>
    <details class="paste">
      <summary>Paste a decklist…</summary>
      <p class="hint">For example from EDHREC: Export › Plain text, then paste here.</p>
      <label>Deck name <input bind:value={pasteName} placeholder="New deck" /></label>
      <textarea bind:value={pasteText} rows="8" placeholder={"1 Sol Ring\n1 Arcane Signet\n…"}></textarea>
      <button disabled={!!busy || !pasteText.trim()} onclick={addPasted}>Check this list</button>
    </details>

    {#each decks as d, i (d.file)}
      <div class="pending">
        <label>Deck name <input bind:value={d.name} onchange={() => previewAll([d], deckPreview(d), "deck")} /></label>
        {#if d.error}<p class="error">{d.error}</p>{/if}
        {#if d.preview}
          {@const p = d.preview}
          <p>
            {p.total_cards} cards ·
            {#if p.commanders.length}
              Commander: {p.commanders.join(" + ")}
            {:else}
              <span class="warn">no commander yet: tap a crown below</span>
            {/if}
            {#if p.exists}· <strong>replaces the existing deck</strong>{/if}
          </p>
          {@const o = owned(p)}
          <p class="hint">
            You own: {o.boxes} in boxes · {o.decks} in decks · {o.missing} missing (basic lands included).
          </p>
          <label>
            <input type="checkbox" bind:checked={d.physical} />
            The cards are already in this deck
          </label>
          <p class="hint">
            {d.physical
              ? "Each card is recorded as being in the deck (a ManaBox list of a real deck)."
              : "Only the list is recorded: each card then shows where it is, and “Pull everything from boxes” fills the deck."}
          </p>
          <ul class="crowns">
            {#each crownLines(d) as l (l.line)}
              <li>
                <button
                  class="crown"
                  class:on={l.board === "commander"}
                  title={l.board === "commander" ? "Commander (tap to demote)" : "Make this the commander"}
                  aria-pressed={l.board === "commander"}
                  disabled={!!busy}
                  onclick={() => crown(d, l.line)}>♛</button
                >
                {l.qty > 1 ? `${l.qty} ` : ""}{l.name}
              </li>
            {:else}
              <li class="hint">No card here can lead a deck.</li>
            {/each}
          </ul>
          <button class="link" onclick={() => (d.showAll = !d.showAll)}>
            {d.showAll ? "Only possible commanders" : `Show all ${p.lines.length} cards`}
          </button>
          {#if p.unmatched.length}<p class="error">No card found for: {p.unmatched.join("; ")}</p>{/if}
          {#if p.errors.length}<p class="error">Unreadable lines: {p.errors.join("; ")}</p>{/if}
        {/if}
        <button class="link" onclick={() => decks.splice(i, 1)}>Leave out</button>
      </div>
    {/each}
    {#if decks.length}
      <button
        class="primary"
        disabled={!!busy || decks.some((d) => !d.preview)}
        onclick={async () =>
          (decks = await importAll(decks, (d) => applyDeckImport(d.name, d.text, d.crowned, d.physical), "deck"))}
      >
        Import {decks.length} deck{decks.length > 1 ? "s" : ""}
      </button>
    {/if}

    {#if deckList.length}
      <ul class="locations">
        {#each deckList as l (l.id)}
          <li>
            <span>
              <strong>{l.name}</strong> · {l.cards} cards{l.proxies ? ` (${l.proxies} proxies)` : ""}
              {#if l.commanders.length}<br /><small>{l.commanders.join(" + ")}</small>{/if}
            </span>
            {#if confirmDelete === l.id}
              <button class="danger" onclick={() => remove(l.id)}>Delete it</button>
              <button onclick={() => (confirmDelete = null)}>Keep</button>
            {:else}
              <button class="link" onclick={() => (confirmDelete = l.id)}>Delete…</button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <!-- ---------- Shared cards ---------- -->
  {#key sharedKey}
    <SharedCards onchange={reload} />
  {/key}

  <!-- ---------- Card data ---------- -->
  <section>
    <h2>Card data</h2>
    {#if stats}
      <p class="hint">
        {stats.cards} cards, {stats.printings} printings · Image cache: {stats.image_files} files, {stats.image_megabytes} MB
      </p>
    {/if}
    <button onclick={refresh} disabled={!!busy}>Refresh card data and prices</button>
  </section>
</div>

<style>
  .paste {
    margin-top: 0.5rem;
  }
  .paste textarea {
    width: 100%;
    box-sizing: border-box;
    font-family: monospace;
    margin: 0.4rem 0;
  }
  .hint {
    opacity: 0.7;
    font-size: 0.9em;
  }
  .crowns {
    list-style: none;
    padding: 0;
    margin: 0.4rem 0;
    max-height: 18rem;
    overflow-y: auto;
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
    cursor: pointer;
  }
  .crown.on {
    opacity: 1;
    color: #d4a017;
    border-color: #d4a017;
    border-radius: 0.3rem;
  }
  .view {
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
    max-width: 50rem;
  }
  h2 {
    margin: 0 0 0.5rem;
    font-size: 1.15rem;
  }
  h2 small {
    font-weight: normal;
    color: #8b8a88;
    font-size: 0.8rem;
  }
  .pick {
    display: inline-block;
    padding: 0.6rem 1rem;
    border: 1px dashed #55555c;
    border-radius: 6px;
    cursor: pointer;
  }
  .pick input {
    display: none;
  }
  .pending {
    margin: 0.75rem 0;
    padding: 0.75rem;
    background: #1f1f23;
    border-radius: 8px;
  }
  .pending p {
    margin: 0.4rem 0;
  }
  input:not([type="file"]) {
    background: #2a2a2f;
    color: inherit;
    border: 1px solid #3a3a40;
    border-radius: 5px;
    padding: 0.35rem 0.5rem;
    font: inherit;
    margin-left: 0.4rem;
  }
  button {
    background: #2c2c31;
    color: inherit;
    border: 1px solid #3a3a40;
    border-radius: 6px;
    padding: 0.5rem 0.9rem;
    font: inherit;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
  }
  button.primary {
    background: #e0a526;
    color: #17171a;
    border: none;
    font-weight: 600;
  }
  button.danger {
    background: #8a2c2c;
    border: none;
  }
  button.link {
    background: none;
    border: none;
    padding: 0.2rem 0;
    color: #8b8a88;
    text-decoration: underline;
  }
  .locations {
    list-style: none;
    padding: 0;
    margin: 0.75rem 0 0;
  }
  .locations li {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.45rem 0;
    border-bottom: 1px solid #2c2c31;
  }
  .locations li span {
    flex: 1;
  }
  .locations small,
  .hint {
    color: #8b8a88;
  }
  .busy {
    color: #e0a526;
  }
  .error {
    color: #e07a6a;
    font-size: 0.9rem;
  }
  .warn {
    color: #e0a526;
  }
  .diff {
    font-size: 0.85rem;
    padding-left: 1rem;
  }
  .diff .add {
    color: #8fcf7f;
  }
  .diff .del {
    color: #e07a6a;
  }
</style>
