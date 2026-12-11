<script lang="ts">
  // Lists › Opponents (round 36): each profile with games together, your record against them and a
  // Nemesis badge; New profile; rename or delete. Their commanders: saved by hand (+ Commander, ×) and
  // those played in logged games; Play a game offers them when the profile is picked.
  // Your own profile is in Settings.
  import { onDataChanged } from "$lib/undo.svelte";
  import { onMount } from "svelte";
  import UserPlus from "@lucide/svelte/icons/user-plus";
  import { cardImage, deleteProfile, profiles, saveProfile, setProfileCommanders, type CommanderRef, type Profile } from "$lib/api";
  import CommanderSearch from "$lib/CommanderSearch.svelte";

  // Adding a commander to a profile: the search is open for that profile; a first pick can get a partner.
  let adding = $state<number | null>(null);
  let pending = $state<CommanderRef | null>(null);
  const savedIds = (p: Profile) => p.commanders.filter((c) => c.saved).map((c) => c.commanders.map((x) => x.oracle_id));
  async function saveList(p: Profile, list: string[][], hidden = p.hidden_commanders) {
    try {
      await setProfileCommanders(p.id, list, hidden);
      await load();
    } catch (e) {
      error = String(e);
    }
  }
  function pick(p: Profile, c: CommanderRef) {
    if (pending) {
      saveList(p, [...savedIds(p), [pending.oracle_id, c.oracle_id]]);
      pending = null;
      adding = null;
    } else pending = c;
  }
  function finishOne(p: Profile) {
    if (pending) saveList(p, [...savedIds(p), [pending.oracle_id]]);
    pending = null;
    adding = null;
  }
  // A commander played in games but not saved: saving it keeps it listed first.
  const keepIt = (p: Profile, ids: string[]) => saveList(p, [...savedIds(p), ids]);
  // × on a saved one forgets it; × on one from logged games hides it (the games stay as they are).
  const sorted2 = (ids: string[]) => [...ids].sort();
  const forget = (p: Profile, ids: string[], played: boolean) =>
    saveList(
      p,
      savedIds(p).filter((s) => sorted2(s).join() !== sorted2(ids).join()),
      played ? [...p.hidden_commanders, sorted2(ids)] : p.hidden_commanders,
    );

  let list = $state<Profile[]>([]);
  let error = $state("");
  let newName = $state("");
  let editing = $state<number | null>(null);
  let editName = $state("");
  let confirmDelete = $state<number | null>(null);

  async function load() {
    try {
      list = (await profiles()).filter((p) => !p.is_me);
    } catch (e) {
      error = String(e);
    }
  }
  onMount(load);

  // Nemesis: the opponent who beat you most often (at least twice).
  const nemesis = $derived(list.filter((p) => p.their_wins >= 2).sort((a, b) => b.their_wins - a.their_wins || a.games - b.games)[0]?.id ?? null);
  const sorted = $derived([...list].sort((a, b) => b.games - a.games || a.name.localeCompare(b.name)));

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
  async function rename(p: Profile) {
    try {
      await saveProfile(p.id, editName, false);
      editing = null;
      await load();
    } catch (e) {
      error = String(e);
    }
  }
  async function remove(id: number) {
    await deleteProfile(id).catch((e) => (error = String(e)));
    confirmDelete = null;
    await load();
  }
  const faceHue = (s: string) => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);
  // Undo changed the data: show it again.
  onMount(() => onDataChanged(load));
</script>

<div class="opponents">
  <form class="new glass" onsubmit={(e) => (e.preventDefault(), add())}>
    <input bind:value={newName} placeholder="New profile: a name" autocapitalize="words" />
    <button class="primary" type="submit" disabled={!newName.trim()}><UserPlus size={18} /> Add</button>
  </form>
  {#if error}<p class="error">{error}</p>{/if}

  {#if sorted.length === 0}
    <p class="muted">No opponents yet. Add the people you play with, here or while logging a game.</p>
  {/if}
  <ul>
    {#each sorted as p (p.id)}
      <li class="glass" class:nemesis={p.id === nemesis}>
        <span class="face" style:background="hsl({faceHue(p.name)}, 45%, 45%)">{p.name.charAt(0).toUpperCase()}</span>
        {#if editing === p.id}
          <form class="edit" onsubmit={(e) => (e.preventDefault(), rename(p))}>
            <input bind:value={editName} />
            <button type="submit" class="primary">Save</button>
            <button type="button" onclick={() => (editing = null)}>Cancel</button>
          </form>
        {:else}
          <span class="text">
            <strong>{p.name} {#if p.id === nemesis}<span class="badge">Nemesis</span>{/if}</strong>
            <small class="muted">
              {#if p.games}
                {p.games} game{p.games === 1 ? "" : "s"} together · you {p.wins}–{p.losses}{#if p.their_wins} · they won {p.their_wins}{/if}
              {:else}
                No game together yet
              {/if}
            </small>
          </span>
          {#if confirmDelete === p.id}
            <button class="danger" onclick={() => remove(p.id)}>Delete</button>
            <button onclick={() => (confirmDelete = null)}>Keep</button>
          {:else}
            <button class="small" onclick={() => ((editing = p.id), (editName = p.name))}>Rename</button>
            <button class="small" onclick={() => (confirmDelete = p.id)} aria-label="Delete {p.name}">×</button>
          {/if}
        {/if}
        <div class="cmds">
          {#each p.commanders as c (c.commanders.map((x) => x.oracle_id).join())}
            {@const ids = c.commanders.map((x) => x.oracle_id)}
            <span class="cmd" class:saved={c.saved} title={c.commanders.map((x) => x.name).join(" + ")}>
              {#each c.commanders as x (x.oracle_id)}{#if x.scryfall_id}<img src={cardImage(x.scryfall_id, "art_crop")} alt="" />{/if}{/each}
              <span class="cmd-name">{c.commanders.map((x) => x.name.split(",")[0]).join(" + ")}</span>
              {#if c.games}<small class="muted">{c.games}×</small>{/if}
              {#if !c.saved}
                <button class="x" onclick={() => keepIt(p, ids)} title="Keep it on the list" aria-label="Keep">+</button>
              {/if}
              <button class="x" onclick={() => forget(p, ids, c.games > 0)} aria-label="Remove {c.commanders.map((x) => x.name).join(' + ')}">×</button>
            </span>
          {/each}
          {#if adding !== p.id}
            <button class="cmd add" onclick={() => ((adding = p.id), (pending = null))}>+ Commander</button>
          {/if}
          {#if p.hidden_commanders.length}
            <button class="linkish unhide" onclick={() => saveList(p, savedIds(p), [])}>
              {p.hidden_commanders.length} hidden · show again
            </button>
          {/if}
        </div>
        {#if adding === p.id}
          <div class="adder">
            {#if pending}
              <p class="muted small-note">
                {pending.name}: <button class="linkish" onclick={() => finishOne(p)}>save it alone</button>, or pick its partner below.
              </p>
            {/if}
            <CommanderSearch onpick={(c) => pick(p, c)} />
            <button class="small" onclick={() => ((adding = null), (pending = null))}>Cancel</button>
          </div>
        {/if}
      </li>
    {/each}
  </ul>
  {#if sorted.length}<p class="hint muted">Deleting a profile keeps the games: they show the name it had.</p>{/if}
</div>

<style>
  .cmds {
    flex-basis: 100%;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding-left: 52px;
  }
  .cmd {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 4px 2px 2px;
    border-radius: 999px;
    border: 1px dashed var(--edge);
    font-size: 13px;
    max-width: 100%;
  }
  .cmd.saved {
    border-style: solid;
  }
  .cmd img {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    object-fit: cover;
  }
  .cmd img + img {
    margin-left: -12px;
  }
  .cmd-name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cmd .x {
    background: none;
    border: none;
    color: var(--muted);
    padding: 0 6px;
    cursor: pointer;
  }
  .cmd.add {
    padding: 4px 12px;
    background: none;
    color: var(--a1);
    cursor: pointer;
  }
  .unhide {
    font-size: 13px;
  }
  .adder {
    flex-basis: 100%;
    padding-left: 52px;
  }
  .small-note {
    font-size: 13px;
    margin: 4px 0;
  }
  .linkish {
    background: none;
    border: none;
    color: var(--a1);
    padding: 0;
    cursor: pointer;
  }
  .opponents {
    max-width: 640px;
  }
  .new {
    display: flex;
    gap: 8px;
    padding: 8px;
    border-radius: 16px;
    margin-bottom: 14px;
  }
  .new input {
    flex: 1;
  }
  .new button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 8px;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    padding: 10px 12px;
    border-radius: 16px;
  }
  li.nemesis {
    border-color: var(--danger);
  }
  .face {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: #fff;
    font-weight: 700;
    flex: none;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .text small {
    font-size: 13px;
  }
  .badge {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--danger) 25%, transparent);
    color: var(--danger);
    margin-left: 4px;
  }
  .small {
    padding: 4px 10px;
    font-size: 13px;
  }
  .danger {
    color: var(--danger);
    border-color: var(--danger);
  }
  .edit {
    flex: 1;
    display: flex;
    gap: 6px;
  }
  .edit input {
    flex: 1;
    min-width: 0;
  }
  .error {
    color: var(--danger);
  }
  .hint {
    font-size: 13px;
  }
</style>
