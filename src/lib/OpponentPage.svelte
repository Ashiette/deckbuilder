<script lang="ts">
  // One opponent's page (Lists › Opponents, round 39): a full screen on the phone (‹ back), the pane beside
  // the list elsewhere. Record against them, their commanders (saved by hand first, then those played in
  // logged games; + Commander, ×), your games together, rename, delete, Play a game with them.
  // Swipe it sideways for the next or previous profile; on the phone's full screen a swipe to the right
  // goes back to the list instead (like a deck's card pane).
  import { cn } from "$lib/cardnames.svelte";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import { locale, t } from "$lib/i18n";
  const top = t.opponents;
  import Pencil from "@lucide/svelte/icons/pencil";
  import Trash from "@lucide/svelte/icons/trash-2";
  import Skull from "@lucide/svelte/icons/skull";
  import Swords from "@lucide/svelte/icons/swords";
  import X from "@lucide/svelte/icons/x";
  import Plus from "@lucide/svelte/icons/plus";
  import { cardImage, deleteProfile, saveProfile, setProfileCommanders, type CommanderRef, type Game, type Profile } from "$lib/api";
  import { cardSwipe } from "$lib/cardswipe";
  import CommanderSearch from "$lib/CommanderSearch.svelte";

  let {
    profile: p,
    nemesis,
    games,
    full,
    onback,
    onchanged,
    onplay,
    can,
    step,
  }: {
    profile: Profile;
    nemesis: boolean;
    games: Game[];
    full: boolean;
    onback?: () => void;
    onchanged: () => void;
    onplay?: (uid: string) => void;
    can: (dir: 1 | -1) => boolean;
    step: (dir: 1 | -1) => void;
  } = $props();

  let error = $state("");
  let editing = $state(false);
  let editName = $state("");
  let confirmDelete = $state(false);
  // Adding a commander: the search is open; a first pick can get a partner.
  let adding = $state(false);
  let pending = $state<CommanderRef | null>(null);
  $effect(() => {
    void p.id;
    editing = confirmDelete = adding = false;
    pending = null;
    error = "";
  });

  const faceHue = (s: string) => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);

  async function run(what: () => Promise<unknown>) {
    try {
      await what();
      error = "";
      onchanged();
    } catch (e) {
      error = String(e);
    }
  }
  const savedIds = () => p.commanders.filter((c) => c.saved).map((c) => c.commanders.map((x) => x.oracle_id));
  const saveList = (list: string[][], hidden = p.hidden_commanders) => run(() => setProfileCommanders(p.id, list, hidden));
  function pick(c: CommanderRef) {
    if (pending) {
      saveList([...savedIds(), [pending.oracle_id, c.oracle_id]]);
      pending = null;
      adding = false;
    } else pending = c;
  }
  function finishOne() {
    if (pending) saveList([...savedIds(), [pending.oracle_id]]);
    pending = null;
    adding = false;
  }
  const sorted2 = (ids: string[]) => [...ids].sort().join();
  // × on a saved one forgets it; × on one from logged games hides it (the games stay as they are).
  const forget = (ids: string[], played: boolean) =>
    saveList(
      savedIds().filter((s) => sorted2(s) !== sorted2(ids)),
      played ? [...p.hidden_commanders, [...ids].sort()] : p.hidden_commanders,
    );
  const rename = () => run(() => saveProfile(p.id, editName, false)).then(() => (editing = false));
  const remove = () => run(() => deleteProfile(p.id)).then(() => onback?.());

  const others = $derived(Math.max(0, p.games - p.wins - p.their_wins));
  const last = $derived(games[0]?.played_at ?? null);
  function ago(t: number) {
    const days = Math.floor((Date.now() / 1000 - t) / 86400);
    if (days < 1) return top.today;
    if (days < 2) return top.yesterday;
    if (days < 7) return top.daysAgo(days);
    return new Date(t * 1000).toLocaleDateString(locale, { day: "numeric", month: "short" });
  }
  const theirs = (g: Game) => g.opponents.find((o) => o.profile === p.uid);
  const short = (c: CommanderRef[]) => c.map((x) => cn(x.name, x.oracle_id).split(",")[0]).join(" + ");
</script>

<div class="op" class:full data-noswipe={full ? "" : undefined} use:cardSwipe={{ vertical: false, horizontal: true, can: (d) => (full && d === -1) || can(d), step: (d) => (full && d === -1 ? onback?.() : step(d)) }}>
  {#if full}
    <div class="bar">
      <button class="round" onclick={onback} aria-label={top.back}><ChevronLeft size={20} /></button>
      <b>{top.title}</b>
      {#if confirmDelete}
        <button class="pill danger" onclick={remove}>{top.deleteName(p.name)}</button>
        <button class="pill" onclick={() => (confirmDelete = false)}>{top.keep}</button>
      {:else}
        <button class="round" onclick={() => (confirmDelete = true)} aria-label={top.deleteName(p.name)}><Trash size={18} /></button>
      {/if}
    </div>
  {/if}
  <div class="body" class:lpanel={full}>
    <div class="lhead">
      <span class="face" style:background="hsl({faceHue(p.name)}, 45%, 45%)">{p.name.charAt(0).toUpperCase()}</span>
      {#if editing}
        <form class="edit" onsubmit={(e) => (e.preventDefault(), rename())}>
          <!-- svelte-ignore a11y_autofocus -->
          <input bind:value={editName} autofocus />
          <button class="primary" type="submit" disabled={!editName.trim()}>{t.common.save}</button>
          <button type="button" class="pill" onclick={() => (editing = false)}>{t.common.cancel}</button>
        </form>
      {:else}
        <span class="ltt">
          <b class="name">{p.name} {#if nemesis}<span class="badge"><Skull size={11} /> {top.nemesis}</span>{/if}</b>
          <small>{p.games ? top.gamesTogether(p.games) : top.noGame}{last ? top.last(ago(last)) : ""}</small>
        </span>
        <button class="lrb" onclick={() => ((editing = true), (editName = p.name))} aria-label={top.rename}><Pencil size={15} /></button>
      {/if}
    </div>
    {#if error}<p class="error">{error}</p>{/if}

    {#if p.games}
      <div class="stats">
        <span><small>{top.youWon}</small><b>{p.wins}</b></span>
        <span><small>{top.theyWon}</small><b>{p.their_wins}</b></span>
        <span><small>{top.others}</small><b>{others}</b></span>
      </div>
    {/if}

    <div class="h">
      <span>{top.theirCommanders}</span>
      {#if !adding}<button class="link" onclick={() => ((adding = true), (pending = null))}><Plus size={14} /> {top.commander}</button>{/if}
    </div>
    {#if adding}
      <div class="adder">
        {#if pending}
          <p class="muted note">{pending.name} : <button class="link" onclick={finishOne}>{top.saveAlone}</button>{top.orPartner}</p>
        {/if}
        <CommanderSearch onpick={pick} />
        <button class="pill" onclick={() => ((adding = false), (pending = null))}>{t.common.cancel}</button>
      </div>
    {/if}
    {#each p.commanders as c (c.commanders.map((x) => x.oracle_id).join())}
      {@const ids = c.commanders.map((x) => x.oracle_id)}
      <div class="lrow">
        <span class="arts">
          {#each c.commanders as x (x.oracle_id)}{#if x.scryfall_id}<img class="lth" src={cardImage(x.scryfall_id, "art_crop")} alt="" />{/if}{/each}
        </span>
        <span class="lt">
          <span>{c.commanders.map((x) => cn(x.name, x.oracle_id)).join(" + ")}</span>
          <small>{[c.games ? top.nGames(c.games) : "", c.saved ? top.saved : ""].filter(Boolean).join(" · ")}</small>
        </span>
        {#if !c.saved}<button class="link" onclick={() => saveList([...savedIds(), ids])}>{top.keep}</button>{/if}
        <button class="x" onclick={() => forget(ids, c.games > 0)} aria-label={top.removeName(c.commanders.map((x) => cn(x.name, x.oracle_id)).join(" + "))}><X size={15} /></button>
      </div>
    {:else}
      {#if !adding}<p class="muted note">{top.noneYet}</p>{/if}
    {/each}
    {#if p.hidden_commanders.length}
      <button class="link unhide" onclick={() => saveList(savedIds(), [])}>{top.hidden(p.hidden_commanders.length)}</button>
    {/if}

    {#if games.length}
      <div class="h"><span>{top.gamesTitle}</span></div>
      {#each games as g (g.id)}
        {@const o = theirs(g)}
        <div class="lrow">
          {#if g.commanders[0]?.scryfall_id}<img class="lth" src={cardImage(g.commanders[0].scryfall_id, "art_crop")} alt="" />{/if}
          <span class="lt">
            <span>{g.deck_name}{o?.commanders.length ? top.vs(short(o.commanders)) : ""}</span>
            <small>{ago(g.played_at)} · {top.players(g.players)}{o?.winner ? (g.result === "win" ? top.wonTogether : top.won(p.name)) : ""}</small>
          </span>
          <span class="res {g.result}">{t.when.result[g.result]}</span>
        </div>
      {/each}
    {/if}

    {#if !full}
      <div class="acts">
        {#if onplay}<button class="primary" onclick={() => onplay(p.uid)}><Swords size={16} /> {top.playWith(p.name)}</button>{/if}
        {#if confirmDelete}
          <button class="pill danger" onclick={remove}>{top.deleteName(p.name)}</button>
          <button class="pill" onclick={() => (confirmDelete = false)}>{top.keep}</button>
        {:else}
          <button class="pill danger" onclick={() => (confirmDelete = true)}><Trash size={15} /> {top.delete}</button>
        {/if}
      </div>
      <p class="muted note">{top.deleteNote}</p>
    {/if}
  </div>
  {#if full && onplay}
    <button class="primary play" onclick={() => onplay(p.uid)}><Swords size={17} /> {top.playWith(p.name)}</button>
  {/if}
</div>

<style>
  .op {
    position: relative;
  }
  .op:not(.full) .body {
    padding: 18px;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 4px;
  }
  .bar b {
    flex: 1;
    font-size: 17px;
    font-weight: 500;
  }
  .full .body {
    padding: 16px;
  }
  .face {
    width: 58px;
    height: 58px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: #fff;
    font-size: 24px;
    font-weight: 700;
    flex: none;
  }
  .name {
    font-size: 22px !important;
  }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    vertical-align: middle;
    font-size: 11.5px;
    font-weight: 700;
    padding: 2px 9px;
    border-radius: var(--r-pill);
    background: color-mix(in srgb, var(--danger) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--danger) 50%, transparent);
    color: color-mix(in srgb, var(--danger) 65%, var(--text));
  }
  .edit {
    flex: 1;
    display: flex;
    gap: 6px;
    min-width: 0;
  }
  .edit input {
    flex: 1;
    min-width: 0;
  }
  .stats {
    display: flex;
    justify-content: space-around;
    margin: 14px 0 4px;
    padding: 10px;
    border: 1px solid var(--edge);
    border-radius: calc(16px * var(--rp));
  }
  .stats span {
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .stats small {
    color: var(--muted);
    font-size: 12px;
  }
  .stats b {
    font-size: 22px;
    font-weight: 400;
  }
  .h {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin: 16px 0 8px;
    font-size: 16px;
  }
  .h + .lrow {
    border-top-color: transparent;
  }
  .link {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    background: none;
    border: none;
    padding: 0;
    color: var(--a1);
    font-size: 13px;
  }
  .arts {
    display: flex;
    flex: none;
  }
  .arts img + img {
    margin-left: -24px;
  }
  .x {
    background: none;
    border: none;
    color: var(--muted);
    padding: 4px;
  }
  .unhide {
    margin-top: 8px;
  }
  .adder {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-bottom: 8px;
  }
  .res {
    font-size: 14px;
    flex: none;
  }
  .res.win {
    color: var(--win);
  }
  .res.loss {
    color: var(--danger);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 18px;
  }
  .acts button,
  .bar .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 9px 14px;
    font-size: 14px;
  }
  .danger {
    color: var(--danger);
  }
  .note {
    font-size: 12.5px;
  }
  .error {
    color: var(--danger);
  }
  .play {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    width: 100%;
    min-height: 48px;
    margin-top: 12px;
    font-size: 15px;
    border-radius: var(--r-pill);
  }
</style>
