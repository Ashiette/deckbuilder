<script lang="ts">
  // Settings tab: sync with flavros (sync builds only) and the full backup (every build).
  import { onMount } from "svelte";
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

<div class="view">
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
</div>

<style>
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
    border-bottom: 1px solid #2c2c31;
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
    background: #222226;
    color: inherit;
    border: 1px solid #3a3a40;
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
    background: #2a2a2f;
    color: inherit;
    border: 1px solid #3a3a40;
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
    background: #e0a526;
    color: #17171a;
    border-color: #e0a526;
  }
  button.danger {
    background: #7a2a22;
    border-color: #a0382d;
  }
  .choice {
    border: 1px solid #e0a526;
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
    background: #e0a526;
    color: #17171a;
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
    color: #b5b3b0;
  }
  .conflicts li.new {
    color: inherit;
  }
  .conflicts small {
    color: #8b8a88;
    margin-right: 0.3rem;
  }
  .hint {
    color: #8b8a88;
    font-size: 0.85rem;
  }
  .warn {
    color: #e0a526;
  }
  .error {
    color: #e07a6a;
  }
</style>
