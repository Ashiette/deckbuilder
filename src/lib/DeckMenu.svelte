<script lang="ts">
  // A deck's long-press menu (Decks tab, Home; right click on the PC): open it straight on a sub-tab,
  // or log a game with it.
  import Sheet from "$lib/Sheet.svelte";
  import { t } from "$lib/i18n";
  const td = t.decks;
  import BarChart3 from "@lucide/svelte/icons/chart-column";
  import Layers from "@lucide/svelte/icons/layers";
  import Gamepad from "@lucide/svelte/icons/gamepad-2";
  import Hammer from "@lucide/svelte/icons/hammer";
  import Radar from "@lucide/svelte/icons/radar";
  import { openRecon } from "$lib/recon.svelte";
  import Trophy from "@lucide/svelte/icons/trophy";
  import Info from "@lucide/svelte/icons/info";
  import ListChecks from "@lucide/svelte/icons/list-checks";
  import Trash from "@lucide/svelte/icons/trash-2";
  import { cardImage, type HomeDeck } from "$lib/api";
  import { relativeDay } from "$lib/when";

  let {
    deck,
    onopen,
    onclose,
    onlogged,
    onselect,
    ondelete,
  }: {
    deck: HomeDeck;
    /** Open the deck on this sub-tab (cards, stats, info, play, build). */
    onopen: (sub: string) => void;
    onclose: () => void;
    /** A game was logged with it. */
    onlogged?: () => void;
    /** Start choosing several decks, this one first (Decks tab only). */
    onselect?: () => void;
    /** Ask to delete it (Decks tab only). */
    ondelete?: () => void;
  } = $props();
  let logging = $state(false);

  function recordLine(d: HomeDeck): string {
    const r = d.record;
    if (!r.games) return td.noGame;
    const rate = Math.round((100 * r.wins) / r.games);
    return td.record(r.wins, r.losses, rate, relativeDay(r.last_played ?? 0));
  }
</script>

{#if logging}
  {#await import("$lib/LogGame.svelte") then { default: LogGame }}<LogGame deck={deck.id} onclose={(saved) => (saved && onlogged?.(), onclose())} />{/await}
{:else}
  <Sheet label={deck.name} {onclose}>
    <div class="held">
      {#if deck.commanders[0]}<img src={cardImage(deck.commanders[0].scryfall_id, "art_crop")} alt="" />{/if}
      <span><strong>{deck.name}</strong><small class="muted">{deck.planned ? td.plannedDeck : recordLine(deck)}</small></span>
    </div>
    <div class="menu">
      <button onclick={() => onopen("cards")}><Layers size={19} /> {td.cards}</button>
      <button onclick={() => onopen("stats")}><BarChart3 size={19} /> {td.stats}</button>
      <button onclick={() => onopen("info")}><Info size={19} /> {td.infoNotes}</button>
      <button onclick={() => onopen("play")}><Gamepad size={19} /> {td.playmat}</button>
      <button onclick={() => onopen("build")}><Hammer size={19} /> {td.buildSuggestions}</button>
      <button onclick={() => (onclose(), openRecon(deck.id))}><Radar size={19} /> {t.recon.open}</button>
      {#if !deck.planned}<button onclick={() => (logging = true)}><Trophy size={19} /> {td.logWith}</button>{/if}
      {#if onselect}<button onclick={onselect}><ListChecks size={19} /> {td.selectSeveral}</button>{/if}
      {#if ondelete}<button class="danger" onclick={ondelete}><Trash size={19} /> {td.deleteDots}</button>{/if}
    </div>
  </Sheet>
{/if}

<style>
  .menu .danger {
    color: var(--danger);
  }
  .held {
    display: flex;
    gap: 12px;
    align-items: center;
    margin: 4px 0 10px;
  }
  .held img {
    width: 72px;
    height: 52px;
    object-fit: cover;
    border-radius: calc(10px * var(--rs));
  }
  .held span {
    display: flex;
    flex-direction: column;
  }
  .menu {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
    padding: 12px 14px;
    border-radius: calc(14px * var(--rp));
  }
</style>
