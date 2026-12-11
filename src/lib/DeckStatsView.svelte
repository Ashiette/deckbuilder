<script lang="ts">
  // Stats sub-tab (round 15): the deck's value, the mana curve, colours (pips against land sources, with the
  // basic-land advice), card types, rule checks, tokens. Chart colours are the mana colours, never themed.
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import CircleX from "@lucide/svelte/icons/circle-x";
  import CircleHelp from "@lucide/svelte/icons/circle-help";
  import Plus from "@lucide/svelte/icons/plus";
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
    [0, "No"],
    [0.5, "A bit"],
    [1, "A lot"],
  ];
  const LANDS: Record<string, string> = { W: "Plains", U: "Island", B: "Swamp", R: "Mountain", G: "Forest" };
  let allPrices = $state(false);
  let allBuy = $state(false);
  const euros = (n: number) => n.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + " €";
  const short = (name: string) => name.split(",")[0].split(" // ")[0];
  const failed = $derived(s?.rules.filter((r) => r.ok === false).length ?? 0);
</script>

{#if error}
  <p class="error">{error}</p>
{:else if !s}
  <p class="muted">Loading…</p>
{:else}
  <section class="card glass">
    <div class="value-head">
      <span>
        <small class="muted">Deck value</small><b class="total">{euros(s.value.total_eur)}</b>
        {#if s.value.top.length}<button class="link" onclick={() => (allPrices = !allPrices)}>{allPrices ? "Fewer ‹" : "All prices ›"}</button>{/if}
      </span>
      <span class="buy">
        <small class="muted">To buy</small>
        <b class="total" class:none={!s.value.to_buy.length && !s.value.to_buy_unpriced.length}>{euros(s.value.to_buy_eur)}</b>
        {#if s.value.to_buy.length || s.value.to_buy_unpriced.length}
          <button class="link" onclick={() => (allBuy = !allBuy)}>
            {s.value.to_buy.reduce((n, c) => n + c.qty, 0) + s.value.to_buy_unpriced.length} card{s.value.to_buy.length + s.value.to_buy_unpriced.length > 1 ? "s" : ""} {allBuy ? "‹" : "›"}
          </button>
        {:else}
          <small class="muted">You own every card</small>
        {/if}
      </span>
    </div>
    {#if allBuy}
      <table class="value">
        <tbody>
          {#each s.value.to_buy as v (v.name)}
            <tr><td>{v.name}{v.qty > 1 ? ` ×${v.qty}` : ""}</td><td class="num">{euros(v.price_eur * v.qty)}</td></tr>
          {/each}
          {#each s.value.to_buy_unpriced as n (n)}
            <tr><td>{n}</td><td class="num muted">no price</td></tr>
          {/each}
        </tbody>
      </table>
      <p class="sub">Cards of this list you own nowhere (in no box and no deck), basic lands left out, at the cheapest printing's Cardmarket price.</p>
    {/if}
    {#if allPrices}
      <table class="value">
        <tbody>
          {#each s.value.top as v (v.name)}
            <tr><td>{v.name}{v.qty > 1 ? ` ×${v.qty}` : ""}</td><td class="num">{euros(v.price_eur * v.qty)}</td></tr>
          {/each}
        </tbody>
      </table>
      <p class="sub">
        Scryfall's euro price for the printing in the deck (foil price for foils).
        {#if s.value.unpriced.length}No price for {s.value.unpriced.length} card{s.value.unpriced.length > 1 ? "s" : ""}.{/if}
      </p>
    {:else if s.value.top.length}
      <p class="expensive">
        <span class="muted">Most expensive:</span>
        {#each s.value.top.slice(0, 3) as v, i (v.name)}{i ? " · " : " "}<b>{short(v.name)}</b> {euros(v.price_eur)}{/each}
      </p>
    {/if}
  </section>

  <section class="card glass">
    <h3>Mana curve</h3>
    <ManaCurve bars={s.curve} />
    <p class="sub">Average mana value {s.avg_mv.toFixed(1)} (lands not counted), {s.avg_mv_with_lands.toFixed(1)} with lands. Maybeboard left out.</p>
  </section>

  {#if s.mana.colours.length}
    <section class="card glass">
      <h3>Colours: pips and land sources</h3>
      <div class="weight">
        <span class="muted">Weigh cheap spells' pips more</span>
        <div class="seg">
          {#each WEIGHTS as [w, label] (w)}
            <button class:on={weight === w} onclick={() => (weight = w)} aria-pressed={weight === w}>{label}</button>
          {/each}
        </div>
      </div>
      {#each s.mana.colours as c (c.colour)}
        <div class="colour">
          <span class="name"><i class="ms ms-{c.colour.toLowerCase()} ms-cost ms-shadow"></i> {MANA_NAMES[c.colour]}</span>
          <div class="line">
            <span class="label muted">Pips</span>
            <span class="track"><span class="fill" class:white={c.colour === "W"} style:width={pct(c.pip_share)} style:background={MANA_COLOURS[c.colour]}></span></span>
            <span class="num">{pct(c.pip_share)} <small>({c.pips})</small></span>
          </div>
          <div class="line">
            <span class="label muted">Lands</span>
            <span class="track"><span class="fill hatched" class:white={c.colour === "W"} style:width={pct(c.source_share)} style:--c={MANA_COLOURS[c.colour]}></span></span>
            <span class="num">{pct(c.source_share)} <small>({c.land_sources})</small></span>
          </div>
        </div>
      {/each}
      <p class="sub">
        Pips: share of coloured mana symbols in the spells{weight ? ", cheap spells counting more" : ""}. Lands (hatched): share of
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
          <thead><tr><th></th><th>Now</th><th>Suggested</th></tr></thead>
          <tbody>
            {#each s.mana.colours as c (c.colour)}
              <tr>
                <td><i class="ms ms-{c.colour.toLowerCase()} ms-cost ms-shadow"></i> {LANDS[c.colour]}</td>
                <td>{c.basics}</td>
                <td class:changed={c.basics !== c.suggested_basics}>{c.suggested_basics}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>
  {/if}

  <section class="card glass">
    <h3>Card types <small class="muted">{s.types.reduce((n, t) => n + t.count, 0)}</small></h3>
    <div class="types">
      {#each s.types as t (t.name)}<span><span>{t.name}</span><span class="muted">{t.count}</span></span>{/each}
    </div>
    {#if s.subtypes.length}
      <p class="sub">Most common subtypes: {s.subtypes.map((t) => `${t.name} ${t.count}`).join(" · ")}</p>
    {/if}
  </section>

  <section class="card glass">
    <h3>Rule checks <small class:bad={failed > 0} class="muted">{failed ? `${failed} failing` : "all passing"}</small></h3>
    <ul class="rules">
      {#each s.rules as r (r.key)}
        <li class:fail={r.ok === false} class:unknown={r.ok === null}>
          {#if r.ok === true}<CircleCheck size={19} />{:else if r.ok === false}<CircleX size={19} />{:else}<CircleHelp size={19} />{/if}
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

  {#if s.tokens.length}
    <section class="card glass">
      <h3>Tokens and emblems <small class="muted">{s.tokens.length}</small></h3>
      <ul class="tokens">
        {#each s.tokens as t (t.name + t.type_line)}
          <li>
            <span class="tname">
              {t.name}{#if t.type_line}<small class="type muted">{t.type_line}</small>{/if}
              <small class="by muted">Made by {t.made_by.join(", ")}</small>
            </span>
            <button class="pill add" onclick={() => tokenToProxies(t.scryfall_id, t.name)}><Plus size={14} /> Proxy list</button>
          </li>
        {/each}
      </ul>
      {#if tokenMsg}<p class="sub">{tokenMsg}</p>{/if}
    </section>
  {/if}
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
    align-items: baseline;
    margin: 0 0 10px;
    font-size: 18px;
    font-weight: 600;
  }
  h3 small {
    font-size: 14px;
    font-weight: 400;
  }
  h3 small.bad {
    color: var(--danger);
  }
  .sub {
    color: var(--muted);
    font-size: 13px;
    margin: 8px 0 0;
  }
  .value-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }
  .value-head > span {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }
  .total {
    font-size: 28px;
    font-weight: 700;
  }
  .buy {
    align-items: flex-end;
    text-align: right;
  }
  .buy .total {
    font-size: 22px;
    color: var(--a1);
  }
  .buy .total.none {
    color: var(--muted);
  }
  .expensive {
    margin: 8px 0 0;
    padding-top: 8px;
    border-top: 1px solid var(--edge);
    font-size: 14px;
  }
  .expensive b {
    font-weight: 600;
  }
  .link {
    background: none;
    border: none;
    padding: 4px 0;
    color: var(--a1);
  }
  .value {
    width: 100%;
    border-collapse: collapse;
    margin-top: 8px;
    font-size: 14px;
  }
  .value td {
    padding: 4px 0;
    border-bottom: 1px solid var(--edge);
  }
  .num {
    text-align: right;
    white-space: nowrap;
  }
  .weight {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    margin-bottom: 12px;
    font-size: 14px;
  }
  .seg {
    display: flex;
    flex: none;
    padding: 3px;
    border-radius: 999px;
    border: 1px solid var(--edge);
  }
  .seg button {
    border: none;
    background: none;
    border-radius: 999px;
    padding: 5px 11px;
    font-size: 14px;
    color: var(--muted);
  }
  .seg button.on {
    background: linear-gradient(135deg, var(--a1), var(--a2));
    color: var(--on-accent);
  }
  .colour {
    margin-bottom: 10px;
  }
  .colour .name {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 4px;
  }
  .line {
    display: grid;
    grid-template-columns: 50px 1fr 88px;
    align-items: center;
    gap: 8px;
    font-size: 14px;
  }
  .track {
    height: 10px;
    border-radius: 5px;
    background: var(--surface-2);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    border-radius: 5px;
  }
  /* Land sources: the same colour, hatched, so the two bars differ without colour. */
  .hatched {
    background: repeating-linear-gradient(135deg, var(--c) 0 3px, transparent 3px 6px);
    box-shadow: inset 0 0 0 1px var(--c);
  }
  /* White mana shows on light backgrounds with a darker outline. */
  :global(html[data-theme="light"]) .fill.white {
    box-shadow: inset 0 0 0 1px #8a7a3a;
  }
  :global(html[data-theme="light"]) .hatched.white {
    background: repeating-linear-gradient(135deg, #b9a457 0 3px, transparent 3px 6px);
  }
  .num small {
    color: var(--muted);
  }
  .advice {
    margin: 10px 0 6px;
    font-size: 14px;
  }
  .basics {
    width: 100%;
    border-collapse: collapse;
    font-size: 15px;
  }
  .basics th {
    font-weight: 400;
    color: var(--muted);
    font-size: 13px;
    text-align: right;
    padding: 4px 0;
  }
  .basics td {
    padding: 6px 0;
    border-top: 1px solid var(--edge);
    text-align: right;
  }
  .basics td:first-child {
    text-align: left;
  }
  .basics td.changed {
    color: var(--a1);
    font-weight: 700;
  }
  .types {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0 24px;
  }
  .types > span {
    display: flex;
    justify-content: space-between;
    padding: 7px 0;
    border-bottom: 1px solid var(--edge);
  }
  .rules,
  .tokens {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .rules li {
    display: flex;
    gap: 10px;
    padding: 6px 0;
  }
  .rules li > :global(svg) {
    flex: none;
    margin-top: 1px;
    color: var(--win);
  }
  .rules li.fail > :global(svg) {
    color: var(--danger);
  }
  .rules li.unknown > :global(svg) {
    color: var(--muted);
  }
  .rules small {
    display: block;
    color: var(--muted);
    font-size: 13px;
  }
  .rules .cards {
    color: var(--danger);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
  .tokens li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 0;
    border-bottom: 1px solid var(--edge);
  }
  .tokens li:last-child {
    border-bottom: none;
  }
  .tname {
    flex: 1;
    min-width: 0;
  }
  .type,
  .by {
    display: block;
    font-size: 12px;
  }
  .add {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
  }
  .error {
    color: var(--danger);
  }
</style>
