<script lang="ts">
  // Lists › Opponents (rounds 36 and 39): each profile as a panel with games together, your record against
  // them, their commanders and a Nemesis badge; New profile at the top. Tap one for its page (OpponentPage):
  // a full screen on the phone, the pane beside the list elsewhere. Your own profile is in Settings.
  // Keys: ↑ ↓ profile, Enter open, N new profile, Esc close.
  import { cn } from "$lib/cardnames.svelte";
  import { onMount, tick, untrack } from "svelte";
  import { t } from "$lib/i18n";
  const top = t.opponents;
  import UserPlus from "@lucide/svelte/icons/user-plus";
  import Skull from "@lucide/svelte/icons/skull";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import { cardImage, games as allGames, profiles, saveProfile, type Game, type Profile } from "$lib/api";
  import { onDataChanged } from "$lib/undo.svelte";
  import { BACK, backable } from "$lib/back";
  import { screen } from "$lib/size.svelte";
  import { scrollBox, tabActive } from "$lib/tabs";
  import { forList, reveal, stepIn } from "$lib/listkeys";
  import ListPanes from "$lib/ListPanes.svelte";
  import OpponentPage from "$lib/OpponentPage.svelte";

  let { shown = true, oncount, onplay }: { shown?: boolean; oncount?: (n: number) => void; onplay?: (uid: string) => void } = $props();
  const active = tabActive();

  let list = $state<Profile[]>([]);
  let played = $state<Game[]>([]);
  let error = $state("");
  let loaded = $state(false);
  let newName = $state("");
  let nameEl: HTMLInputElement | undefined = $state();
  let root: HTMLElement | undefined = $state();

  async function load() {
    try {
      const [p, g] = await Promise.all([profiles(), allGames()]);
      list = p.filter((x) => !x.is_me);
      played = g;
    } catch (e) {
      error = String(e);
    }
    loaded = true;
  }
  onMount(load);
  onMount(() => onDataChanged(load));

  // Nemesis: the opponent who beat you most often (at least twice).
  const nemesis = $derived(list.filter((p) => p.their_wins >= 2).sort((a, b) => b.their_wins - a.their_wins || a.games - b.games)[0]?.id ?? null);
  const sorted = $derived([...list].sort((a, b) => b.games - a.games || a.name.localeCompare(b.name)));
  $effect(() => void (loaded && oncount?.(list.length)));
  const gamesWith = (p: Profile) => played.filter((g) => g.opponents.some((o) => o.profile === p.uid));

  async function add() {
    if (!newName.trim()) return;
    try {
      await saveProfile(null, newName, false);
      newName = "";
      await load();
    } catch (e) {
      error = String(e);
    }
  }
  const faceHue = (s: string) => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);
  const rate = (p: Profile) => (p.games ? Math.round((100 * p.wins) / p.games) : null);

  // The profile open: a full screen on the phone (Back closes it), the pane elsewhere (the first one
  // when none is chosen).
  let openId = $state<number | null>(null);
  const open = $derived(sorted.find((p) => p.id === openId) ?? null);
  const paneProfile = $derived(open ?? (screen.panes ? (sorted[0] ?? null) : null));
  const at = $derived(paneProfile ? sorted.indexOf(paneProfile) : -1);
  const can = (d: 1 | -1) => at + d >= 0 && at + d < sorted.length;
  function step(d: 1 | -1) {
    if (!can(d)) return;
    openId = sorted[at + d].id;
    reveal(`[data-profile="${openId}"]`);
  }
  const full = $derived(!screen.panes && !!open);
  $effect(() => {
    if (full) tick().then(() => scrollBox(root).scrollTo({ top: 0 }));
  });
  $effect(() => {
    if (full && active()) return untrack(() => backable(() => void (openId = null), BACK.screen));
  });

  function keys(e: KeyboardEvent) {
    if (!shown || !active()) return;
    if (e.key === "Escape") {
      if (document.activeElement === nameEl) nameEl?.blur();
      else if (openId != null && !document.querySelector("[role=dialog], .overlay")) openId = null;
      return;
    }
    if (!forList(e)) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const next = stepIn(sorted, open, e.key === "ArrowDown" ? 1 : -1);
      if (next) (openId = next.id), reveal(`[data-profile="${next.id}"]`);
    } else if (e.key.toLowerCase() === "n") {
      e.preventDefault();
      openId = null;
      tick().then(() => nameEl?.focus());
    }
  }
</script>

<svelte:window onkeydown={keys} />

{#snippet page(p: Profile, isFull: boolean)}
  <OpponentPage
    profile={p}
    nemesis={p.id === nemesis}
    games={gamesWith(p)}
    full={isFull}
    onback={() => (openId = null)}
    onchanged={load}
    {onplay}
    {can}
    {step}
  />
{/snippet}

{#snippet pane()}
  {#if paneProfile}
    {@render page(paneProfile, false)}
  {:else}
    <p class="muted empty-pane">{top.addPeople}</p>
  {/if}
{/snippet}

{#snippet body()}
  <form class="new glass" onsubmit={(e) => (e.preventDefault(), add())}>
    <UserPlus size={18} />
    <input bind:this={nameEl} bind:value={newName} placeholder={top.newProfile} autocapitalize="words" />
    <button class="primary" type="submit" disabled={!newName.trim()}>{top.add}</button>
  </form>
  {#if error}<p class="error">{error}</p>{/if}
  {#if sorted.length === 0}
    <p class="lnote">{top.none}</p>
  {/if}
  <div class="grid" class:two={screen.size === "pc"}>
    {#each sorted as p (p.id)}
      {@const r = rate(p)}
      {@const arts = p.commanders.flatMap((c) => c.commanders).filter((x) => x.scryfall_id).slice(0, 5)}
      <button class="lpanel card" class:sel={screen.panes && paneProfile?.id === p.id} data-profile={p.id} onclick={() => (openId = p.id)}>
        <span class="lhead">
          <span class="face" style:background="hsl({faceHue(p.name)}, 45%, 45%)">{p.name.charAt(0).toUpperCase()}</span>
          <span class="ltt">
            <b>{p.name} {#if p.id === nemesis}<span class="badge"><Skull size={11} /> {top.nemesis}</span>{/if}</b>
            <small>{p.games ? top.together(p.games, p.wins, p.losses) : top.noGame}</small>
          </span>
          <ChevronRight size={18} class="chev" />
        </span>
        <span class="foot">
          <span class="arts">
            {#each arts as x (x.oracle_id)}<img loading="lazy" decoding="async" src={cardImage(x.scryfall_id!, "art_crop")} alt={cn(x.name, x.oracle_id)} />{:else}<small class="muted">{top.noCommander}</small>{/each}
          </span>
          {#if r != null}<span class="rate" class:good={r >= 50}>{top.winRate(r)}</span>{/if}
        </span>
      </button>
    {/each}
  </div>
  {#if sorted.length}<p class="lnote foot-note">{top.ownInSettings}</p>{/if}
{/snippet}

<div bind:this={root}>
  {#if full && open}
    {@render page(open, true)}
  {:else}
    <ListPanes list={body} {pane} />
  {/if}
</div>

<style>
  .new {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 6px 6px 14px;
    border-radius: var(--r-pill);
    color: var(--muted);
  }
  .new input {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    color: var(--text);
    font: inherit;
    font-size: 16px;
    outline: none;
  }
  .new button {
    padding: 7px 16px;
  }
  .grid.two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0 12px;
  }
  .card {
    display: block;
    width: 100%;
    text-align: left;
    color: var(--text);
    font: inherit;
  }
  .card.sel {
    box-shadow: inset 0 0 0 2px var(--a1);
    border-color: transparent;
  }
  .face {
    width: 46px;
    height: 46px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: #fff;
    font-size: 19px;
    font-weight: 700;
    flex: none;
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
  .card :global(.chev) {
    color: var(--muted);
    flex: none;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 10px;
  }
  .arts {
    flex: 1;
    display: flex;
    min-width: 0;
  }
  .arts img {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    object-fit: cover;
    border: 2px solid var(--bg2);
    margin-left: -8px;
  }
  .arts img:first-child {
    margin-left: 0;
  }
  .rate {
    font-size: 13px;
    color: var(--danger);
  }
  .rate.good {
    color: var(--win);
  }
  .error {
    color: var(--danger);
  }
  .foot-note {
    margin-bottom: 24px;
  }
  .empty-pane {
    padding: 24px;
    text-align: center;
  }
</style>
