<script lang="ts">
  // Settings: import, look (theme and colours), sync with flavros (sync builds only), the full backup.
  import { prefs } from "$lib/prefs.svelte";
  import { onMount } from "svelte";
  import Download from "@lucide/svelte/icons/download";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import UserRound from "@lucide/svelte/icons/user-round";
  import Palette from "@lucide/svelte/icons/palette";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import Archive from "@lucide/svelte/icons/archive";
  import { screen } from "$lib/size.svelte";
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
    conflicts = (await syncConflicts()) ?? [];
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
<!-- Settings (quick makeover): each part a glass panel with its icon; a setting's text on the left,
     its control on the right. Two columns on the tablet and the PC. -->
<div class="view" class:two={screen.wide}>
  <div class="col">
  <section class="panel glass">
    <h2><Download size={18} /> Import</h2>
    <button class="link-row" onclick={() => (page = "import")}>
      <span><strong>Import a deck or a box</strong><small>Decklists, ManaBox CSV, shared cards</small></span>
      <ChevronRight size={18} />
    </button>
  </section>

  <section class="panel glass">
    <h2><UserRound size={18} /> Your profile</h2>
    <p class="hint">Your name at the table in Play a game. Opponents' profiles are in Lists › Opponents.</p>
    <form class="inline" onsubmit={(e) => (e.preventDefault(), saveMe())}>
      <input bind:value={meName} placeholder="Your name" autocapitalize="words" oninput={() => (meMsg = "")} />
      <button type="submit" disabled={!meName.trim()}>{meId ? "Save" : "Create my profile"}</button>
    </form>
    {#if meMsg}<p class="hint">{meMsg}</p>{/if}
  </section>

  <section class="panel glass">
    <h2><Palette size={18} /> Look</h2>
    <div class="setting">
      <span><strong>Theme</strong></span>
      <div class="seg">
        {#each MODES as [m, label] (m)}
          <button class:soft={theme.mode === m} onclick={() => (theme.mode = m)}>{label}</button>
        {/each}
      </div>
    </div>
    <label class="setting">
      <span><strong>Rarity glow</strong><small>Collection: a glow around each card in its rarity's colour</small></span>
      <input class="toggle" type="checkbox" role="switch" bind:checked={prefs.rarityGlow} />
    </label>
    <div class="setting">
      <span><strong>A card in Build</strong><small>Opens with all its details, or only the whole card</small></span>
      <div class="seg">
        <button class:soft={prefs.buildCard === "details"} onclick={() => (prefs.buildCard = "details")}>Details</button>
        <button class:soft={prefs.buildCard === "picture"} onclick={() => (prefs.buildCard = "picture")}>Picture</button>
      </div>
    </div>
    <label class="setting">
      <span><strong>Colours from the commander</strong><small>Each deck takes its colours from its commander's art</small></span>
      <input class="toggle" type="checkbox" role="switch" bind:checked={theme.dynamic} />
    </label>
    {#if theme.dynamic}
      <h3>Collection, Lists and Build use</h3>
      <div class="options">
        {#each NO_DECK as [k, label, sub] (k)}
          <label class="option" class:on={theme.noDeck === k}>
            <input type="radio" name="nodeck" value={k} bind:group={theme.noDeck} />
            <span><strong>{label}</strong><small>{sub}</small></span>
          </label>
        {/each}
      </div>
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
  </div>

  <div class="col">
  {#if sync.enabled}
    <section class="panel glass">
      <h2><RefreshCw size={18} /> Sync with flavros</h2>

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

      <div class="setting">
        <span>
          <strong>{sync.running ? "Syncing…" : "Sync"}</strong>
          {#if st}<small>Last sync: {when(st.last_sync_at, true)} · {st.pending} change{st.pending === 1 ? "" : "s"} to send</small>{/if}
        </span>
        <button class="primary" disabled={sync.running || !st?.url || !st?.has_token} onclick={() => sync.run()}>
          {sync.running ? "Syncing…" : "Sync now"}
        </button>
      </div>
      {#if sync.error}<p class="error">{sync.error}</p>{/if}
      {#if sync.last?.result === "done" && sync.last.skipped.length}
        <p class="warn">Left out: {sync.last.skipped.join("; ")}</p>
      {/if}

      <h3>Server</h3>
      <div class="fields">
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
      </div>
      <div class="buttons">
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

  <section class="panel glass">
    <h2><Archive size={18} /> Backup</h2>
    <div class="setting">
      <span>
        <strong>Export a backup</strong>
        <small>One JSON file with every box, deck, copy and decklist. Card data and images are downloaded again from Scryfall.</small>
      </span>
      <button onclick={doExport}>Export</button>
    </div>
    <div class="setting">
      <span><strong>Restore a backup</strong><small>Replaces all boxes and decks{#if sync.enabled}, on your other devices too{/if}</small></span>
      <label class="pick">
        Choose a file…
        <input type="file" accept=".json,application/json" onchange={pickBackup} disabled={busy} />
      </label>
    </div>
    {#if restoreText !== null}
      <div class="choice">
        <p>
          Restore <strong>{restoreName}</strong>? It <strong>replaces all boxes and decks</strong> on this device{#if sync.enabled}, and on your other devices at the next sync{/if}.
        </p>
        <div class="buttons">
          <button class="danger" disabled={busy} onclick={doRestore}>Replace everything</button>
          <button disabled={busy} onclick={() => (restoreText = null)}>Cancel</button>
        </div>
      </div>
    {/if}
    {#if backupMsg}<p class="hint">{backupMsg}</p>{/if}
  </section>
  {#if info}<p class="hint version">Deckbuilder {info.version} · {info.platform} · sync {info.sync_enabled ? "on" : "off"}</p>{/if}
  </div>
</div>
{/if}

<style>
  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-bottom: 12px;
    border-radius: 999px;
  }
  .view {
    max-width: 44rem;
    margin: 0 auto;
  }
  .view.two {
    max-width: 72rem;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
    align-items: start;
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-width: 0;
  }
  .view:not(.two) .col + .col {
    margin-top: 16px;
  }
  .panel {
    padding: 16px 18px;
    border-radius: 22px;
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0 0 10px;
    font-size: 17px;
  }
  h2 :global(svg) {
    color: var(--a1);
  }
  h3 {
    margin: 16px 0 8px;
    font-size: 13px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--muted);
  }
  strong {
    font-weight: 600;
  }
  small,
  .hint {
    color: var(--muted);
    font-size: 13px;
  }
  .hint {
    margin: 4px 0 10px;
  }
  /* A setting: its text on the left, its control on the right. */
  .setting {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 10px 0;
    border-top: 1px solid var(--edge);
  }
  h2 + .setting {
    border-top: none;
  }
  .setting > span {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .setting > button,
  .setting > .pick {
    flex: none;
  }
  .link-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: 16px;
    text-align: left;
  }
  .link-row span {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .inline {
    display: flex;
    gap: 8px;
  }
  .inline input {
    flex: 1;
    min-width: 0;
  }
  input:not([type="file"], [type="checkbox"], [type="radio"]) {
    background: var(--surface, rgba(255, 255, 255, 0.04));
    color: inherit;
    border: 1px solid var(--edge);
    border-radius: 12px;
    padding: 10px 12px;
    font: inherit;
  }
  .seg {
    flex: none;
    display: flex;
    gap: 4px;
    padding: 4px;
    border-radius: 999px;
    border: 1px solid var(--edge);
  }
  .seg button {
    border-radius: 999px;
    border: 1px solid transparent;
    background: none;
    color: var(--muted);
    padding: 6px 14px;
  }
  .seg button.soft {
    color: var(--soft-text, var(--a1));
    border-color: color-mix(in srgb, var(--a1) 55%, transparent);
    background: color-mix(in srgb, var(--a1) 20%, transparent);
  }
  /* A switch drawn from the checkbox. */
  .toggle {
    appearance: none;
    flex: none;
    width: 46px;
    height: 28px;
    margin: 0;
    border-radius: 999px;
    background: color-mix(in srgb, var(--muted) 35%, transparent);
    position: relative;
    cursor: pointer;
    transition: background 0.2s;
  }
  .toggle::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: #fff;
    transition: transform 0.2s;
  }
  .toggle:checked {
    background: linear-gradient(135deg, var(--a1), var(--a2));
  }
  .toggle:checked::after {
    transform: translateX(18px);
  }
  /* Choices as rows: a ring that fills, the text beside it. */
  .options {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .option {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 14px;
    border: 1px solid var(--edge);
    cursor: pointer;
  }
  .option.on {
    border-color: color-mix(in srgb, var(--a1) 60%, transparent);
    background: color-mix(in srgb, var(--a1) 12%, transparent);
  }
  .option span {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .option input {
    appearance: none;
    flex: none;
    width: 20px;
    height: 20px;
    margin: 0;
    border-radius: 50%;
    border: 2px solid var(--muted);
  }
  .option input:checked {
    border-color: var(--a1);
    background: radial-gradient(circle, var(--a1) 45%, transparent 50%);
  }
  .commanders {
    display: flex;
    gap: 10px;
    overflow-x: auto;
    padding: 10px 0 2px;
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
  .fields {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .fields label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 13px;
    color: var(--muted);
  }
  .fields input {
    color: var(--text);
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }
  button {
    border-radius: 999px;
    padding: 8px 16px;
  }
  button:disabled {
    opacity: 0.5;
  }
  button.primary {
    background: linear-gradient(135deg, var(--a1), var(--a2));
    color: var(--on-accent);
    border-color: transparent;
  }
  button.danger {
    background: color-mix(in srgb, var(--danger) 25%, transparent);
    border-color: var(--danger);
    color: var(--text);
  }
  .choice {
    border: 1px solid color-mix(in srgb, var(--a1) 60%, transparent);
    background: color-mix(in srgb, var(--a1) 8%, transparent);
    border-radius: 16px;
    padding: 4px 14px 14px;
    margin: 10px 0;
  }
  .choice > button {
    margin-top: 6px;
  }
  .pick {
    position: relative;
    display: inline-flex;
    align-items: center;
    padding: 8px 16px;
    border-radius: 999px;
    border: 1px solid var(--edge);
    background: var(--glass-strong);
    cursor: pointer;
    font-size: 15px;
  }
  .pick input {
    position: absolute;
    inset: 0;
    opacity: 0;
    cursor: pointer;
  }
  .badge {
    background: var(--a1);
    color: var(--on-accent);
    border-radius: 9px;
    padding: 0 0.45rem;
    font-size: 0.75rem;
    margin-left: 0.3rem;
    text-transform: none;
    letter-spacing: 0;
  }
  .conflicts {
    padding-left: 1.1rem;
    font-size: 14px;
  }
  .conflicts li {
    margin-bottom: 0.4rem;
    color: var(--text-soft, var(--muted));
  }
  .conflicts li.new {
    color: inherit;
  }
  .conflicts small {
    margin-right: 0.3rem;
  }
  .version {
    text-align: center;
  }
  .warn {
    color: var(--a1);
  }
  .error {
    color: var(--danger);
  }
</style>
