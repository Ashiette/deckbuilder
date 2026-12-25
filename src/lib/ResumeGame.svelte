<script lang="ts">
  // On opening the app with a game still going (round 36): Continue / End and log it /
  // Throw it away (asks first) / Later (Home then shows "Game in progress").
  import Swords from "@lucide/svelte/icons/swords";
  import { locale, t } from "$lib/i18n";
  const tp = t.play;
  import { onMount } from "svelte";
  import { backable } from "$lib/back";
  import { portal } from "$lib/portal";
  import { SEAT_HUES } from "$lib/seats";
  import { facingRows, type Table } from "$lib/table";

  let {
    table,
    savedAt,
    oncontinue,
    onend,
    ondiscard,
    onlater,
  }: { table: Table; savedAt: number; oncontinue: () => void; onend: () => void; ondiscard: () => void; onlater: () => void } = $props();

  // Back gesture: "Later" (the game is kept).
  onMount(() => backable(() => onlater()));
  let ask = $state(false);
  const started = $derived(new Date(table.startedAt).toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" }));
  const ago = $derived.by(() => {
    const min = Math.round((Date.now() / 1000 - savedAt) / 60);
    if (min < 1) return tp.justNow;
    if (min < 60) return tp.minAgo(min);
    const h = Math.round(min / 60);
    return h < 24 ? tp.hAgo(h) : tp.daysAgo(Math.round(h / 24));
  });
  const rows = $derived(facingRows(table.seats.length));
</script>

<div class="layer" use:portal>
  <div class="card glass" role="dialog" aria-modal="true" aria-label={tp.stillGoing}>
    <h2><Swords size={24} /> {tp.stillGoing}</h2>
    <p class="muted">{tp.startedAt(started, table.turn, ago)}</p>
    <div class="mini">
      {#each [rows.top, rows.bottom] as row, r (r)}
        <div class="mrow">
          {#each row as i (i)}
            <span class="mseat" style:--h={SEAT_HUES[i]}><small>{table.seats[i].name}</small><b>{table.players[i].life}</b></span>
          {/each}
        </div>
      {/each}
    </div>
    <button class="primary big" onclick={oncontinue}>{tp.continue}</button>
    {#if ask}
      <p class="ask">{tp.throwAsk}</p>
      <div class="two">
        <button onclick={() => (ask = false)}>{tp.keepIt}</button>
        <button class="danger" onclick={ondiscard}>{tp.throwAway}</button>
      </div>
    {:else}
      <div class="two">
        <button onclick={onend}>{tp.endLog}</button>
        <button class="danger" onclick={() => (ask = true)}>{tp.throwAway}</button>
      </div>
    {/if}
    <button class="later" onclick={onlater}>{tp.later}</button>
    <p class="muted small">{tp.laterNote}</p>
  </div>
</div>

<style>
  .layer {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgba(0, 0, 0, 0.6);
    display: grid;
    place-items: center;
    padding: 18px;
  }
  .card {
    width: min(420px, 100%);
    padding: 22px;
    border-radius: calc(26px * var(--rp));
    background: linear-gradient(180deg, var(--bg2), var(--bg));
    text-align: center;
  }
  h2 {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    margin: 0;
    font-size: 22px;
  }
  h2 :global(svg) {
    color: var(--a1);
  }
  .mini {
    display: grid;
    gap: 8px;
    padding: 8px;
    margin: 16px 0;
    border-radius: calc(16px * var(--rp));
    background: #07080d;
  }
  .mrow {
    display: flex;
    gap: 8px;
  }
  .mseat {
    flex: 1;
    display: flex;
    flex-direction: column;
    padding: 6px;
    border-radius: calc(10px * var(--rs));
    border: 1.5px solid hsl(var(--h), 60%, 55%);
    background: hsla(var(--h), 55%, 25%, 0.8);
    color: #fff;
  }
  .mseat small {
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .mseat b {
    font-size: 26px;
  }
  .big {
    width: 100%;
    padding: 15px 0;
    border-radius: var(--r-pill);
    font-size: 17px;
    font-weight: 600;
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    margin-top: 10px;
  }
  .two button {
    padding: 12px 0;
    border-radius: var(--r-pill);
  }
  .danger {
    color: var(--danger);
    border-color: var(--danger);
  }
  .later {
    margin-top: 12px;
    background: none;
    border: none;
    color: var(--a1);
    font-weight: 600;
  }
  .small {
    font-size: 13px;
    margin: 4px 0 0;
  }
  .ask {
    margin: 12px 0 0;
  }
</style>
