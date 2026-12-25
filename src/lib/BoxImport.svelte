<script lang="ts">
  // Importing a storage box, step by step: into which box (a new one, or one of yours), the
  // ManaBox binder CSV(s), the check (what changes), then the import. A CSV is the whole box:
  // into an existing box it replaces the box's contents, and the differences are shown first.
  import { onMount } from "svelte";
  import { t } from "$lib/i18n";
  const tm = t.misc;
  import {
    applyBoxImport,
    listLocations,
    nameFromFile,
    previewBoxImport,
    type BoxPreview,
    type LocationSummary,
  } from "$lib/api";

  let { ondone }: { ondone: (message: string) => void } = $props();

  type Item = { key: string; file: string; name: string; text: string; preview: BoxPreview | null; error: string };

  let boxes = $state<LocationSummary[]>([]);
  let target = $state<number | "new">("new");
  let newName = $state("");
  let items = $state<Item[]>([]);
  let busy = $state("");

  const existing = $derived(target === "new" ? null : (boxes.find((b) => b.id === target) ?? null));

  onMount(async () => {
    boxes = (await listLocations()).filter((l) => l.kind === "box");
  });

  /** The box a file goes into: the chosen box, the typed name (one file), or the file's name. */
  function nameFor(file: string, count: number) {
    if (existing) return existing.name;
    return count === 1 && newName.trim() ? newName.trim() : nameFromFile(file);
  }

  async function pickFiles(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const files = [...(input.files ?? [])];
    input.value = "";
    items = await Promise.all(
      files.map(async (f, i) => ({
        key: `${Date.now()}-${i}`,
        file: f.name,
        name: nameFor(f.name, files.length),
        text: await f.text(),
        preview: null,
        error: "",
      })),
    );
    await checkAll();
  }

  async function check(it: Item) {
    it.error = "";
    try {
      it.preview = await previewBoxImport(it.name, it.text);
    } catch (e) {
      it.error = String(e);
    }
  }

  async function checkAll() {
    for (let i = 0; i < items.length; i++) {
      busy = tm.checking(i + 1, items.length);
      await check(items[i]);
    }
    busy = "";
  }

  async function retarget() {
    if (existing && items.length > 1) items = items.slice(0, 1);
    for (const it of items) it.name = nameFor(it.file, items.length);
    await checkAll();
  }

  const diffCount = (p: BoxPreview) => p.diff.added.length + p.diff.removed.length + p.diff.changed.length;
  const ready = $derived(items.length > 0 && items.every((it) => it.preview) && !busy);

  async function run() {
    const failed: Item[] = [];
    let done = 0;
    for (let i = 0; i < items.length; i++) {
      busy = tm.importing(i + 1, items.length);
      try {
        await applyBoxImport(items[i].name, items[i].text);
        done++;
      } catch (e) {
        items[i].error = String(e);
        failed.push(items[i]);
      }
    }
    busy = "";
    const names = items.filter((it) => !failed.includes(it)).map((it) => it.name);
    items = failed;
    boxes = (await listLocations()).filter((l) => l.kind === "box");
    if (done) ondone(tm.imported(names.join(", "), failed.length));
  }
</script>

<div class="flow">
  <div class="step">
    <span class="n">1</span>
    <div>
      <label>
        {tm.intoBox}
        <select bind:value={target} onchange={retarget} disabled={!!busy}>
          <option value="new">{tm.newBox}</option>
          {#each boxes as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
        </select>
      </label>
      {#if target === "new"}
        <label class="name">{tm.itsName} <input bind:value={newName} placeholder={tm.namedFile} onchange={retarget} /></label>
        <p class="hint">{tm.severalCsv}</p>
      {:else}
        <p class="hint">{tm.wholeBox}</p>
      {/if}
    </div>
  </div>

  <div class="step">
    <span class="n">2</span>
    <div>
      <label class="pick">
        {tm.chooseCsv(!!existing)}
        <input type="file" multiple={!existing} onchange={pickFiles} disabled={!!busy} />
      </label>
    </div>
  </div>

  {#if busy}<p class="busy">{busy}</p>{/if}

  {#each items as it, i (it.key)}
    <div class="pending">
      <p class="file">{it.file}</p>
      {#if !existing && items.length > 1}
        <label>{tm.boxName} <input bind:value={it.name} onchange={() => check(it)} /></label>
      {/if}
      {#if it.error}<p class="error">{it.error}</p>{/if}
      {#if it.preview}
        {@const p = it.preview}
        <p>
          {tm.cardsOnLines(p.total_cards, p.rows)}
          {#if p.exists}
            <strong>{tm.replaces(p.name)}</strong>
            {tm.diffLine(p.diff.added.length, p.diff.removed.length, p.diff.changed.length)}
          {:else}
            {tm.newBoxNamed} <strong>{p.name}</strong>.
          {/if}
        </p>
        {#if p.exists && diffCount(p) > 0}
          <details>
            <summary>{tm.showDiff}</summary>
            <ul class="diff">
              {#each p.diff.added as d}<li class="add">+ {d.after} {d.name} ({d.set_code} {d.collector_number}{d.finish !== "normal" ? `, ${d.finish}` : ""})</li>{/each}
              {#each p.diff.removed as d}<li class="del">− {d.before} {d.name} ({d.set_code} {d.collector_number})</li>{/each}
              {#each p.diff.changed as d}<li>{d.name} ({d.set_code} {d.collector_number}): {d.before} → {d.after}</li>{/each}
            </ul>
          </details>
        {/if}
        {#if p.tokens.length}<p class="hint">{tm.tokensLeft(p.tokens.join("; "))}</p>{/if}
        {#if p.unknown.length}<p class="error">{tm.unknown(p.unknown.join("; "))}</p>{/if}
        {#if p.errors.length}<p class="error">{tm.unreadable(p.errors.join("; "))}</p>{/if}
      {/if}
      <button class="link" onclick={() => items.splice(i, 1)}>{tm.leaveOut}</button>
    </div>
  {/each}

  {#if items.length}
    <button class="primary" disabled={!ready} onclick={run}>
      {existing ? tm.replaceContents(existing.name) : items.length === 1 ? tm.createBox(items[0].name) : tm.createBoxes(items.length)}
    </button>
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
    background: var(--f1);
    color: var(--on-accent);
    font-weight: 700;
    display: grid;
    place-items: center;
  }
  .hint,
  .file {
    color: var(--muted);
    font-size: 0.9em;
    margin: 0.2rem 0;
  }
  select,
  input:not([type="file"]) {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: calc(5px * var(--rs));
    padding: 0.35rem 0.5rem;
    font: inherit;
    margin-left: 0.4rem;
    max-width: 60%;
  }
  .pick {
    display: block;
    padding: 0.6rem 1rem;
    border: 1px dashed var(--faint);
    border-radius: calc(6px * var(--rs));
    cursor: pointer;
    text-align: center;
  }
  .pick input {
    display: none;
  }
  .pending {
    padding: 0.75rem;
    background: var(--surface);
    border-radius: calc(8px * var(--rs));
  }
  .pending p {
    margin: 0.4rem 0;
  }
  button {
    background: var(--line);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: calc(6px * var(--rs));
    padding: 0.5rem 0.9rem;
    font: inherit;
    cursor: pointer;
    align-self: flex-start;
  }
  button:disabled {
    opacity: 0.5;
  }
  button.primary {
    background: var(--f1);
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
  }
  .busy {
    color: var(--a1);
  }
  .error {
    color: var(--danger);
    font-size: 0.9rem;
  }
  .diff {
    font-size: 0.85rem;
    padding-left: 1rem;
  }
  .diff .add {
    color: var(--win);
  }
  .diff .del {
    color: var(--danger);
  }
</style>
