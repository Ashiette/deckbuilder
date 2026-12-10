<script lang="ts">
  // "Add cards" in a deck: paste a list or pick a file (TXT decklist or ManaBox CSV), check it,
  // then add it to the deck's list. Cards already in the deck are not doubled and nothing moves:
  // the added cards then show where they are, and "Pull everything from boxes" brings them in.
  import { applyAddToDeck, previewAddToDeck, type AddPreview } from "$lib/api";

  let { deckId, onadded }: { deckId: number; onadded: (message: string) => void } = $props();

  let open = $state(false);
  let text = $state("");
  let source = $state(""); // file name, or "" for pasted text
  let preview = $state<AddPreview | null>(null);
  let busy = $state(false);
  let error = $state("");

  async function check() {
    busy = true;
    error = "";
    preview = null;
    try {
      preview = await previewAddToDeck(deckId, text);
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }

  async function pickFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    input.value = "";
    if (!f) return;
    text = await f.text();
    source = f.name;
    await check();
  }

  async function add() {
    busy = true;
    try {
      const n = await applyAddToDeck(deckId, text);
      onadded(
        n
          ? `${n} card${n > 1 ? "s" : ""} added to the list. Each shows where it is; “Pull everything from boxes” brings in the ones in boxes.`
          : "Nothing to add: the deck already has every card of the list.",
      );
      close();
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }

  function close() {
    open = false;
    text = "";
    source = "";
    preview = null;
    error = "";
  }

  function where(l: AddPreview["lines"][number]) {
    if (l.board === "main" && l.in_deck >= l.qty) return { cls: "here", text: "already in the deck" };
    if (l.board === "maybe" && l.in_deck > 0) return { cls: "here", text: "already in the deck" };
    if (l.in_boxes) return { cls: "box", text: `in a box (${l.in_boxes})` };
    if (l.in_other_decks) return { cls: "other", text: "in another deck" };
    return { cls: "missing", text: "not owned" };
  }
  const sorted = $derived(
    preview ? [...preview.lines].sort((a, b) => Number(where(a).cls === "here") - Number(where(b).cls === "here")) : [],
  );
</script>

{#if !open}
  <button class="open" onclick={() => (open = true)}>＋ Add cards…</button>
{:else}
  <div class="panel">
    <div class="head">
      <strong>Add cards to this deck</strong>
      <button class="link" onclick={close}>Close</button>
    </div>
    <label class="pick">
      Choose a file (TXT decklist or ManaBox CSV)…
      <input type="file" onchange={pickFile} disabled={busy} />
    </label>
    <p class="or">or paste a list:</p>
    <textarea
      bind:value={text}
      rows="6"
      placeholder={"1 Sol Ring\n1 Arcane Signet\n…"}
      oninput={() => ((preview = null), (source = ""))}
    ></textarea>
    {#if !preview}
      <button class="primary" disabled={busy || !text.trim()} onclick={check}>{busy ? "Checking…" : "Check this list"}</button>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}

    {#if preview}
      {@const total = preview.lines.reduce((n, l) => n + l.qty, 0)}
      <p>
        {source ? `${source}: ` : ""}{total} cards in the list ·
        <strong>{preview.new_cards} new to this deck</strong>
      </p>
      <ul class="lines">
        {#each sorted as l (l.oracle_id + l.board)}
          {@const w = where(l)}
          <li>
            <span>{l.qty > 1 ? `${l.qty} ` : ""}{l.name}{l.board === "maybe" ? " (maybeboard)" : ""}</span>
            <span class="tag {w.cls}">{w.text}</span>
          </li>
        {/each}
      </ul>
      {#if preview.unmatched.length}<p class="error">No card found for: {preview.unmatched.join("; ")}</p>{/if}
      {#if preview.errors.length}<p class="error">Unreadable lines: {preview.errors.join("; ")}</p>{/if}
      <button class="primary" disabled={busy || !preview.lines.length} onclick={add}>
        Add {preview.new_cards} card{preview.new_cards === 1 ? "" : "s"} to the deck
      </button>
    {/if}
  </div>
{/if}

<style>
  .open {
    margin: 0.3rem 0;
  }
  .panel {
    border: 1px solid #8884;
    border-radius: 0.5rem;
    padding: 0.6rem;
    margin: 0.4rem 0;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .pick {
    display: inline-block;
    padding: 0.5rem 0.8rem;
    border: 1px dashed #8888;
    border-radius: 0.4rem;
    cursor: pointer;
    text-align: center;
  }
  .pick input {
    display: none;
  }
  .or {
    margin: 0;
    opacity: 0.7;
    font-size: 0.9em;
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    font-family: monospace;
  }
  .lines {
    list-style: none;
    padding: 0;
    margin: 0;
    max-height: 16rem;
    overflow-y: auto;
  }
  .lines li {
    display: flex;
    justify-content: space-between;
    gap: 0.5rem;
    padding: 0.15rem 0;
    border-bottom: 1px solid #8882;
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
    background: #2a7a3a33;
  }
  .tag.other {
    background: #c9a22733;
  }
  .tag.missing {
    background: #b3333333;
  }
  .error {
    color: #c33;
  }
  .link {
    background: none;
    border: none;
    text-decoration: underline;
    cursor: pointer;
  }
</style>
