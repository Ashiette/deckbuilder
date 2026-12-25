<script lang="ts">
  // Info sub-tab (round 14): the bracket estimate (a minimum) with its reasons and the bracket aimed for,
  // the deck's Markdown notes (synced with the deck), the decklist (copy, save as TXT) and the value.
  import { cnText } from "$lib/cardnames.svelte";
  import CircleAlert from "@lucide/svelte/icons/circle-alert";
  import { locale, t } from "$lib/i18n";
  const ti = t.info;
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import CircleHelp from "@lucide/svelte/icons/circle-help";
  import Copy from "@lucide/svelte/icons/copy";
  import Download from "@lucide/svelte/icons/download";
  import Palette from "@lucide/svelte/icons/palette";
  import { chooseSavePath, deckNotes, openUrl, deckStats, deckTxt, saveText, setDeckNotes, setTargetBracket, deckThemes, setDeckTheme, type DeckStats, type Theme } from "$lib/api";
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
    loadThemes(); // the themes listed are the bracket's
    onchange?.(); // the header's hexagon follows the bracket aimed for
  }

  // The kind of deck aimed for: one of the commander's EDHREC themes (for the bracket aimed for).
  let themes = $state<Theme[] | null>(null);
  let theme = $state<string | null>(null);
  let themesMsg = $state("");
  let allThemes = $state(false);
  async function loadThemes() {
    try {
      const r = await deckThemes(deckId);
      themes = r.themes;
      theme = r.theme;
      themesMsg = "";
    } catch (e) {
      themes = [];
      themesMsg = ti.themesOffline(String(e));
    }
  }
  $effect(() => {
    void deckId;
    loadThemes();
  });
  async function chooseTheme(slug: string | null) {
    try {
      await setDeckTheme(deckId, slug);
      theme = slug;
      onchange?.(); // the Build sub-tab follows it
    } catch (e) {
      themesMsg = String(e);
    }
  }
  // The chosen one is always shown, even past the first twelve or absent from this bracket's page.
  const shownThemes = $derived.by(() => {
    const list = themes ?? [];
    const first = allThemes ? list : list.slice(0, 12);
    if (theme && !first.some((t) => t.slug === theme)) {
      const chosen = list.find((t) => t.slug === theme) ?? { slug: theme, name: theme.replace(/-/g, " "), count: 0 };
      return [chosen, ...first];
    }
    return first;
  });

  let exported = $state("");
  async function copyTxt() {
    try {
      const { text } = await deckTxt(deckId);
      await navigator.clipboard.writeText(text);
      exported = ti.copied;
    } catch (e) {
      exported = String(e);
    }
  }

  async function saveTxt() {
    try {
      const { name, text } = await deckTxt(deckId);
      const path = await chooseSavePath(`${name}.txt`, ti.decklist, "txt");
      if (!path) return;
      await saveText(path, text);
      exported = ti.saved;
    } catch (e) {
      exported = String(e);
    }
  }

  // Wizards' bracket names since 14 December 2026 (the old 4 and 5 merged into Unlimited).
  const NAMES = ["", "Exhibition", "Battlecruiser", "Clash", "High-Power", "Unlimited"];
  const euros = (n: number) => n.toLocaleString(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + " €";

  type Reason = { kind: "warn" | "ok" | "unknown"; text: string; sub?: string };
  const reasons = $derived.by((): Reason[] => {
    if (!s) return [];
    const b = s.bracket;
    const out: Reason[] = [];
    out.push(
      b.game_changers.length
        ? { kind: "warn", text: ti.gameChangers(b.game_changers.length), sub: ti.gameChangersSub(b.game_changers.map(cnText).join(", ")) }
        : { kind: "ok", text: ti.noGameChangers },
    );
    if (b.fast_mana.length)
      out.push({ kind: "warn", text: ti.fastMana(b.fast_mana.length), sub: ti.fastManaSub(b.fast_mana.map(cnText).join(", ")) });
    if (!b.lists_known) out.push({ kind: "unknown", text: ti.listsUnknown, sub: ti.listsUnknownSub });
    else if (!b.mass_land_denial.length && !b.extra_turns.length) out.push({ kind: "ok", text: ti.noMldNoTurns });
    else {
      if (b.mass_land_denial.length) out.push({ kind: "warn", text: ti.mld(b.mass_land_denial.length), sub: ti.mldSub(b.mass_land_denial.map(cnText).join(", ")) });
      if (b.mass_land_denial.length === 0) out.push({ kind: "ok", text: ti.noMld });
      if (b.extra_turns.length)
        out.push({
          kind: b.extra_turns.length > 1 ? "warn" : "ok",
          text: ti.extraTurns(b.extra_turns.length),
          sub: ti.extraTurnsSub(b.extra_turns.map(cnText).join(", "), b.extra_turns.length > 1),
        });
      else out.push({ kind: "ok", text: ti.noExtraTurns });
    }
    if (!b.combos_known) out.push({ kind: "unknown", text: ti.combosUnknown, sub: ti.combosUnknownSub });
    else
      out.push(
        b.two_card_combos.length
          ? { kind: "warn", text: ti.combos(b.two_card_combos.length), sub: ti.combosSub(b.two_card_combos.map(cnText).join(" · ")) }
          : { kind: "ok", text: ti.noCombo },
      );
    return out;
  });
</script>

{#if error}
  <p class="error">{error}</p>
{:else if !s}
  <p class="muted">{t.common.loading}</p>
{:else}
  {@const b = s.bracket}
  <section class="card glass">
    <h3>{ti.estimate}</h3>
    <div class="hero">
      <Hex n={b.target ?? b.minimum} size={58} />
      <span>
        {#if b.target !== null}
          <strong>{NAMES[b.target]}</strong>
          <small class="muted">{ti.byHand(b.minimum)}</small>
        {:else}
          <strong>{NAMES[b.minimum]}{b.minimum < 5 ? ti.orHigher : ""}</strong>
          <small class="muted">{ti.lowest}</small>
        {/if}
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

    <h4>{ti.aim}</h4>
    <div class="aims">
      {#each [1, 2, 3, 4, 5] as n (n)}
        <button class="aim" class:on={b.target === n} onclick={() => target(b.target === n ? null : n)} aria-pressed={b.target === n}>
          <Hex {n} size={34} />
          <small>{NAMES[n]}</small>
        </button>
      {/each}
    </div>
    {#if b.target !== null && b.target < b.minimum}
      <p class="verdict">{ti.above(b.minimum, b.target)}</p>
    {:else if b.target !== null}
      <p class="verdict good">{ti.fits(b.target, NAMES[b.target])}</p>
    {:else}
      <p class="verdict muted">{ti.tapBracket}</p>
    {/if}

    <h4>{ti.kind}</h4>
    {#if themes === null}
      <p class="verdict muted">{ti.asking}</p>
    {:else}
      {#if shownThemes.length}
        <div class="themes">
          {#each shownThemes as t (t.slug)}
            <button class="chip" class:on={theme === t.slug} aria-pressed={theme === t.slug} onclick={() => chooseTheme(theme === t.slug ? null : t.slug)}>
              {t.name}{#if t.count}<small>{t.count.toLocaleString(locale)}</small>{/if}
            </button>
          {/each}
          {#if !allThemes && themes.length > 12}<button class="link" onclick={() => (allThemes = true)}>{ti.moreThemes(themes.length - 12)}</button>{/if}
        </div>
      {/if}
      <p class="verdict muted">
        {#if themesMsg}{themesMsg}
        {:else if theme}{ti.following(b.target, shownThemes.find((x) => x.slug === theme)?.name ?? theme)}
        {:else if !themes.length}{ti.noThemes}
        {:else}{ti.pickTheme(b.target)}{/if}
      </p>
    {/if}
  </section>

  <section class="card glass">
    <h3>
      {ti.notes}
      {#if !editing}<button class="link" onclick={() => ((draft = notes), (editing = true))}>{notes ? ti.edit : ti.writeNotes}</button>{/if}
    </h3>
    {#if editing}
      <MarkdownEditor bind:value={draft} rows={10} placeholder={ti.notesPlaceholder} />
      <p class="muted small">{ti.mdHelp}</p>
      <div class="row">
        <button class="primary" onclick={saveNotes}>{t.common.save}</button>
        <button onclick={() => (editing = false)}>{t.common.cancel}</button>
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
      <p class="muted small">{ti.notesEmpty}</p>
    {/if}
    {#if notesMsg}<p class="error">{notesMsg}</p>{/if}
  </section>

  <section class="card glass">
    <h3>{ti.decklist}</h3>
    <div class="row">
      <button class="pill act" onclick={copyTxt}><Copy size={16} /> {ti.copyList}</button>
      <button class="pill act" onclick={saveTxt}><Download size={16} /> {ti.saveTxt}</button>
    </div>
    {#if exported}<p class="muted small">{exported}</p>{/if}
  </section>

  {#if oncolours}
    <section class="card glass">
      <h3>{ti.colours}</h3>
      <div class="value">
        <span class="muted small-top">{ti.coloursNote}</span>
        <button class="pill act" onclick={oncolours}><Palette size={16} /> {ti.deckColours}</button>
      </div>
    </section>
  {/if}

  <section class="card glass">
    <h3>{ti.value}</h3>
    <div class="value"><span>{ti.wholeDeck}</span><b>{euros(s.value.total_eur)}</b></div>
    {#if s.value.unpriced.length}<p class="muted small">{ti.noPrice(s.value.unpriced.length)}</p>{/if}
  </section>
{/if}

<style>
  .card {
    border-radius: calc(20px * var(--rp));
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
    color: var(--warn);
  }
  .ok > :global(svg) {
    color: var(--win);
  }
  .unknown > :global(svg) {
    color: var(--muted);
  }
  .themes {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 4px 0 6px;
  }
  .themes .chip {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    padding: 6px 12px;
    border-radius: var(--r-pill);
    border: 1px solid var(--edge);
    background: var(--glass);
    color: inherit;
    font: inherit;
    font-size: 13.5px;
  }
  .themes .chip small {
    color: var(--muted);
    font-size: 11.5px;
  }
  .themes .chip.on {
    border-color: var(--a1);
    background: color-mix(in srgb, var(--a1) 22%, transparent);
  }
  .themes .link {
    border: none;
    background: none;
    color: var(--a1);
    font: inherit;
    font-size: 13px;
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
    border-radius: calc(14px * var(--rp));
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
