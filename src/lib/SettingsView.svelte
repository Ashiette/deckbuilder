<script lang="ts">
  // Settings: import, look (theme and colours), sync with flavros (sync builds only), the full backup.
  import { onMount } from "svelte";
  import Download from "@lucide/svelte/icons/download";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import ImportView from "$lib/ImportView.svelte";
  import { theme, type Mode, type NoDeck } from "$lib/theme.svelte";
  import { appInfo, cardImage, deckTiles, profiles, saveProfile, type AppInfo } from "$lib/api";
  import {
    checkSyncServer,
    backupJson,
    chooseSavePath,
    saveText,
    importBackup,
    markSyncConflictsSeen,
    setSyncSettings,
    syncConflicts,
    syncSettings,
    type SyncConflict,
    type SyncState,
  } from "$lib/api";
  import { sync } from "$lib/sync.svelte";

  let { page = $bindable("main") }: { page?: "main" | "import" } = $props();

  // Look: the commanders of your decks, for "A commander I choose".
  let commanders = $state<{ name: string; art: string }[]>([]);
  let info = $state<AppInfo | null>(null);
  // Your own profile: seat 1 in Play a game, "you" in the game log.
  let meId = $state<number | null>(null);
  let meName = $state("");
  let meMsg = $state("");
  async function saveMe() {
    try {
      meId = await saveProfile(meId, meName, true);
      meMsg = "Saved.";
    } catch (e) {
      meMsg = String(e);
    }
  }
  onMount(async () => {
    info = await appInfo().catch(() => null);
    const me = (await profiles().catch(() => [])).find((p) => p.is_me);
    if (me) [meId, meName] = [me.id, me.name];
    const tiles = await deckTiles().catch(() => []);
    const seen = new Set<string>();
    commanders = tiles
      .flatMap((t) => t.commanders.slice(0, 1).map((c) => ({ name: c.name, art: c.scryfall_id })))
      .filter((c) => !seen.has(c.art) && seen.add(c.art));
  });
  const MODES: [Mode, string][] = [
    ["dark", "Dark"],
    ["light", "Light"],
    ["auto", "Auto"],
  ];
  const NO_DECK: [NoDeck, string, string][] = [
    ["last", "Last deck viewed", "Follows what you looked at last"],
    ["most", "Most played deck", "From your logged games (the last deck viewed until there are some)"],
    ["chosen", "A commander I choose", "Always the same colours"],
  ];

  let st = $state<SyncState | null>(null);
  let url = $state("");
  let token = $state("");
  let deviceName = $state("");
  let conflicts = $state<SyncConflict[]>([]);
  let syncMsg = $state("");
  let backupMsg = $state("");
  let restoreText = $state<string | null>(null);
  let restoreName = $state("");
  let busy = $state(false);

  async function loadSync() {
    if (!sync.enabled) return;
    st = await syncSettings();
    url = st.url ?? "";
    deviceName = st.device_name;
    conflicts = await syncConflicts();
    sync.conflicts = st.conflicts;
  }

  onMount(loadSync);

  // Reload the numbers after each sync.
  $effect(() => {
    void sync.running;
    if (!sync.running) loadSync();
  });

  async function save() {
    syncMsg = "";
    try {
      st = await setSyncSettings(url, token || null, deviceName);
      token = "";
      syncMsg = "Saved.";
    } catch (e) {
      syncMsg = String(e);
    }
  }

  async function test() {
    syncMsg = "Testing…";
    try {
      const s = await checkSyncServer();
      syncMsg = `Connected: the server holds ${s.records} records.`;
    } catch (e) {
      syncMsg = String(e);
    }
  }

  async function seen() {
    await markSyncConflictsSeen();
    sync.conflicts = 0;
    await loadSync();
  }

  function when(ms: number | null, seconds = false) {
    if (!ms) return "never";
    return new Date(seconds ? ms * 1000 : ms).toLocaleString([], { dateStyle: "medium", timeStyle: "short" });
  }

  async function doExport() {
    backupMsg = "";
    try {
      const day = new Date().toISOString().slice(0, 10);
      const path = await chooseSavePath(`deckbuilder-backup-${day}.json`, "Backup", "json");
      if (!path) return;
      await saveText(path, await backupJson());
      backupMsg = "Backup saved.";
    } catch (e) {
      backupMsg = String(e);
    }
  }

  async function pickBackup(e: Event) {
    backupMsg = "";
    const file = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!file) return;
    restoreName = file.name;
    restoreText = await file.text();
  }

  async function doRestore() {
    if (restoreText === null) return;
    busy = true;
    backupMsg = "Restoring…";
    try {
      const r = await importBackup(restoreText);
      backupMsg = `Restored ${r.records} records.` + (r.skipped.length ? ` Left out: ${r.skipped.join("; ")}` : "");
      restoreText = null;
      sync.dataVersion++;
    } catch (e) {
      backupMsg = String(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if page === "import"}
  <div class="view">
    <button class="back" onclick={() => (page = "main")}><ChevronLeft size={18} /> Settings</button>
    <ImportView />
  </div>
{:else}
<div class="view">
  <section>
    <h2>Import</h2>
    <button class="glass link-row" onclick={() => (page = "import")}>
      <Download size={20} />
      <span><strong>Import a deck or a box</strong><small>Decklists, ManaBox CSV, shared cards</small></span>
      <ChevronRight size={18} />
    </button>
  </section>

  <section>
    <h2>Your profile</h2>
    <p class="hint">Your name at the table in Play a game. Opponents' profiles are in Lists › Opponents.</p>
    <form class="row" onsubmit={(e) => (e.preventDefault(), saveMe())}>
      <input bind:value={meName} placeholder="Your name" autocapitalize="words" oninput={() => (meMsg = "")} />
      <button type="submit" disabled={!meName.trim()}>{meId ? "Save" : "Create my profile"}</button>
    </form>
    {#if meMsg}<p class="hint">{meMsg}</p>{/if}
  </section>

  <section>
    <h2>Look</h2>
    <h3>Theme</h3>
    <div class="seg">
      {#each MODES as [m, label] (m)}
        <button class:soft={theme.mode === m} onclick={() => (theme.mode = m)}>{label}</button>
      {/each}
    </div>
    <label class="switch">
      <span><strong>Colours from the commander</strong><small>Each deck takes its colours from its commander's art</small></span>
      <input type="checkbox" bind:checked={theme.dynamic} />
    </label>
    {#if theme.dynamic}
      <h3>Collection, Lists and Build use</h3>
      {#each NO_DECK as [k, label, sub] (k)}
        <label class="radio">
          <input type="radio" name="nodeck" value={k} bind:group={theme.noDeck} />
          <span><strong>{label}</strong><small>{sub}</small></span>
        </label>
      {/each}
      {#if theme.noDeck === "chosen"}
        <div class="commanders">
          {#each commanders as c (c.art)}
            <button class="cmd" class:on={theme.chosenArt === c.art} onclick={() => (theme.chosenArt = c.art)}>
              <img src={cardImage(c.art, "art_crop")} alt="" loading="lazy" />
              <span>{c.name}</span>
            </button>
          {:else}
            <p class="hint">No deck with a commander yet.</p>
          {/each}
        </div>
      {/if}
    {/if}
  </section>


  {#if sync.enabled}
    <section>
      <h2>Sync with flavros</h2>

      {#if sync.needsChoice !== null}
        <div class="choice">
          <p>
            <strong>First sync.</strong> The server already holds {sync.needsChoice} records, and this device has
            boxes and decks of its own.
          </p>
          <button class="primary" disabled={sync.running} onclick={() => sync.run("replace")}>
            Replace this device's data with the server's
          </button>
          <p class="hint">Recommended when the other device holds the same imports. This device's boxes and decks are dropped.</p>
          <button disabled={sync.running} onclick={() => sync.run("merge")}>Keep both</button>
          <p class="hint">
            Boxes and decks with the same name become one (their cards are added together); the rest is added.
            Only for data that exists on this device alone.
          </p>
        </div>
      {/if}

      <div class="row">
        <button class="primary" disabled={sync.running || !st?.url || !st?.has_token} onclick={() => sync.run()}>
          {sync.running ? "Syncing…" : "Sync now"}
        </button>
        {#if st}
          <span class="hint">
            Last sync: {when(st.last_sync_at, true)} · {st.pending} change{st.pending === 1 ? "" : "s"} to send
          </span>
        {/if}
      </div>
      {#if sync.error}<p class="error">{sync.error}</p>{/if}
      {#if sync.last?.result === "done" && sync.last.skipped.length}
        <p class="warn">Left out: {sync.last.skipped.join("; ")}</p>
      {/if}

      <h3>Server</h3>
      <label>Address <input bind:value={url} placeholder="http://10.0.0.1:8787" autocapitalize="off" spellcheck="false" /></label>
      <label>
        Token
        <input
          type="password"
          bind:value={token}
          placeholder={st?.has_token ? "saved (type to replace)" : "from /etc/deckbuilder-sync.env"}
          autocapitalize="off"
          spellcheck="false"
        />
      </label>
      <label>This device's name <input bind:value={deviceName} placeholder="Phone" /></label>
      <div class="row">
        <button onclick={save}>Save</button>
        <button disabled={!st?.url || !st?.has_token} onclick={test}>Test connection</button>
      </div>
      {#if syncMsg}<p class="hint">{syncMsg}</p>{/if}

      <h3>Conflicts {#if sync.conflicts}<span class="badge">{sync.conflicts} new</span>{/if}</h3>
      {#if conflicts.length === 0}
        <p class="hint">None. A conflict is a record changed on two devices before they synced; the later change wins.</p>
      {:else}
        <ul class="conflicts">
          {#each conflicts as c (c.id)}
            <li class:new={!c.seen}><small>{when(c.at, true)}</small> {c.summary}</li>
          {/each}
        </ul>
        {#if sync.conflicts}<button onclick={seen}>Mark as read</button>{/if}
      {/if}
    </section>
  {/if}

  <section>
    <h2>Backup</h2>
    <p class="hint">
      One JSON file with every box, deck, copy and decklist. Card data and images are not included: they are
      downloaded again from Scryfall.
    </p>
    <button onclick={doExport}>Export backup</button>

    <h3>Restore</h3>
    <label class="pick">
      Choose a backup file…
      <input type="file" accept=".json,application/json" onchange={pickBackup} disabled={busy} />
    </label>
    {#if restoreText !== null}
      <div class="choice">
        <p>
          Restore <strong>{restoreName}</strong>? It <strong>replaces all boxes and decks</strong> on this device{#if sync.enabled}, and on your other devices at the next sync{/if}.
        </p>
        <button class="danger" disabled={busy} onclick={doRestore}>Replace everything</button>
        <button disabled={busy} onclick={() => (restoreText = null)}>Cancel</button>
      </div>
    {/if}
    {#if backupMsg}<p class="hint">{backupMsg}</p>{/if}
  </section>
  {#if info}<p class="hint version">Deckbuilder {info.version} · {info.platform} · sync {info.sync_enabled ? "on" : "off"}</p>{/if}
</div>
{/if}

<style>
  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-bottom: 12px;
  }
  .link-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 16px;
    border-radius: 16px;
    text-align: left;
    color: var(--text);
  }
  .link-row :global(svg:first-child) {
    color: var(--a1);
  }
  .link-row span {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .link-row small,
  .switch small,
  .radio small {
    color: var(--muted);
    font-size: 12px;
  }
  .seg {
    display: flex;
    gap: 4px;
    padding: 4px;
    border-radius: 999px;
    border: 1px solid var(--edge);
    max-width: 22rem;
  }
  .seg button {
    flex: 1;
    border-radius: 999px;
    border: 1px solid transparent;
    background: none;
    color: var(--muted);
  }
  .seg button.soft {
    color: var(--soft-text, var(--a1));
    border-color: color-mix(in srgb, var(--a1) 55%, transparent);
    background: color-mix(in srgb, var(--a1) 20%, transparent);
  }
  .switch,
  .radio {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 0;
  }
  .switch {
    justify-content: space-between;
    margin-top: 10px;
  }
  .switch span,
  .radio span {
    display: flex;
    flex-direction: column;
  }
  .switch input {
    width: 22px;
    height: 22px;
  }
  .commanders {
    display: flex;
    gap: 10px;
    overflow-x: auto;
    padding: 6px 0;
  }
  .cmd {
    flex: none;
    width: 100px;
    padding: 0;
    overflow: hidden;
    border-radius: 14px;
    display: flex;
    flex-direction: column;
    text-align: left;
  }
  .cmd.on {
    border: 2px solid var(--a1);
  }
  .cmd img {
    width: 100%;
    height: 64px;
    object-fit: cover;
  }
  .cmd span {
    padding: 6px 8px;
    font-size: 12px;
  }
  .version {
    margin-top: 2rem;
  }

  .view {
    max-width: 40rem;
  }
  section {
    margin-bottom: 2rem;
  }
  h2 {
    font-size: 1.15rem;
  }
  h3 {
    font-size: 1rem;
    margin: 1.4rem 0 0.5rem;
    border-bottom: 1px solid var(--line);
    padding-bottom: 0.2rem;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    margin-bottom: 0.6rem;
    font-size: 0.9rem;
  }
  input:not([type="file"]) {
    background: var(--surface);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    padding: 0.5rem;
    font: inherit;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem;
  }
  button {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 5px;
    padding: 0.5rem 0.9rem;
    font: inherit;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  button.primary {
    background: var(--a1);
    color: var(--on-accent);
    border-color: var(--a1);
  }
  button.danger {
    background: #7a2a22;
    border-color: #a0382d;
  }
  .choice {
    border: 1px solid var(--a1);
    border-radius: 6px;
    padding: 0.4rem 0.9rem 0.8rem;
    margin: 0.8rem 0;
  }
  .choice button {
    margin-top: 0.4rem;
  }
  .pick {
    display: block;
  }
  .badge {
    background: var(--a1);
    color: var(--on-accent);
    border-radius: 9px;
    padding: 0 0.45rem;
    font-size: 0.75rem;
    margin-left: 0.3rem;
  }
  .conflicts {
    padding-left: 1.1rem;
    font-size: 0.9rem;
  }
  .conflicts li {
    margin-bottom: 0.4rem;
    color: var(--text-soft);
  }
  .conflicts li.new {
    color: inherit;
  }
  .conflicts small {
    color: var(--muted);
    margin-right: 0.3rem;
  }
  .hint {
    color: var(--muted);
    font-size: 0.85rem;
  }
  .warn {
    color: var(--a1);
  }
  .error {
    color: var(--danger);
  }
</style>
