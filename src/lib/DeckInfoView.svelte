<script lang="ts">
  // Info sub-tab: bracket estimate (a minimum, like ManaBox's), the bracket aimed for, and value.
  // Plus the deck's Markdown notes (synced with the deck).
  import { chooseSavePath, deckNotes, openUrl, deckStats, deckTxt, saveText, setDeckNotes, setTargetBracket, type DeckStats } from "$lib/api";
  import { markdown } from "$lib/markdown";

  let { deckId, version }: { deckId: number; version: number } = $props();

  let s = $state<DeckStats | null>(null);
  let error = $state("");

  async function load() {
    try {
      s = await deckStats(deckId, 0);
      error = "";
    } catch (e) {
      error = String(e);
    }
  }

  $effect(() => {
    void version;
    void deckId;
    load();
  });

  let notes = $state("");
  let draft = $state("");
  let editing = $state(false);
  let notesMsg = $state("");
  $effect(() => {
    void deckId;
    deckNotes(deckId).then((n) => (notes = n)).catch((e) => (notesMsg = String(e)));
  });
  async function saveNotes() {
    try {
      await setDeckNotes(deckId, draft);
      notes = draft;
      editing = false;
      notesMsg = "";
    } catch (e) {
      notesMsg = String(e);
    }
  }

  async function target(b: number | null) {
    await setTargetBracket(deckId, b);
    await load();
  }

  let exported = $state("");
  async function copyTxt() {
    try {
      const { text } = await deckTxt(deckId);
      await navigator.clipboard.writeText(text);
      exported = "Decklist copied.";
    } catch (e) {
      exported = String(e);
    }
  }

  async function saveTxt() {
    try {
      const { name, text } = await deckTxt(deckId);
      const path = await chooseSavePath(`${name}.txt`, "Decklist", "txt");
      if (!path) return;
      await saveText(path, text);
      exported = "Decklist saved.";
    } catch (e) {
      exported = String(e);
    }
  }

  const NAMES = ["", "Exhibition", "Core", "Upgraded", "Optimized", "cEDH"];
</script>

<section class="notes">
  <h3>
    Notes
    {#if !editing}<button class="link" onclick={() => ((draft = notes), (editing = true))}>{notes ? "Edit" : "Write notes"}</button>{/if}
  </h3>
  {#if editing}
    <textarea bind:value={draft} rows="10" placeholder={"## Game plan\n- Ramp early\n- **Win** with {G}{G} tokens"}></textarea>
    <p class="hint">Markdown: # heading, - list, **bold**, *italics*, [link](https://…), {"{G}"} mana symbols.</p>
    <button onclick={saveNotes}>Save</button>
    <button class="link" onclick={() => (editing = false)}>Cancel</button>
  {:else if notes}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div
      class="md"
      onclick={(e) => {
        const a = (e.target as HTMLElement).closest("a");
        if (a) {
          e.preventDefault();
          openUrl(a.href).catch((x) => (notesMsg = String(x)));
        }
      }}
    >
      {@html markdown(notes)}
    </div>
  {/if}
  {#if notesMsg}<p class="error">{notesMsg}</p>{/if}
</section>

{#if error}
  <p class="error">{error}</p>
{:else if !s}
  <p class="hint">Loading…</p>
{:else}
  {@const b = s.bracket}
  <section>
    <h3>Bracket estimate</h3>
    <p class="hero">
      <span class="big">{b.minimum}</span>
      <span>
        <strong>{NAMES[b.minimum]}</strong> or higher<br />
        <small>The lowest bracket this list fits. How the deck plays can still put it higher.</small>
      </span>
    </p>
    {#if b.reasons.length}
      <ul class="reasons">
        {#each b.reasons as r}<li>{r}</li>{/each}
      </ul>
    {:else}
      <p class="sub">No Game Changers, mass land denial or extra-turn cards.</p>
    {/if}
    {#if b.game_changers.length}<p class="list"><strong>Game Changers:</strong> {b.game_changers.join(", ")}</p>{/if}
    {#if b.extra_turns.length}<p class="list"><strong>Extra turns:</strong> {b.extra_turns.join(", ")}</p>{/if}
    <p class="sub">
      Two-card combos are not counted yet: they come with Commander Spellbook (phase 10).
      {#if !b.lists_known}The mass land denial and extra-turn lists have not been downloaded yet (they need the network once).{/if}
      {#if !b.combos_known}Two-card combos are not counted yet: open the Build sub-tab to look them up.{/if}
    </p>

    <h4>Bracket you aim for</h4>
    <div class="seg">
      {#each [1, 2, 3, 4, 5] as n (n)}
        <button class:on={b.target === n} onclick={() => target(b.target === n ? null : n)} title={NAMES[n]}>{n}</button>
      {/each}
    </div>
    {#if b.target !== null && b.target < b.minimum}
      <p class="warn">Above your target: this list fits bracket {b.minimum} at the lowest, you aim for {b.target}.</p>
    {:else if b.target !== null}
      <p class="sub">Bracket {b.target} ({NAMES[b.target]}): the list fits it.</p>
    {/if}
  </section>

  <section>
    <h3>Value</h3>
    <p><strong>{s.value.total_eur.toFixed(2)} €</strong> <small class="sub">(details in Stats)</small></p>
  </section>

  <section>
    <h3>Decklist</h3>
    <button class="plain" onclick={copyTxt}>Copy decklist</button>
    <button class="plain" onclick={saveTxt}>Save as TXT…</button>
    {#if exported}<p class="sub">{exported}</p>{/if}
  </section>

  <p class="hint">Notes and the test hand come in phase 9.</p>
{/if}

<style>
  .link {
    background: none;
    border: none;
    color: var(--info);
    cursor: pointer;
    padding: 0;
    font: inherit;
    font-size: 0.85em;
  }
  .notes textarea {
    width: 100%;
    box-sizing: border-box;
    font-family: monospace;
  }
  .notes h3 {
    display: flex;
    gap: 0.75rem;
    align-items: baseline;
  }
  .md :global(h3),
  .md :global(h4),
  .md :global(h5) {
    margin: 0.6rem 0 0.3rem;
  }
  .md :global(p),
  .md :global(ul),
  .md :global(ol) {
    margin: 0.3rem 0;
  }
  .md :global(a) {
    color: var(--info);
  }
  section {
    margin-bottom: 1.4rem;
  }
  h3 {
    font-size: 1rem;
    margin: 1rem 0 0.4rem;
    border-bottom: 1px solid var(--line);
    padding-bottom: 0.2rem;
  }
  h4 {
    font-size: 0.9rem;
    margin: 1rem 0 0.4rem;
  }
  .hero {
    display: flex;
    align-items: center;
    gap: 0.8rem;
  }
  .big {
    font-size: 2.6rem;
    font-weight: 700;
    color: var(--a1);
    line-height: 1;
  }
  .hero small {
    color: var(--muted);
  }
  .reasons {
    margin: 0.4rem 0;
    padding-left: 1.2rem;
  }
  .list {
    font-size: 0.85rem;
    margin: 0.3rem 0;
  }
  .sub {
    color: var(--muted);
    font-size: 0.8rem;
  }
  .seg {
    display: flex;
  }
  .seg button {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    padding: 0.35rem 0.8rem;
    font: inherit;
    cursor: pointer;
  }
  .seg button:first-child {
    border-radius: 5px 0 0 5px;
  }
  .seg button:last-child {
    border-radius: 0 5px 5px 0;
  }
  .seg button.on {
    background: var(--a1);
    color: var(--on-accent);
    border-color: var(--a1);
  }
  .warn {
    color: var(--a1);
  }
  .plain {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    padding: 0.45rem 0.9rem;
    font: inherit;
    cursor: pointer;
  }
  .hint {
    color: var(--muted);
  }
  .error {
    color: var(--danger);
  }
</style>
