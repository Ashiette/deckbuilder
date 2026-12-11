<script lang="ts">
  // Stats sub-tab: rule checks first (what needs fixing), then the curve, the mana base with its
  // basic-land advice, card types, tokens and the deck's value.
  import { addTokenToProxies, deckStats, keep, remember, MANA_COLOURS, MANA_NAMES, type DeckStats } from "$lib/api";
  import ManaCurve from "$lib/ManaCurve.svelte";

  let { deckId, version }: { deckId: number; version: number } = $props();

  let s = $state<DeckStats | null>(null);
  let error = $state("");
  let weight = $state<number>(remember("pipWeight", 0.5));
  let tokenMsg = $state("");
  async function tokenToProxies(id: string, name: string) {
    tokenMsg = "";
    try {
      await addTokenToProxies(id, 1, deckId);
      tokenMsg = `${name} token added to the proxy list.`;
    } catch (e) {
      tokenMsg = String(e);
    }
  }

  $effect(() => {
    // Reloads when the deck, the weighting or the deck's contents (version) change.
    const w = weight;
    void version;
    keep("pipWeight", w);
    deckStats(deckId, w)
      .then((r) => ((s = r), (error = "")))
      .catch((e) => (error = String(e)));
  });

  const pct = (x: number) => `${Math.round(x * 100)}%`;
  const WEIGHTS: [number, string][] = [
    [0, "Off"],
    [0.5, "Some"],
    [1, "Strong"],
  ];
  const LANDS: Record<string, string> = { W: "Plains", U: "Island", B: "Swamp", R: "Mountain", G: "Forest" };
  const failed = $derived(s?.rules.filter((r) => r.ok === false).length ?? 0);
</script>

{#if error}
  <p class="error">{error}</p>
{:else if !s}
  <p class="hint">Loading…</p>
{:else}
  <section>
    <h3>Rule checks <span class="count">{failed ? `${failed} failing` : "all passing"}</span></h3>
    <ul class="rules">
      {#each s.rules as r (r.key)}
        <li class:fail={r.ok === false} class:unknown={r.ok === null}>
          <span class="mark" aria-hidden="true">{r.ok === true ? "✓" : r.ok === false ? "✗" : "?"}</span>
          <div>
            <span class="rule">{r.rule}</span>
            <span class="sr">{r.ok === true ? "passes" : r.ok === false ? "fails" : "not checked yet"}</span>
            {#if r.detail}<small>{r.detail}</small>{/if}
            {#if r.cards.length}<small class="cards">{r.cards.join(" · ")}</small>{/if}
          </div>
        </li>
      {/each}
    </ul>
  </section>

  <section>
    <h3>Mana curve</h3>
    <p class="sub">
      Average mana value {s.avg_mv.toFixed(2)} without lands, {s.avg_mv_with_lands.toFixed(2)} with lands. Commander
      included, maybeboard left out.
    </p>
    <ManaCurve bars={s.curve} />
  </section>

  {#if s.mana.colours.length}
    <section>
      <h3>Colours: pips needed and land sources</h3>
      <div class="weight">
        <span>Weigh cheap spells' pips more:</span>
        <div class="seg">
          {#each WEIGHTS as [w, label] (w)}
            <button class:on={weight === w} onclick={() => (weight = w)}>{label}</button>
          {/each}
        </div>
      </div>
      <div class="pips">
        {#each s.mana.colours as c (c.colour)}
          <div class="colour">
            <span class="name"><i class="ms ms-{c.colour.toLowerCase()} ms-cost ms-shadow"></i> {MANA_NAMES[c.colour]}</span>
            <div class="pair">
              <div class="line">
                <span class="label">Pips</span>
                <span class="track"><span class="fill" style:width={pct(c.pip_share)} style:background={MANA_COLOURS[c.colour]}></span></span>
                <span class="num">{pct(c.pip_share)} <small>({c.pips})</small></span>
              </div>
              <div class="line">
                <span class="label">Lands</span>
                <span class="track"><span class="fill hatched" style:width={pct(c.source_share)} style:--c={MANA_COLOURS[c.colour]}></span></span>
                <span class="num">{pct(c.source_share)} <small>({c.land_sources})</small></span>
              </div>
            </div>
          </div>
        {/each}
      </div>
      <p class="sub">
        Pips: share of coloured mana symbols in the spells{weight ? ", cheap spells counting more" : ""}. Lands: share of
        coloured land sources (a dual land counts for both colours; fetch lands for what they can find).
        {#if s.mana.colours.some((c) => c.other_sources)}
          Other cards making mana: {s.mana.colours
            .filter((c) => c.other_sources)
            .map((c) => `${c.other_sources} ${MANA_NAMES[c.colour].toLowerCase()}`)
            .join(", ")}.
        {/if}
      </p>
      {#if s.mana.advice}
        <p class="advice">{s.mana.advice}</p>
        <table class="basics">
          <thead><tr><th>Basic land</th><th>Now</th><th>Suggested</th></tr></thead>
          <tbody>
            {#each s.mana.colours as c (c.colour)}
              <tr class:changed={c.basics !== c.suggested_basics}>
                <td>{LANDS[c.colour]}</td><td>{c.basics}</td><td>{c.suggested_basics}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>
  {/if}

  <section>
    <h3>Card types</h3>
    <ul class="bars">
      {#each s.types as t (t.name)}
        {@const most = s.types[0]?.count || 1}
        <li>
          <span class="tname">{t.name}</span>
          <span class="track"><span class="fill neutral" style:width={pct(t.count / most)}></span></span>
          <span class="num">{t.count}</span>
        </li>
      {/each}
    </ul>
    {#if s.subtypes.length}
      <p class="sub">Most common subtypes: {s.subtypes.map((t) => `${t.name} ${t.count}`).join(" · ")}</p>
    {/if}
  </section>

  {#if s.tokens.length}
    <section>
      <h3>Tokens and emblems <span class="count">{s.tokens.length}</span></h3>
      <ul class="tokens">
        {#each s.tokens as t (t.name + t.type_line)}
          <li>
            <button class="add" onclick={() => tokenToProxies(t.scryfall_id, t.name)}>+ Proxy list</button>
            <span class="tname">{t.name}</span>
            {#if t.type_line}<small>{t.type_line}</small>{/if}
            <small class="by">Made by {t.made_by.join(", ")}</small>
          </li>
        {/each}
      </ul>
      {#if tokenMsg}<p class="sub">{tokenMsg}</p>{/if}
    </section>
  {/if}

  <section>
    <h3>Value <span class="count">{s.value.total_eur.toFixed(2)} €</span></h3>
    <table class="value">
      <tbody>
        {#each s.value.top as v (v.name)}
          <tr><td>{v.name}{v.qty > 1 ? ` ×${v.qty}` : ""}</td><td class="num">{(v.price_eur * v.qty).toFixed(2)} €</td></tr>
        {/each}
      </tbody>
    </table>
    <p class="sub">
      Scryfall's euro price for the printing in the deck (foil price for foils), one price per card.
      {#if s.value.unpriced.length}No price for {s.value.unpriced.length} card{s.value.unpriced.length > 1 ? "s" : ""}.{/if}
    </p>
  </section>
{/if}

<style>
  section {
    margin-bottom: 1.4rem;
  }
  h3 {
    font-size: 1rem;
    margin: 1rem 0 0.4rem;
    border-bottom: 1px solid var(--line);
    padding-bottom: 0.2rem;
  }
  .count {
    color: var(--muted);
    font-weight: normal;
    font-size: 0.85em;
  }
  .sub {
    color: var(--muted);
    font-size: 0.8rem;
    margin: 0.3rem 0;
  }
  .rules {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .rules li {
    display: flex;
    gap: 0.5rem;
    padding: 0.3rem 0;
    border-bottom: 1px solid var(--surface);
  }
  .mark {
    width: 1.2rem;
    flex: none;
    font-weight: 700;
    color: var(--win);
  }
  .fail .mark {
    color: var(--danger);
  }
  .unknown .mark {
    color: var(--muted);
  }
  .rules small {
    display: block;
    color: var(--text-soft);
  }
  .rules .cards {
    color: #e0a08f;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
  .weight {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 0.8rem;
    align-items: center;
    font-size: 0.85rem;
    margin-bottom: 0.5rem;
  }
  .seg {
    display: flex;
  }
  .seg button {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    padding: 0.25rem 0.6rem;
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
  .pips {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    max-width: 32rem;
  }
  .colour .name {
    font-size: 0.85rem;
    display: block;
    margin-bottom: 0.15rem;
  }
  .line,
  .bars li {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.8rem;
  }
  .label {
    width: 2.6rem;
    color: var(--muted);
  }
  .track {
    flex: 1;
    height: 10px;
    background: var(--surface);
    border-radius: 0 4px 4px 0;
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    border-radius: 0 4px 4px 0;
  }
  /* Land sources: the same colour, hatched, so the two bars differ without colour. */
  .hatched {
    background: repeating-linear-gradient(135deg, var(--c) 0 3px, transparent 3px 6px);
    box-shadow: inset 0 0 0 1px var(--c);
  }
  .neutral {
    background: #6b6b78;
  }
  .num {
    min-width: 4.2rem;
    text-align: right;
    color: var(--text-soft);
  }
  .num small {
    color: var(--muted);
  }
  .bars {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    max-width: 32rem;
  }
  .tname {
    width: 6.5rem;
  }
  .bars .num {
    min-width: 2rem;
  }
  .advice {
    background: #2a2a1f;
    border-left: 3px solid var(--a1);
    padding: 0.4rem 0.6rem;
    margin: 0.5rem 0;
  }
  table {
    border-collapse: collapse;
    font-size: 0.85rem;
  }
  th,
  td {
    padding: 0.25rem 0.6rem 0.25rem 0;
    border-bottom: 1px solid var(--line);
    text-align: left;
  }
  .basics td:not(:first-child),
  .basics th:not(:first-child) {
    text-align: right;
  }
  tr.changed td {
    color: var(--a1);
  }
  .value {
    width: 100%;
    max-width: 32rem;
  }
  .value .num {
    text-align: right;
  }
  .tokens {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .tokens li {
    padding: 0.3rem 0;
    border-bottom: 1px solid var(--surface);
  }
  .tokens .add {
    float: right;
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    padding: 0.25rem 0.6rem;
    font: inherit;
    font-size: 0.85rem;
    cursor: pointer;
  }
  .tokens small {
    display: block;
    color: var(--muted);
  }
  .tokens .by {
    color: var(--text-soft);
  }
  .hint {
    color: var(--muted);
  }
  .error {
    color: var(--danger);
  }
</style>
