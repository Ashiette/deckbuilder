<script lang="ts">
  // A deck's Build sub-tab: how it compares with a usual skeleton, its combos (Commander
  // Spellbook), and EDHREC's suggestions for its commander matched against the collection.
  import {
    addToDeckList,
    deckCombos,
    deckSuggestions,
    openUrl,
    refreshCardLists,
    SKELETON,
    type Combo,
    type DeckCombos,
    type Suggestions,
  } from "$lib/api";
  import SuggestionList from "$lib/SuggestionList.svelte";
  import CardDetailView from "$lib/CardDetailView.svelte";

  let { deckId, onchange }: { deckId: number; onchange: () => void } = $props();

  let sug = $state<Suggestions | null>(null);
  let sugError = $state("");
  let combos = $state<DeckCombos | null>(null);
  let comboError = $state("");
  let rolesBusy = $state(false);
  let detail = $state<string | null>(null);
  let open = $state<Record<string, boolean>>({});

  async function loadSuggestions() {
    try {
      sug = await deckSuggestions(deckId);
      sugError = "";
    } catch (e) {
      sugError = String(e);
    }
  }
  async function loadCombos() {
    try {
      combos = await deckCombos(deckId);
      comboError = "";
    } catch (e) {
      comboError = String(e);
    }
  }
  $effect(() => {
    void deckId;
    loadSuggestions();
    loadCombos();
  });

  async function getRoles() {
    rolesBusy = true;
    try {
      await refreshCardLists(false);
      await loadSuggestions();
    } catch (e) {
      sugError = String(e);
    } finally {
      rolesBusy = false;
    }
  }

  const owned = (name: string) => combos?.missing.find((m) => m.name === name);
  const tag = (c: Combo) =>
    ({ R: "Ruthless", S: "Spicy", P: "Powerful", O: "Oddball", C: "Casual", E: "Exhibition", B: "Bracket 2-ish" })[c.bracket_tag ?? ""] ?? "";
</script>

<!-- ---------- Skeleton ---------- -->
{#if sug?.tally}
  {@const t = sug.tally}
  <section>
    <h3>Against a usual skeleton <small>{t.cards} cards</small></h3>
    {#if sug.roles_known}
      <div class="tally">
        {#each SKELETON as k}
          <div class:low={t[k.key] < k.min}>
            <strong>{t[k.key]}</strong>
            <span>{k.label}</span>
            <small>{k.target}</small>
          </div>
        {/each}
      </div>
      <p class="hint">Roles come from Scryfall's community tags; a card can count in several.</p>
    {:else}
      <p class="hint">
        Ramp, card draw, removal and board wipes come from Scryfall's tags, downloaded once a week.
        <button disabled={rolesBusy} onclick={getRoles}>{rolesBusy ? "Downloading (about a minute)…" : "Download them now"}</button>
      </p>
    {/if}
  </section>
{/if}

<!-- ---------- Combos ---------- -->
<section>
  <h3>Combos <small>Commander Spellbook</small></h3>
  {#if comboError}
    <p class="error">Could not reach Commander Spellbook: {comboError}</p>
  {:else if !combos}
    <p class="hint">Looking for combos…</p>
  {:else}
    {#if combos.included.length}
      <h4>In this deck <span class="count">{combos.included.length}</span></h4>
      {#each combos.included as c (c.id)}
        {@render combo(c)}
      {/each}
    {:else}
      <p class="hint">No known combo in this deck.</p>
    {/if}
    {#if combos.almost.length}
      <h4>One card away <span class="count">{combos.almost.length}</span></h4>
      {#each combos.almost.slice(0, open.__more ? undefined : 8) as c (c.id)}
        {@render combo(c)}
      {/each}
      {#if combos.almost.length > 8 && !open.__more}
        <button class="link" onclick={() => (open.__more = true)}>Show all {combos.almost.length}</button>
      {/if}
    {/if}
  {/if}
</section>

{#snippet combo(c: Combo)}
  <div class="combo">
    <button class="head" onclick={() => (open[c.id] = !open[c.id])}>
      <span>{c.cards.join(" + ")}</span>
      <small>{c.produces.slice(0, 3).join(" · ")}{tag(c) ? ` · ${tag(c)}` : ""}</small>
    </button>
    {#each c.missing as m}
      {@const o = owned(m)}
      <p class="missing">
        Missing: <strong>{m}</strong>
        {#if o?.owned}<span class="have">({o.in_boxes ? `${o.in_boxes} in your boxes` : "you own it, in another deck"})</span>{:else}<span class="not">(not owned)</span>{/if}
      </p>
    {/each}
    {#if open[c.id]}
      {#if c.prerequisites}<p class="pre"><em>Needs:</em> {c.prerequisites}</p>{/if}
      <pre>{c.steps}</pre>
      <button class="link" onclick={() => openUrl(c.url)}>Open on Commander Spellbook</button>
    {/if}
  </div>
{/snippet}

<!-- ---------- EDHREC ---------- -->
<section>
  <h3>Suggestions <small>EDHREC</small></h3>
  {#if sugError}
    <p class="error">{sugError}</p>
  {:else if !sug}
    <p class="hint">Asking EDHREC (and Scryfall for cards this device has not seen yet)…</p>
  {:else}
    <p class="hint">
      From {sug.num_decks.toLocaleString()} decks with {sug.commanders.join(" + ")}.
      <button class="link" onclick={() => openUrl(sug!.url)}>Open on EDHREC</button>
    </p>
    <SuggestionList
      cards={sug.cards}
      actionLabel="Add to deck"
      doneText="added to the deck"
      onaction={async (s) => {
        await addToDeckList(deckId, s.oracle_id!);
        s.in_deck = true;
        if (sug?.tally) sug.tally.cards++;
        onchange();
      }}
      onopen={(s) => (detail = s.oracle_id)}
    />
  {/if}
</section>

{#if detail}
  <CardDetailView oracleId={detail} onclose={() => (detail = null)} />
{/if}

<style>
  section {
    margin-bottom: 1.2rem;
  }
  h3 small,
  .count {
    opacity: 0.6;
    font-weight: normal;
    font-size: 0.8em;
  }
  .tally {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(5.5rem, 1fr));
    gap: 0.4rem;
  }
  .tally div {
    display: flex;
    flex-direction: column;
    align-items: center;
    border: 1px solid var(--line);
    border-radius: 0.4rem;
    padding: 0.3rem;
  }
  .tally strong {
    font-size: 1.3rem;
  }
  .tally .low strong {
    color: var(--a1);
  }
  .tally small {
    opacity: 0.6;
  }
  .combo {
    border: 1px solid var(--line);
    border-radius: 0.4rem;
    padding: 0.4rem;
    margin-bottom: 0.4rem;
  }
  .combo .head {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    background: none;
    border: none;
    color: inherit;
    text-align: left;
    padding: 0;
    cursor: pointer;
    width: 100%;
    font: inherit;
  }
  .combo small {
    opacity: 0.7;
  }
  .missing {
    margin: 0.25rem 0 0;
    font-size: 0.9rem;
  }
  .have {
    color: var(--win);
  }
  .not {
    color: var(--a1);
  }
  .pre {
    font-size: 0.85rem;
  }
  pre {
    white-space: pre-wrap;
    font-family: inherit;
    font-size: 0.85rem;
    opacity: 0.85;
    margin: 0.3rem 0;
  }
  button {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 0.3rem;
    padding: 0.25rem 0.5rem;
    cursor: pointer;
  }
  .link {
    background: none;
    border: none;
    color: var(--info);
    padding: 0;
  }
  .hint {
    opacity: 0.75;
    font-size: 0.9rem;
  }
  .error {
    color: var(--danger);
  }
</style>
