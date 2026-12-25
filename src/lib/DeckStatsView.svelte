<script lang="ts">
  // Stats sub-tab (round 15): the deck's value, the mana curve, colours (pips against land sources, with the
  // basic-land advice), card types, rule checks, tokens. Chart colours are the mana colours, never themed.
  import { cn, cnText } from "$lib/cardnames.svelte";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import { locale, num, t } from "$lib/i18n";
  const ts = t.stats;
  import CircleX from "@lucide/svelte/icons/circle-x";
  import CircleHelp from "@lucide/svelte/icons/circle-help";
  import Plus from "@lucide/svelte/icons/plus";
  import Check from "@lucide/svelte/icons/check";
  import { addTokenToProxies, deckStats, MANA_COLOURS, MANA_NAMES, type DeckStats } from "$lib/api";
  import ManaCurve from "$lib/ManaCurve.svelte";

  let { deckId, version }: { deckId: number; version: number } = $props();

  let s = $state<DeckStats | null>(null);
  let error = $state("");
  let tokenMsg = $state("");
  // Tokens added to the proxy list from here (by Scryfall id): the button turns tinted and says so;
  // pressing it again adds one more.
  let added = $state<Record<string, number>>({});
  async function tokenToProxies(id: string) {
    tokenMsg = "";
    try {
      await addTokenToProxies(id, 1, deckId);
      added = { ...added, [id]: (added[id] ?? 0) + 1 };
    } catch (e) {
      tokenMsg = String(e);
    }
  }

  $effect(() => {
    // Reloads when the deck or its contents (version) change. Pips on cheap spells count a bit more
    // (weight 0.5: a one-drop's pip weighs about 1.8 times a six-drop's), the usual Commander advice.
    void version;
    deckStats(deckId, PIP_WEIGHT)
      .then((r) => ((s = r), (error = "")))
      .catch((e) => (error = String(e)));
  });

  const pct = (x: number) => x.toLocaleString(locale, { style: "percent", maximumFractionDigits: 0 });
  const PIP_WEIGHT = 0.5;
  const LANDS = ts.lands;
  let allPrices = $state(false);
  let allBuy = $state(false);
  const euros = (n: number) => n.toLocaleString(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + " €";
  const short = (name: string) => name.split(",")[0].split(" // ")[0];
  const failed = $derived(s?.rules.filter((r) => r.ok === false).length ?? 0);
</script>

{#if error}
  <p class="error">{error}</p>
{:else if !s}
  <p class="muted">{t.common.loading}</p>
{:else}
  <section class="card glass">
    <div class="value-head">
      <span>
        <small class="muted">{ts.deckValue}</small><b class="total">{euros(s.value.total_eur)}</b>
        {#if s.value.top.length}<button class="link" onclick={() => (allPrices = !allPrices)}>{allPrices ? ts.fewer : ts.allPrices}</button>{/if}
      </span>
      <span class="buy">
        <small class="muted">{ts.toBuy}</small>
        <b class="total" class:none={!s.value.to_buy.length && !s.value.to_buy_unpriced.length}>{euros(s.value.to_buy_eur)}</b>
        {#if s.value.to_buy.length || s.value.to_buy_unpriced.length}
          <button class="link" onclick={() => (allBuy = !allBuy)}>
            {ts.nCards(s.value.to_buy.reduce((n, c) => n + c.qty, 0) + s.value.to_buy_unpriced.length)} {allBuy ? "‹" : "›"}
          </button>
        {:else}
          <small class="muted">{ts.ownAll}</small>
        {/if}
      </span>
    </div>
    {#if allBuy}
      <table class="value">
        <tbody>
          {#each s.value.to_buy as v (v.name)}
            <tr><td>{cn(v.name, null)}{v.qty > 1 ? ` ×${v.qty}` : ""}</td><td class="num">{euros(v.price_eur * v.qty)}</td></tr>
          {/each}
          {#each s.value.to_buy_unpriced as n (n)}
            <tr><td>{n}</td><td class="num muted">{ts.noPrice}</td></tr>
          {/each}
        </tbody>
      </table>
      <p class="sub">{ts.toBuyNote}</p>
    {/if}
    {#if allPrices}
      <table class="value">
        <tbody>
          {#each s.value.top as v (v.name)}
            <tr><td>{cn(v.name, null)}{v.qty > 1 ? ` ×${v.qty}` : ""}</td><td class="num">{euros(v.price_eur * v.qty)}</td></tr>
          {/each}
        </tbody>
      </table>
      <p class="sub">
        {ts.priceNote}
        {#if s.value.unpriced.length}{ts.unpriced(s.value.unpriced.length)}{/if}
      </p>
    {:else if s.value.top.length}
      <p class="expensive">
        <span class="muted">{ts.mostExpensive}</span>
        {#each s.value.top.slice(0, 3) as v, i (v.name)}{i ? " · " : " "}<b>{short(v.name)}</b> {euros(v.price_eur)}{/each}
      </p>
    {/if}
  </section>

  <section class="card glass">
    <h3>{ts.curve}</h3>
    <ManaCurve bars={s.curve} />
    <p class="sub">{ts.average(num(s.avg_mv, 1), num(s.avg_mv_with_lands, 1))}</p>
  </section>

  {#if s.mana.colours.length}
    <section class="card glass">
      <h3>{ts.coloursTitle}</h3>
      {#each s.mana.colours as c (c.colour)}
        <div class="colour">
          <span class="name"><i class="ms ms-{c.colour.toLowerCase()} ms-cost ms-shadow"></i> {MANA_NAMES[c.colour]}</span>
          <div class="line">
            <span class="label muted">{ts.pips}</span>
            <span class="track"><span class="fill" class:white={c.colour === "W"} style:width="{Math.round(c.pip_share * 100)}%" style:background={MANA_COLOURS[c.colour]}></span></span>
            <span class="num">{pct(c.pip_share)} <small>({c.pips})</small></span>
          </div>
          <div class="line">
            <span class="label muted">{ts.landsLabel}</span>
            <span class="track"><span class="fill hatched" class:white={c.colour === "W"} style:width="{Math.round(c.source_share * 100)}%" style:--c={MANA_COLOURS[c.colour]}></span></span>
            <span class="num">{pct(c.source_share)} <small>({c.land_sources})</small></span>
          </div>
        </div>
      {/each}
      <p class="sub">
        {ts.pipsNote}
        {#if s.mana.colours.some((c) => c.other_sources)}
          {ts.otherMana(s.mana.colours
            .filter((c) => c.other_sources)
            .map((c) => `${c.other_sources} ${MANA_NAMES[c.colour].toLowerCase()}`)
            .join(", "))}
        {/if}
      </p>
      {#if s.mana.advice}
        <p class="advice">{s.mana.advice}</p>
        <table class="basics">
          <thead><tr><th></th><th>{ts.now}</th><th>{ts.suggested}</th></tr></thead>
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
    <h3>{ts.types} <small class="muted">{s.types.reduce((n, x) => n + x.count, 0)}</small></h3>
    <div class="types">
      {#each s.types as ty (ty.name)}<span><span>{t.collection.typeNames[ty.name] ?? (ty.name === "Kindred" ? t.stats.kindred : ty.name)}</span><span class="muted">{ty.count}</span></span>{/each}
    </div>
    {#if s.subtypes.length}
      <p class="sub">{ts.subtypes(s.subtypes.map((x) => `${x.name} ${x.count}`).join(" · "))}</p>
    {/if}
  </section>

  <section class="card glass">
    <h3>{ts.rules} <small class:bad={failed > 0} class="muted">{failed ? ts.failing(failed) : ts.allPassing}</small></h3>
    <ul class="rules">
      {#each s.rules as r (r.key)}
        <li class:fail={r.ok === false} class:unknown={r.ok === null}>
          {#if r.ok === true}<CircleCheck size={19} />{:else if r.ok === false}<CircleX size={19} />{:else}<CircleHelp size={19} />{/if}
          <div>
            <span class="rule">{r.rule}</span>
            <span class="sr">{r.ok === true ? ts.passes : r.ok === false ? ts.fails : ts.notChecked}</span>
            {#if r.detail}<small>{r.detail}</small>{/if}
            {#if r.cards.length}<small class="cards">{r.cards.map(cnText).join(" · ")}</small>{/if}
          </div>
        </li>
      {/each}
    </ul>
  </section>

  {#if s.tokens.length}
    <section class="card glass">
      <h3>{ts.tokens} <small class="muted">{s.tokens.length}</small></h3>
      <ul class="tokens">
        {#each s.tokens as t (t.name + t.type_line)}
          {@const n = added[t.scryfall_id] ?? 0}
          <li>
            <span class="tname">
              {t.name}{#if t.type_line}<small class="type muted">{t.type_line}</small>{/if}
              <small class="by muted">{ts.madeBy(t.made_by.join(", "))}</small>
            </span>
            <button class="pill add" class:soft={n > 0} onclick={() => tokenToProxies(t.scryfall_id)} title={n ? ts.addOneMore : ts.addToProxies}>
              {#if n}<Check size={14} /> {ts.proxiesAdded(n)}{:else}<Plus size={14} /> {ts.proxyList}{/if}
            </button>
          </li>
        {/each}
      </ul>
      {#if tokenMsg}<p class="sub">{tokenMsg}</p>{/if}
    </section>
  {/if}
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
    border-radius: calc(5px * var(--rs));
    background: var(--surface-2);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    border-radius: calc(5px * var(--rs));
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
