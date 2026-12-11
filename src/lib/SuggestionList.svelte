<script lang="ts">
  // EDHREC's suggestions, with what the collection holds of each card and its roles.
  // Used by a deck's Build sub-tab (add to the deck) and by the Build tab (pick for a new deck).
  import { addToWishlist, cardImage, keep, remember, ROLE_NAMES, type Suggestion } from "$lib/api";

  let {
    cards,
    actionLabel,
    doneText = "done",
    onaction,
    picked = (s: Suggestion) => s.in_deck,
    pickedLabel = "In the deck",
    onopen,
  }: {
    cards: Suggestion[];
    actionLabel: string;
    doneText?: string;
    onaction: (s: Suggestion) => Promise<void> | void;
    picked?: (s: Suggestion) => boolean;
    pickedLabel?: string;
    onopen?: (s: Suggestion) => void;
  } = $props();

  let show = $state<"all" | "owned" | "free">(remember("sugShow", "owned"));
  let hidePicked = $state(remember("sugHidePicked", true));
  let role = $state("");
  let sort = $state<"inclusion" | "synergy">(remember("sugSort", "inclusion"));
  let message = $state("");
  let busy = $state(false);
  $effect(() => keep("sugShow", show));
  $effect(() => keep("sugHidePicked", hidePicked));
  $effect(() => keep("sugSort", sort));

  const shown = $derived(
    cards
      .filter((s) => s.oracle_id)
      .filter((s) => !(hidePicked && picked(s)))
      .filter((s) => show === "all" || (show === "owned" ? s.owned > 0 : s.in_boxes > 0))
      .filter((s) => !role || s.roles.includes(role))
      .sort((a, b) => (sort === "inclusion" ? b.inclusion - a.inclusion : b.synergy - a.synergy)),
  );
  const sections = $derived.by(() => {
    const m = new Map<string, Suggestion[]>();
    for (const s of shown) m.set(s.section, [...(m.get(s.section) ?? []), s]);
    return [...m.entries()];
  });

  const where = (s: Suggestion) =>
    s.owned === 0
      ? "not owned"
      : [s.in_boxes ? `${s.in_boxes} in boxes` : "", s.in_decks.length ? `in ${s.in_decks.join(", ")}` : ""].filter(Boolean).join(" · ");

  async function run(f: () => Promise<unknown> | unknown, done: string) {
    busy = true;
    message = "";
    try {
      await f();
      message = done;
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="filters">
  <select bind:value={show}>
    <option value="owned">Cards I own</option>
    <option value="free">Cards in my boxes</option>
    <option value="all">All suggestions</option>
  </select>
  <select bind:value={sort}>
    <option value="inclusion">Most played first</option>
    <option value="synergy">Most synergy first</option>
  </select>
  <select bind:value={role}>
    <option value="">Any role</option>
    {#each Object.entries(ROLE_NAMES) as [k, v]}<option value={k}>{v}</option>{/each}
  </select>
  <label><input type="checkbox" bind:checked={hidePicked} /> Hide “{pickedLabel}”</label>
</div>
{#if message}<p class="message">{message}</p>{/if}
<p class="hint">{shown.length} card{shown.length === 1 ? "" : "s"} shown.</p>

{#each sections as [section, list] (section)}
  <h4>{section} <span class="count">{list.length}</span></h4>
  <ul>
    {#each list as s (s.name)}
      <li class:owned={s.owned > 0}>
        <button class="thumb" onclick={() => onopen?.(s)}>
          {#if s.scryfall_id}<img src={cardImage(s.scryfall_id)} alt="" loading="lazy" />{/if}
        </button>
        <div class="info">
          <strong>{s.name}</strong>
          <small>
            {Math.round(s.inclusion)} % of decks · synergy {s.synergy >= 0 ? "+" : ""}{Math.round(s.synergy * 100)} %
          </small>
          <small class="where">{where(s)}</small>
          {#if s.roles.length}
            <span class="roles">{#each s.roles as r}<span class="role">{ROLE_NAMES[r] ?? r}</span>{/each}</span>
          {/if}
        </div>
        <div class="acts">
          {#if picked(s)}
            <span class="done">{pickedLabel}</span>
          {:else}
            <button disabled={busy} onclick={() => run(() => onaction(s), `${s.name}: ${doneText}.`)}>{actionLabel}</button>
          {/if}
          {#if s.owned === 0}
            <button class="link" disabled={busy} onclick={() => run(() => addToWishlist(s.oracle_id!), `${s.name} added to the wishlist.`)}
              >Wishlist</button
            >
          {/if}
        </div>
      </li>
    {/each}
  </ul>
{:else}
  <p class="hint">Nothing matches these filters.</p>
{/each}

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 0.8rem;
    align-items: center;
  }
  select {
    background: var(--surface);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 0.3rem;
    padding: 0.25rem;
  }
  h4 {
    margin: 0.8rem 0 0.3rem;
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  li {
    display: flex;
    gap: 0.6rem;
    align-items: center;
    padding: 0.35rem 0;
    border-bottom: 1px solid var(--line);
  }
  li:not(.owned) {
    opacity: 0.8;
  }
  .thumb {
    padding: 0;
    border: none;
    background: none;
    width: 3.6rem;
    flex: none;
    cursor: pointer;
  }
  .thumb img {
    width: 100%;
    border-radius: 3px;
  }
  .info {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
  }
  small {
    opacity: 0.75;
  }
  .where {
    color: var(--win);
    opacity: 1;
  }
  li:not(.owned) .where {
    color: var(--a1);
  }
  .roles {
    display: flex;
    gap: 0.25rem;
    margin-top: 0.15rem;
  }
  .role {
    font-size: 0.7rem;
    border: 1px solid var(--line-strong);
    border-radius: 0.6rem;
    padding: 0 0.35rem;
  }
  .acts {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    align-items: flex-end;
  }
  .acts button {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 0.3rem;
    padding: 0.25rem 0.45rem;
    cursor: pointer;
  }
  .acts .link {
    background: none;
    border: none;
    color: var(--info);
    padding: 0;
  }
  .done {
    font-size: 0.8rem;
    opacity: 0.6;
  }
  .count {
    opacity: 0.6;
    font-weight: normal;
  }
  .hint {
    opacity: 0.7;
    font-size: 0.85rem;
  }
  .message {
    color: var(--win);
  }
</style>
