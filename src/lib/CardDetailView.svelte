<script lang="ts">
  // Full view of one card: picture, rules text, the copies owned and where they are,
  // and the decks whose list asks for it. Opens over the current screen.
  // Each copy row can be turned into a proxy (or back) and moved, one copy at a time.
  import { onMount } from "svelte";
  import { addToProxies, addToWishlist, cardDetail, cardImage, moveCopy, places, proxyLang, setProxy, type CardDetail, type MoveResult, type OwnedCopy, type Place } from "$lib/api";
  import ManaCost from "$lib/ManaCost.svelte";
  import RemoveFromDeck from "$lib/RemoveFromDeck.svelte";

  let { oracleId, onclose, onchange }: { oracleId: string; onclose: () => void; onchange?: () => void } = $props();

  let d = $state<CardDetail | null>(null);
  let error = $state("");
  let shown = $state(""); // scryfall id of the printing shown
  let back = $state(false);
  let where = $state<Place[]>([]);
  let busy = $state(false);
  let message = $state("");

  async function load() {
    d = await cardDetail(oracleId);
    if (!d.copies.some((c) => c.scryfall_id === shown)) {
      shown = d.copies.find((c) => !c.is_proxy)?.scryfall_id ?? d.copies[0]?.scryfall_id ?? "";
    }
  }

  onMount(async () => {
    try {
      await Promise.all([load(), places().then((p) => (where = p))]);
    } catch (e) {
      error = String(e);
    }
  });

  async function act(what: () => Promise<unknown>, done: string) {
    busy = true;
    message = "";
    try {
      const r = (await what()) as Partial<MoveResult> | undefined;
      const removed = r?.proxies_removed ?? 0;
      message = done;
      if (removed) message += ` ${removed} proxy taken out of that deck.`;
      if (r?.added_to_list) message += ` Added to that deck's list.`;
      await load();
      onchange?.();
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }

  function moveTo(c: OwnedCopy, ev: Event) {
    const sel = ev.currentTarget as HTMLSelectElement;
    const to = Number(sel.value);
    sel.value = "";
    const place = where.find((p) => p.id === to);
    if (place) act(() => moveCopy(c.copy_id, to), `One copy moved to ${place.name}.`);
  }

  const toggleProxy = (c: OwnedCopy) =>
    act(
      () => setProxy(c.copy_id, !c.is_proxy),
      c.qty > 1 ? `One copy marked as ${c.is_proxy ? "real" : "proxy"}.` : `Marked as ${c.is_proxy ? "real" : "proxy"}.`,
    );

  // "1 owned, now in Ratadrabik; also listed in 2 other decks"
  const summary = $derived.by(() => {
    if (!d) return "";
    const real = d.copies.filter((c) => !c.is_proxy);
    const owned = real.reduce((n, c) => n + c.qty, 0);
    const holders = [...new Set(real.map((c) => c.location_name))];
    const proxyDecks = [...new Set(d.copies.filter((c) => c.is_proxy).map((c) => c.location_name))];
    const others = d.wanted_by.filter((w) => !holders.includes(w.name)).length;
    let s = `${owned} owned`;
    if (holders.length) s += `, now in ${holders.join(", ")}`;
    if (proxyDecks.length) s += `; proxy in ${proxyDecks.join(", ")}`;
    if (others) s += `; also listed in ${others} other deck${others > 1 ? "s" : ""}`;
    return s;
  });

  async function toProxies(kind: "card" | "copy_token") {
    if (!shown || !d) return;
    try {
      await addToProxies(kind, shown, 1, null, proxyLang());
      message = kind === "card" ? `${d.name} added to the proxy list.` : `A copy token of ${d.name} added to the proxy list.`;
    } catch (e) {
      message = String(e);
    }
  }

  async function toWishlist(pin: boolean) {
    if (!d) return;
    try {
      await addToWishlist(d.oracle_id, 1, null, pin ? shown : null);
      message = pin ? `${d.name} (this printing) added to the wishlist.` : `${d.name} added to the wishlist.`;
    } catch (e) {
      message = String(e);
    }
  }

  const hasBack = $derived(d?.copies.find((c) => c.scryfall_id === shown)?.has_back ?? false);

  // Rules text with mana symbols drawn as icons.
  function pieces(text: string | null): { t?: string; s?: string }[] {
    if (!text) return [];
    return text.split(/(\{[^}]+\})/).map((p) =>
      /^\{[^}]+\}$/.test(p) ? { s: p.slice(1, -1).toLowerCase().replace("/", "") } : { t: p },
    );
  }

  const faces = $derived(
    d
      ? d.faces.length
        ? d.faces
        : [{ name: d.name, mana_cost: d.mana_cost, type_line: d.type_line, oracle_text: d.oracle_text, power: d.power, toughness: d.toughness, loyalty: d.loyalty }]
      : [],
  );
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="overlay" onclick={onclose}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="panel" onclick={(e) => e.stopPropagation()}>
    <button class="close" onclick={onclose} aria-label="Close">×</button>
    {#if error}
      <p class="error">{error}</p>
    {:else if d}
      <div class="top">
        <div class="picture">
          {#if shown}<img src={cardImage(shown, "normal", back)} alt={d.name} />{/if}
          {#if hasBack}<button onclick={() => (back = !back)}>Turn over</button>{/if}
        </div>
        <div class="text">
          {#each faces as f, i}
            {#if i > 0}<hr />{/if}
            <h2>{f.name} <ManaCost cost={f.mana_cost} /></h2>
            <p class="type">{f.type_line}</p>
            <p class="rules">
              {#each pieces(f.oracle_text) as p}{#if p.s}<i class="ms ms-{p.s} ms-cost"></i>{:else}{p.t}{/if}{/each}
            </p>
            {#if f.power != null}<p class="pt">{f.power}/{f.toughness}</p>{/if}
            {#if f.loyalty != null}<p class="pt">Loyalty {f.loyalty}</p>{/if}
          {/each}
          <p class="tags">
            {#if d.game_changer}<span class="tag gc">Game Changer</span>{/if}
            {#if d.commander_legality === "banned"}<span class="tag ban">Banned in Commander</span>{/if}
          </p>
        </div>
      </div>

      {#if shown}
        <div class="proxybar">
          <button onclick={() => toProxies("card")}>Add to proxy list</button>
          {#if /Creature|Artifact|Enchantment|Planeswalker/.test(d.type_line)}
            <button onclick={() => toProxies("copy_token")}>Add a copy token</button>
          {/if}
          <button onclick={() => toWishlist(false)}>Add to wishlist</button>
          <button onclick={() => toWishlist(true)}>Wishlist this printing</button>
        </div>
      {/if}

      <h3>Copies</h3>
      <p class="summary">{d.name}: {summary}</p>
      {#if message}<p class="message">{message}</p>{/if}
      <table>
        <tbody>
          {#each d.copies as c}
            <tr class:active={c.scryfall_id === shown} onclick={() => ((shown = c.scryfall_id), (back = false))}>
              <td>{c.qty}×</td>
              <td>{c.set_code} {c.collector_number}<br /><small>{c.set_name}</small></td>
              <td>
                {c.rarity}{c.finish !== "normal" ? ` · ${c.finish}` : ""}{c.lang && c.lang !== "en" ? ` · ${c.lang}` : ""}
                {#if c.is_proxy}<span class="tag">proxy</span>{/if}
              </td>
              <td>
                {c.location_kind === "deck" ? "Deck" : "Box"}: {c.location_name}
                <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
                <div class="controls" onclick={(e) => e.stopPropagation()}>
                  {#if c.qty === 1}
                    <label><input type="checkbox" checked={c.is_proxy} disabled={busy} onchange={() => toggleProxy(c)} /> Proxy</label>
                  {:else}
                    <button disabled={busy} onclick={() => toggleProxy(c)}>
                      Make one {c.is_proxy ? "real" : "a proxy"}
                    </button>
                  {/if}
                  <select disabled={busy} onchange={(e) => moveTo(c, e)} aria-label="Move one copy to">
                    <option value="">Move one to…</option>
                    <optgroup label="Decks">
                      {#each where.filter((p) => p.kind === "deck" && p.id !== c.location_id) as p (p.id)}
                        <option value={p.id}>{p.name}</option>
                      {/each}
                    </optgroup>
                    <optgroup label="Boxes">
                      {#each where.filter((p) => p.kind === "box" && p.id !== c.location_id) as p (p.id)}
                        <option value={p.id}>{p.name}</option>
                      {/each}
                    </optgroup>
                  </select>
                </div>
              </td>
              <td class="price">{c.price_eur != null ? `${c.price_eur.toFixed(2)} €` : ""}</td>
            </tr>
          {/each}
        </tbody>
      </table>

      {#if d.wanted_by.length}
        <h3>In decklists</h3>
        <ul class="lists">
          {#each d.wanted_by as w (w.deck_id)}
            {@const here = d.copies.filter((c) => c.location_id === w.deck_id)}
            <li>
              <span class="deckname">{w.name}{w.qty > 1 ? ` (${w.qty})` : ""}</span>
              <RemoveFromDeck
                deckId={w.deck_id}
                deckName={w.name}
                oracleId={d.oracle_id}
                cardName={d.name}
                real={here.filter((c) => !c.is_proxy).reduce((n, c) => n + c.qty, 0)}
                proxies={here.filter((c) => c.is_proxy).reduce((n, c) => n + c.qty, 0)}
                basic={/^Basic /.test(d.type_line)}
                onremoved={async (m) => {
                  message = m;
                  await load();
                  onchange?.();
                }}
              />
            </li>
          {/each}
        </ul>
      {/if}

      {#if shown}
        <p class="credit">Card data and images: Scryfall.</p>
      {/if}
    {:else}
      <p>Loading…</p>
    {/if}
  </div>
</div>

<style>
  .proxybar {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
    margin-top: 0.8rem;
  }
  .proxybar button {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    padding: 0.4rem 0.8rem;
    font: inherit;
    cursor: pointer;
  }
  .overlay {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.75);
    display: flex;
    justify-content: center;
    align-items: flex-start;
    overflow-y: auto;
    z-index: 10;
  }
  .panel {
    position: relative;
    background: #1c1c20;
    margin: 1rem;
    padding: 1rem;
    border-radius: 12px;
    width: 100%;
    max-width: 52rem;
  }
  .close {
    position: absolute;
    top: 0.4rem;
    right: 0.6rem;
    background: none;
    border: none;
    color: var(--muted);
    font-size: 1.8rem;
    cursor: pointer;
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    gap: 1rem;
  }
  .picture {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    align-items: center;
  }
  .picture img {
    width: 250px;
    max-width: 80vw;
    border-radius: 12px;
  }
  .text {
    flex: 1;
    min-width: 15rem;
  }
  h2 {
    font-size: 1.2rem;
    margin: 0 2rem 0.2rem 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  .type {
    color: var(--text-soft);
    margin: 0 0 0.5rem;
  }
  .rules {
    white-space: pre-line;
    line-height: 1.45;
  }
  .pt {
    font-weight: 600;
  }
  h3 {
    margin: 1.2rem 0 0.4rem;
    font-size: 1rem;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.9rem;
  }
  td {
    padding: 0.4rem 0.3rem;
    border-bottom: 1px solid var(--line);
    vertical-align: top;
  }
  tr {
    cursor: pointer;
  }
  tr.active {
    background: var(--surface-2);
  }
  .price {
    text-align: right;
    white-space: nowrap;
  }
  small,
  .credit {
    color: var(--muted);
  }
  .credit {
    font-size: 0.75rem;
    margin-top: 1rem;
  }
  .tag {
    display: inline-block;
    font-size: 0.75rem;
    padding: 0.05rem 0.4rem;
    border-radius: 4px;
    background: #33333a;
    margin-left: 0.3rem;
  }
  .gc {
    background: #5a4512;
  }
  .ban {
    background: #6a2020;
  }
  button {
    background: var(--line);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 6px;
    padding: 0.4rem 0.8rem;
    font: inherit;
    cursor: pointer;
  }
  .error {
    color: var(--danger);
  }
  .lists {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .lists li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem 0.8rem;
    padding: 0.3rem 0;
    border-bottom: 1px solid var(--line);
  }
  .deckname {
    flex: 1 1 8rem;
  }
  .summary {
    margin: 0 0 0.5rem;
    color: var(--text-soft);
  }
  .message {
    background: #24303a;
    border-radius: 6px;
    padding: 0.4rem 0.6rem;
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    align-items: center;
    margin-top: 0.3rem;
    cursor: default;
  }
  .controls label {
    display: flex;
    gap: 0.25rem;
    align-items: center;
  }
  .controls button {
    padding: 0.2rem 0.5rem;
    font-size: 0.8rem;
  }
  select {
    background: var(--line);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 6px;
    padding: 0.2rem 0.3rem;
    font: inherit;
    font-size: 0.8rem;
    max-width: 11rem;
  }
</style>
