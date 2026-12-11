<script lang="ts">
  // Lists › Opponents (round 36): each profile with games together, your record against them and a
  // Nemesis badge; New profile; rename or delete. Your own profile is in Settings.
  import { onDataChanged } from "$lib/undo.svelte";
  import { onMount } from "svelte";
  import UserPlus from "@lucide/svelte/icons/user-plus";
  import { deleteProfile, profiles, saveProfile, type Profile } from "$lib/api";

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
      </li>
    {/each}
  </ul>
  {#if sorted.length}<p class="hint muted">Deleting a profile keeps the games: they show the name it had.</p>{/if}
</div>

<style>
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
    align-items: center;
    gap: 12px;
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
