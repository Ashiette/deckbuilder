<script lang="ts">
  // "Ready to play?": before a game, the deck's cards that are not physically in it, and where each
  // one is: another deck, a box, nowhere (missing). Proxies count as in the deck. One tap brings a
  // card in; boxes can be emptied in one go.
  import { cn } from "$lib/cardnames.svelte";
  import { onMount } from "svelte";
  import { t } from "$lib/i18n";
  const tg = t.gather;
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import Sheet from "$lib/Sheet.svelte";
  import {
    addMissingToProxies,
    addMissingToWishlist,
    bringHere,
    cardImage,
    deckView,
    proxyLang,
    pullFromBoxes,
    type DeckView,
    type SlotView,
  } from "$lib/api";

  let { deckId, onclose, onchange }: { deckId: number; onclose: () => void; onchange?: () => void } = $props();

  let deck = $state<DeckView | null>(null);
  let busy = $state(false);
  let message = $state("");
  let error = $state("");

  async function load() {
    try {
      deck = await deckView(deckId);
    } catch (e) {
      error = String(e);
    }
  }
  onMount(load);

  const inPlay = $derived((deck?.slots ?? []).filter((s) => s.board !== "maybe"));
  const lacking = (s: SlotView) => Math.max(0, s.qty - s.here - s.proxies);
  const otherDeck = $derived(inPlay.filter((s) => s.status === "other_deck"));
  const inBox = $derived(inPlay.filter((s) => s.status === "in_box"));
  const missing = $derived(inPlay.filter((s) => s.status === "missing"));
  const total = $derived(inPlay.reduce((n, s) => n + s.qty, 0));
  const ready = $derived(inPlay.reduce((n, s) => n + Math.min(s.qty, s.here + s.proxies), 0));
  const n = (list: SlotView[]) => list.reduce((k, s) => k + lacking(s), 0);

  async function run(what: () => Promise<string>) {
    busy = true;
    message = "";
    try {
      message = await what();
      await load();
      onchange?.();
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }
  const bring = (s: SlotView, from: { location_id: number; name: string }) =>
    run(async () => {
      await bringHere(deckId, s.oracle_id, from.location_id);
      return tg.movedFrom(cn(s.name, s.oracle_id), from.name);
    });
  const pullAll = () =>
    run(async () => {
      const r = await pullFromBoxes(deckId);
      return tg.pulled(r.moved);
    });
  const toProxies = () =>
    run(async () => tg.addedProxies(await addMissingToProxies(deckId, proxyLang())));
  const toWishlist = () => run(async () => tg.addedWishlist(await addMissingToWishlist(deckId)));
</script>

<Sheet label={tg.ready} {onclose} width={560}>
  <h3 class="title">{tg.ready}</h3>
  {#if error}
    <p class="error">{error}</p>
  {:else if !deck}
    <p class="muted">{t.common.loading}</p>
  {:else}
    <div class="score glass" class:ok={ready === total}>
      {#if ready === total}
        <CircleCheck size={26} />
        <span><strong>{tg.allIn(deck.name)}</strong><small class="muted">{tg.proxiesIncluded(total)}</small></span>
      {:else}
        <span class="big">{ready}<small>/{total}</small></span>
        <span><strong>{tg.notInDeck(total - ready)}</strong><small class="muted">{tg.proxiesCount}</small></span>
      {/if}
    </div>
    {#if message}<p class="message">{message}</p>{/if}

    {#if otherDeck.length}
      <h4>{tg.inOtherDeck} <span class="count">{n(otherDeck)}</span></h4>
      {#each otherDeck as s (s.slot_id)}
        {@const from = s.elsewhere.find((e) => e.kind === "deck")}
        <div class="row">
          <img src={cardImage(s.scryfall_id, "art_crop")} alt="" loading="lazy" />
          <span class="name"><span>{cn(s.name, s.oracle_id)}{lacking(s) > 1 ? ` ×${lacking(s)}` : ""}</span><small class="where deck">{tg.inPlaces(s.elsewhere.filter((e) => e.kind === "deck").map((e) => e.name).join(", "))}</small></span>
          {#if from}<button class="pill" disabled={busy} onclick={() => bring(s, from)}>{tg.takeIt}</button>{/if}
        </div>
      {/each}
    {/if}

    {#if inBox.length}
      <h4>
        {tg.inABox} <span class="count">{n(inBox)}</span>
        <button class="pill right" disabled={busy} onclick={pullAll}>{tg.pullAll}</button>
      </h4>
      {#each inBox as s (s.slot_id)}
        {@const from = s.elsewhere.find((e) => e.kind === "box")}
        <div class="row">
          <img src={cardImage(s.scryfall_id, "art_crop")} alt="" loading="lazy" />
          <span class="name"><span>{cn(s.name, s.oracle_id)}{lacking(s) > 1 ? ` ×${lacking(s)}` : ""}</span><small class="where">{tg.inPlaces(s.elsewhere.filter((e) => e.kind === "box").map((e) => e.name).join(", "))}</small></span>
          {#if from}<button class="pill" disabled={busy} onclick={() => bring(s, from)}>{tg.pull}</button>{/if}
        </div>
      {/each}
    {/if}

    {#if missing.length}
      <h4>{tg.notOwned} <span class="count">{n(missing)}</span></h4>
      {#each missing as s (s.slot_id)}
        <div class="row">
          <img src={cardImage(s.scryfall_id, "art_crop")} alt="" loading="lazy" />
          <span class="name"><span>{cn(s.name, s.oracle_id)}{lacking(s) > 1 ? ` ×${lacking(s)}` : ""}</span><small class="where bad">{tg.nowhere}</small></span>
        </div>
      {/each}
      <div class="acts">
        <button class="pill" disabled={busy} onclick={toProxies}>{tg.allProxies}</button>
        <button class="pill" disabled={busy} onclick={toWishlist}>{tg.allWishlist}</button>
      </div>
    {/if}
  {/if}
</Sheet>

<style>
  .title {
    margin: 4px 0 12px;
    font-size: 20px;
  }
  .score {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 16px;
    border-radius: calc(16px * var(--rp));
  }
  .score.ok {
    color: var(--good);
  }
  .score span:last-child {
    display: flex;
    flex-direction: column;
    color: var(--text);
  }
  .big {
    font-size: 30px;
    font-weight: 700;
  }
  .big small {
    font-size: 16px;
    color: var(--muted);
  }
  .message {
    margin: 10px 0 0;
    color: var(--a1);
  }
  h4 {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 18px 0 6px;
    font-size: 16px;
  }
  .count {
    color: var(--muted);
    font-weight: 400;
  }
  .right {
    margin-left: auto;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 0;
    border-bottom: 1px solid var(--edge);
  }
  .row img {
    width: 54px;
    height: 40px;
    object-fit: cover;
    border-radius: calc(8px * var(--rs));
    flex: none;
  }
  .name {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .name > span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .where {
    font-size: 12px;
    color: #6fb2ff;
  }
  .where.deck {
    color: var(--warn);
  }
  .where.bad {
    color: var(--danger);
  }
  .pill {
    cursor: pointer;
    flex: none;
  }
  .acts {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
  .error {
    color: var(--danger);
  }
</style>
