<script lang="ts">
  // Info sub-tab (round 14): the bracket estimate (a minimum) with its reasons and the bracket aimed for,
  // the deck's Markdown notes (synced with the deck), the decklist (copy, save as TXT) and the value.
  import CircleAlert from "@lucide/svelte/icons/circle-alert";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import CircleHelp from "@lucide/svelte/icons/circle-help";
  import Copy from "@lucide/svelte/icons/copy";
  import Download from "@lucide/svelte/icons/download";
  import Palette from "@lucide/svelte/icons/palette";
  import { chooseSavePath, deckNotes, openUrl, deckStats, deckTxt, saveText, setDeckNotes, setTargetBracket, type DeckStats } from "$lib/api";
  import Hex from "$lib/Hex.svelte";
  import { markdown } from "$lib/markdown";
  import MarkdownEditor from "$lib/MarkdownEditor.svelte";

  let {
    deckId,
    version,
    onchange,
    oncolours,
  }: { deckId: number; version: number; onchange?: () => void; oncolours?: () => void } = $props();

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
    deckNotes(deckId)
      .then((n) => (notes = n))
      .catch((e) => (notesMsg = String(e)));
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
    onchange?.(); // the header's hexagon shows the bracket aimed for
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

  // Wizards' bracket names since 14 December 2026 (the old 4 and 5 merged into Unlimited).
  const NAMES = ["", "Exhibition", "Battlecruiser", "Clash", "High-Power", "Unlimited"];
  const euros = (n: number) => n.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + " €";
  const count = (n: number, one: string, many = one + "s") => `${n} ${n === 1 ? one : many}`;

  type Reason = { kind: "warn" | "ok" | "unknown"; text: string; sub?: string };
  const reasons = $derived.by((): Reason[] => {
    if (!s) return [];
    const b = s.bracket;
    const out: Reason[] = [];
    out.push(
      b.game_changers.length
        ? { kind: "warn", text: count(b.game_changers.length, "Game Changer"), sub: `${b.game_changers.join(", ")}. Bracket 3 allows three, bracket 4 six.` }
        : { kind: "ok", text: "No Game Changers" },
    );
    if (b.fast_mana.length)
      out.push({ kind: "warn", text: `Fast mana: ${count(b.fast_mana.length, "Game Changer")}`, sub: `${b.fast_mana.join(", ")}. None in bracket 3, three in bracket 4.` });
    if (!b.lists_known) out.push({ kind: "unknown", text: "Mass land denial and extra turns not checked", sub: "Their lists download once the phone is online." });
    else if (!b.mass_land_denial.length && !b.extra_turns.length) out.push({ kind: "ok", text: "No mass land denial, no extra turns" });
    else {
      if (b.mass_land_denial.length) out.push({ kind: "warn", text: `Mass land denial: ${count(b.mass_land_denial.length, "card")}`, sub: `${b.mass_land_denial.join(", ")}. Only in bracket 5.` });
      if (b.mass_land_denial.length === 0) out.push({ kind: "ok", text: "No mass land denial" });
      if (b.extra_turns.length)
        out.push({
          kind: b.extra_turns.length > 1 ? "warn" : "ok",
          text: `Extra turns: ${count(b.extra_turns.length, "card")}`,
          sub: `${b.extra_turns.join(", ")}. ${b.extra_turns.length > 1 ? "More than one: bracket 4." : "One per deck is fine up to bracket 3."}`,
        });
      else out.push({ kind: "ok", text: "No extra turns" });
    }
    if (!b.combos_known) out.push({ kind: "unknown", text: "Two-card combos not looked up yet", sub: "Open the Build sub-tab once online (Commander Spellbook)." });
    else
      out.push(
        b.two_card_combos.length
          ? { kind: "warn", text: count(b.two_card_combos.length, "two-card combo"), sub: `${b.two_card_combos.join(" · ")} (Commander Spellbook). None up to bracket 3.` }
          : { kind: "ok", text: "No two-card combo" },
      );
    return out;
  });
</script>

{#if error}
  <p class="error">{error}</p>
{:else if !s}
  <p class="muted">Loading…</p>
{:else}
  {@const b = s.bracket}
  <section class="card glass">
    <h3>Bracket estimate</h3>
    <div class="hero">
      <Hex n={b.minimum} size={58} />
      <span>
        <strong>{NAMES[b.minimum]}{b.minimum < 5 ? " or higher" : ""}</strong>
        <small class="muted">The lowest bracket this list fits. How it plays can still put it higher.</small>
      </span>
    </div>
    <ul class="reasons">
      {#each reasons as r (r.text)}
        <li class={r.kind}>
          {#if r.kind === "ok"}<CircleCheck size={19} />{:else if r.kind === "warn"}<CircleAlert size={19} />{:else}<CircleHelp size={19} />{/if}
          <span>{r.text}{#if r.sub}<small class="muted">{r.sub}</small>{/if}</span>
        </li>
      {/each}
    </ul>

    <h4>Bracket you aim for</h4>
    <div class="aims">
      {#each [1, 2, 3, 4, 5] as n (n)}
        <button class="aim" class:on={b.target === n} onclick={() => target(b.target === n ? null : n)} aria-pressed={b.target === n}>
          <Hex {n} size={34} />
          <small>{NAMES[n]}</small>
        </button>
      {/each}
    </div>
    {#if b.target !== null && b.target < b.minimum}
      <p class="verdict bad">Above your target: this list fits bracket {b.minimum} at the lowest, you aim for {b.target}.</p>
    {:else if b.target !== null}
      <p class="verdict good">Bracket {b.target} ({NAMES[b.target]}): the list fits it.</p>
    {:else}
      <p class="verdict muted">Tap a bracket to aim for it; tap it again to stop.</p>
    {/if}
  </section>

  <section class="card glass">
    <h3>
      Notes
      {#if !editing}<button class="link" onclick={() => ((draft = notes), (editing = true))}>{notes ? "Edit" : "Write notes"}</button>{/if}
    </h3>
    {#if editing}
      <MarkdownEditor bind:value={draft} rows={10} placeholder={"## Game plan\n- Ramp early\n- **Win** with {G}{G} tokens"} />
      <p class="muted small">Markdown: # heading, - list, **bold**, *italics*, [link](https://…), {"{G}"} mana symbols.</p>
      <div class="row">
        <button class="primary" onclick={saveNotes}>Save</button>
        <button onclick={() => (editing = false)}>Cancel</button>
      </div>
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
    {:else}
      <p class="muted small">Game plan, combos to look for, mulligan rules… (Markdown).</p>
    {/if}
    {#if notesMsg}<p class="error">{notesMsg}</p>{/if}
  </section>

  <section class="card glass">
    <h3>Decklist</h3>
    <div class="row">
      <button class="pill act" onclick={copyTxt}><Copy size={16} /> Copy decklist</button>
      <button class="pill act" onclick={saveTxt}><Download size={16} /> Save as TXT…</button>
    </div>
    {#if exported}<p class="muted small">{exported}</p>{/if}
  </section>

  {#if oncolours}
    <section class="card glass">
      <h3>Colours</h3>
      <div class="value">
        <span class="muted small-top">The accent of buttons and highlights while this deck is open.</span>
        <button class="pill act" onclick={oncolours}><Palette size={16} /> Deck colours…</button>
      </div>
    </section>
  {/if}

  <section class="card glass">
    <h3>Value</h3>
    <div class="value"><span>Whole deck</span><b>{euros(s.value.total_eur)}</b></div>
    {#if s.value.unpriced.length}<p class="muted small">No price for {s.value.unpriced.length} card{s.value.unpriced.length === 1 ? "" : "s"}.</p>{/if}
  </section>
{/if}

<style>
  .card {
    border-radius: 20px;
    padding: 14px 16px;
    margin-bottom: 12px;
  }
  h3 {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin: 0 0 10px;
    font-size: 18px;
    font-weight: 600;
  }
  h4 {
    margin: 16px 0 8px;
    font-size: 15px;
    font-weight: 500;
    color: var(--muted);
  }
  .hero {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .hero span {
    display: flex;
    flex-direction: column;
  }
  .hero strong {
    font-size: 19px;
    font-weight: 600;
  }
  .hero small {
    font-size: 13px;
  }
  .reasons {
    list-style: none;
    margin: 14px 0 0;
    padding: 0;
    display: grid;
    gap: 10px;
  }
  .reasons li {
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }
  .reasons li > :global(svg) {
    flex: none;
    margin-top: 1px;
  }
  .reasons span {
    display: flex;
    flex-direction: column;
  }
  .reasons small {
    font-size: 13px;
  }
  .warn > :global(svg) {
    color: #e0b04f;
  }
  .ok > :global(svg) {
    color: var(--win);
  }
  .unknown > :global(svg) {
    color: var(--muted);
  }
  .aims {
    display: flex;
    justify-content: space-between;
    gap: 4px;
  }
  .aim {
    flex: 1;
    display: grid;
    justify-items: center;
    gap: 4px;
    padding: 8px 2px;
    border-radius: 14px;
    background: none;
    border: 1px solid transparent;
  }
  .aim small {
    font-size: 12px;
    color: var(--muted);
  }
  .aim.on {
    border-color: var(--a1);
    box-shadow: 0 0 10px var(--glow);
    background: color-mix(in srgb, var(--a1) 12%, transparent);
  }
  .aim.on small {
    color: var(--text);
  }
  .verdict {
    margin: 10px 0 0;
    font-size: 14px;
  }
  .good {
    color: var(--win);
  }
  .bad {
    color: var(--danger);
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--a1);
    font-size: 15px;
    font-weight: 400;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .act {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    padding: 7px 14px;
  }
  .small {
    font-size: 13px;
    margin: 8px 0 0;
  }
  .md :global(h1),
  .md :global(h2),
  .md :global(h3),
  .md :global(h4),
  .md :global(h5) {
    margin: 0.6rem 0 0.3rem;
    font-size: 16px;
  }
  .md :global(p),
  .md :global(ul),
  .md :global(ol) {
    margin: 0.3rem 0;
  }
  .md :global(a) {
    color: var(--a1);
  }
  .value {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }
  .small-top {
    font-size: 14px;
  }
  .value b {
    font-weight: 600;
  }
  .error {
    color: var(--danger);
  }
</style>
