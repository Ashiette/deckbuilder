<script lang="ts">
  // Stats sub-tab: the deck's value first, then Recon (the radar and its lenses: curve, roles, mana, swaps), card
  // types, rule checks, tokens.
  import { cn, cnText } from "$lib/cardnames.svelte";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import { locale, t } from "$lib/i18n";
  const ts = t.stats;
  import CircleX from "@lucide/svelte/icons/circle-x";
  import CircleHelp from "@lucide/svelte/icons/circle-help";
  import Plus from "@lucide/svelte/icons/plus";
  import Check from "@lucide/svelte/icons/check";
  import { addTokenToProxies, deckStats, type DeckStats } from "$lib/api";
  import ReconView from "$lib/ReconView.svelte";

  let { deckId, version, shown, onread, onchange }: { deckId: number; version: number; /** The sub-tab open. */ shown: boolean; onread?: (oracle: string) => void; onchange: () => void } = $props();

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

  const PIP_WEIGHT = 0.5;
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

  <ReconView inside {deckId} {version} {shown} {onread} {onchange} />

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
