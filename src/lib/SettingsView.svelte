<script lang="ts">
  // Settings: sections in a list (phone: each opens on its own page; tablet and PC: the list on the
  // left, the section on the right). Cards (art or whole card, all details or only the picture, the
  // same everywhere or per page), Look and feel, Play a game, Proxies, profile, Import, Sync, Backup,
  // Data and storage, About.
  import { prefs, CARD_PAGES, type CardLook, type CardPage } from "$lib/prefs.svelte";
  import { onMount, untrack } from "svelte";
  import { tabActive } from "$lib/tabs";
  import { BACK, backable } from "$lib/back";
  import { swipeBack } from "$lib/pager";
  import ImageIcon from "@lucide/svelte/icons/image";
  import Swords from "@lucide/svelte/icons/swords";
  import Printer from "@lucide/svelte/icons/printer";
  import HardDrive from "@lucide/svelte/icons/hard-drive";
  import Info from "@lucide/svelte/icons/info";
  import Download from "@lucide/svelte/icons/download";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import UserRound from "@lucide/svelte/icons/user-round";
  import Palette from "@lucide/svelte/icons/palette";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import Archive from "@lucide/svelte/icons/archive";
  import { screen } from "$lib/size.svelte";
  import ImportView from "$lib/ImportView.svelte";
  import { designStyle, DESIGNS, hasLight, isOwn } from "$lib/designs";
  const firstOwn = DESIGNS.find((d) => isOwn(d.id))?.id;
  import { theme, type Mode, type NoDeck } from "$lib/theme.svelte";
  import {
    appInfo,
    graphicsReport,
    menuEntry,
    setMenuEntry,
    cardImage,
    clearCache,
    deckTiles,
    profiles,
    PROXY_LANGS,
    refreshCardData,
    refreshCardLists,
    saveProfile,
    storageInfo,
    frenchStatus,
    type AppInfo,
    type StorageInfo,
  } from "$lib/api";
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
  import { lang, langChoice, languages, locale, setLang, t, type LangChoice } from "$lib/i18n";
  import { frenchWork, refreshFrench } from "$lib/cardnames.svelte";
  const ts = t.settings;

  let { page = $bindable("main"), onback }: { page?: "main" | "import"; /** Leaves Settings (a swipe right). */ onback?: () => void } = $props();

  type Section = "cards" | "look" | "play" | "proxies" | "profile" | "import" | "sync" | "backup" | "data" | "about";
  const wide = $derived(screen.size === "middle" || screen.size === "pc");
  // Phone: null = the list of sections. Tablet and PC: always one shown beside the list.
  let section = $state<Section | null>(null);
  const shown = $derived<Section>(section ?? "cards");
  const active = tabActive();
  // Back (gesture or key) on the phone goes from a section to the list.
  $effect(() => {
    if (!wide && section && active()) return untrack(() => backable(() => void (section = null), BACK.screen));
  });
  // Import: back to Settings.
  $effect(() => {
    if (page === "import" && active()) return untrack(() => backable(() => void (page = "main"), BACK.inner));
  });
  // Each section: its key, name, icon and a line saying what it holds now (the phone's list).
  const SECTIONS: [Section, string, typeof ImageIcon, () => string][] = [
    ["cards", ts.sections.cards, ImageIcon, () => (prefs.cardScope === "global" ? lookText(prefs.values.cardGlobal) : ts.sub.perPage)],
    ["look", ts.sections.look, Palette, () => `${LANGS.find(([l]) => l === langChoice)?.[1]} · ${MODES.find(([m]) => m === (hasLight(theme.design) ? theme.mode : "dark"))?.[1]} · ${Math.round(prefs.uiScale * 100)} %${prefs.motion === "off" ? ` · ${ts.sub.noAnimations}` : ""}`],
    ["play", ts.sections.play, Swords, () => `${ts.sub.life(prefs.startLife)}${prefs.keepAwake ? ` · ${ts.sub.screenOn}` : ""}`],
    ["proxies", ts.sections.proxies, Printer, () => LANG_NAMES[prefs.proxyLang] ?? prefs.proxyLang],
    ["profile", ts.sections.profile, UserRound, () => meName || ts.sub.yourName],
    ["import", ts.sections.import, Download, () => ts.sub.importWhat],
    ["sync", ts.sections.sync, RefreshCw, () => (sync.running ? t.sync.syncing : st ? ts.sub.lastSync(when(st.last_sync_at, true)) : "")],
    ["backup", ts.sections.backup, Archive, () => ts.sub.backupWhat],
    ["data", ts.sections.data, HardDrive, () => ts.sub.dataWhat],
    ["about", ts.sections.about, Info, () => (info ? ts.sub.version(info.version) : "")],
  ];
  const LANG_NAMES = ts.langNames;
  // The interface's language (the app restarts in it).
  const LANGS: [LangChoice, string][] = [["system", ts.systemLang], ...languages];
  const SCALES: [number, string][] = [[0.9, "90 %"], [1, "100 %"], [1.1, "110 %"], [1.25, "125 %"]];
  const lookText = (l: CardLook) => ts.lookText(l.picture === "art", l.details === "all");

  // Data and storage.
  let storage = $state<StorageInfo | null>(null);
  let dataMsg = $state("");
  let graphicsMsg = $state("");
  let dataBusy = $state(false);
  const loadStorage = () => {
    storageInfo().then((x) => (storage = x)).catch((e) => (dataMsg = String(e)));
    if (lang === "fr") loadFrench();
  };
  // French card names (in French only): counts, refreshed every 2 s while Scryfall is being asked.
  let frStatus = $state<{ french: number; none: number; waiting: number } | null>(null);
  const loadFrench = () => frenchStatus().then((x) => (frStatus = x)).catch(() => {});
  $effect(() => {
    if (!frenchWork.running) return;
    const id = setInterval(loadFrench, 2000);
    return () => (clearInterval(id), loadFrench());
  });
  $effect(() => {
    if (shown === "data" && (wide || section === "data")) untrack(loadStorage);
  });
  async function dataTask(run: () => Promise<string>) {
    dataBusy = true;
    dataMsg = t.common.working;
    try {
      dataMsg = await run();
    } catch (e) {
      dataMsg = String(e);
    } finally {
      dataBusy = false;
      loadStorage();
    }
  }
  const ago = (sec: number | null) => {
    if (!sec) return t.common.never;
    const d = Math.floor((Date.now() / 1000 - sec) / 86_400);
    return d <= 0 ? ts.ago.today : d === 1 ? ts.ago.yesterday : ts.ago.days(d);
  };
  const otherLife = $derived(![20, 30, 40].includes(prefs.startLife));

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
      meMsg = t.common.saved;
    } catch (e) {
      meMsg = String(e);
    }
  }
  /** The AppImage in the applications menu; null elsewhere: no switch. */
  let inMenu = $state<boolean | null>(null);
  let menuMsg = $state("");
  async function toggleMenu() {
    const on = !inMenu;
    menuMsg = "";
    await setMenuEntry(on).catch((e) => (menuMsg = String(e)));
    inMenu = await menuEntry().catch(() => null);
  }
  onMount(async () => {
    info = await appInfo().catch(() => null);
    inMenu = await menuEntry().catch(() => null);
    const me = (await profiles().catch(() => [])).find((p) => p.is_me);
    if (me) [meId, meName] = [me.id, me.name];
    const tiles = await deckTiles().catch(() => []);
    const seen = new Set<string>();
    commanders = tiles
      .flatMap((t) => t.commanders.slice(0, 1).map((c) => ({ name: c.name, art: c.scryfall_id })))
      .filter((c) => !seen.has(c.art) && seen.add(c.art));
  });
  const MODES: [Mode, string][] = [
    ["dark", ts.modes.dark],
    ["light", ts.modes.light],
    ["auto", ts.modes.auto],
  ];
  const NO_DECK: [NoDeck, string, string][] = (["last", "most", "chosen"] as NoDeck[]).map((k) => [k, ...ts.noDeck[k]]);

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
      sync.enabled = !!(st.url && st.has_token);
      token = "";
      syncMsg = t.common.saved;
    } catch (e) {
      syncMsg = String(e);
    }
  }

  async function test() {
    syncMsg = ts.testing;
    try {
      const s = await checkSyncServer();
      syncMsg = ts.connected(s.records);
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
    if (!ms) return t.common.never;
    return new Date(seconds ? ms * 1000 : ms).toLocaleString(locale, { dateStyle: "medium", timeStyle: "short" });
  }

  async function doExport() {
    backupMsg = "";
    try {
      const day = new Date().toISOString().slice(0, 10);
      const path = await chooseSavePath(`deckbuilder-backup-${day}.json`, "Backup", "json");
      if (!path) return;
      await saveText(path, await backupJson());
      backupMsg = ts.backupSaved;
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
    backupMsg = ts.restoring;
    try {
      const r = await importBackup(restoreText);
      backupMsg = ts.restored(r.records) + (r.skipped.length ? ` ${ts.leftOut(r.skipped.join("; "))}` : "");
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
  <div class="view" use:swipeBack={() => (page = "main")}>
    <button class="back" onclick={() => (page = "main")}><ChevronLeft size={18} /> {ts.title}</button>
    <ImportView />
  </div>
{:else}
  <div class="settings" class:wide use:swipeBack={() => (!wide && section !== null ? (section = null) : onback?.())}>
    {#if wide || section === null}
      <nav class="list" aria-label={ts.title}>
        {#each SECTIONS as [k, label, Icon, sub] (k)}
          <button class="srow" class:on={wide && shown === k} onclick={() => (section = k)}>
            <span class="sicon"><Icon size={18} /></span>
            <span class="stext"><strong>{label}</strong>{#if !wide}<small>{sub()}</small>{/if}</span>
            {#if k === "sync" && sync.conflicts}<span class="badge">{sync.conflicts}</span>{/if}
            {#if !wide}<ChevronRight size={18} />{/if}
          </button>
        {/each}
        {#if info && !wide}<p class="hint version">Khonsu {info.version}</p>{/if}
      </nav>
    {/if}
    {#if wide || section !== null}
      <div class="detail">
        {#if !wide}<button class="back" onclick={() => (section = null)}><ChevronLeft size={18} /> {ts.title}</button>{/if}
        {#if shown === "cards"}{@render cards()}
        {:else if shown === "look"}{@render look()}
        {:else if shown === "play"}{@render play()}
        {:else if shown === "proxies"}{@render proxies()}
        {:else if shown === "profile"}{@render profile()}
        {:else if shown === "import"}{@render importPanel()}
        {:else if shown === "sync"}{@render syncPanel()}
        {:else if shown === "backup"}{@render backup()}
        {:else if shown === "data"}{@render data()}
        {:else if shown === "about"}{@render about()}
        {/if}
      </div>
    {/if}
  </div>
{/if}

{#snippet seg<T>(value: T, choices: [T, string][], set: (v: T) => void, label: string)}
  <div class="seg" role="group" aria-label={label}>
    {#each choices as [v, l] (l)}
      <button class:soft={value === v} onclick={() => set(v)}>{l}</button>
    {/each}
  </div>
{/snippet}

{#snippet lookRows(l: CardLook, set: (c: Partial<CardLook>) => void, name: string)}
  {@render seg(l.picture, [["art", ts.art], ["card", ts.wholeCard]], (v) => set({ picture: v as CardLook["picture"] }), ts.picture(name))}
  {@render seg(l.details, [["all", ts.allDetails], ["brief", ts.pictureOnly]], (v) => set({ details: v as CardLook["details"] }), ts.details(name))}
{/snippet}

{#snippet cards()}
  <section class="panel glass">
    <h2><ImageIcon size={18} /> {ts.sections.cards}</h2>
    <p class="hint">{ts.cardsHint}</p>
    <div class="setting">
      <span><strong>{ts.appliesTo}</strong></span>
      {@render seg(prefs.cardScope, [["global", ts.everyPage], ["page", ts.eachPage]], (v) => (prefs.cardScope = v as "global" | "page"), ts.appliesTo)}
    </div>
    {#if prefs.cardScope === "global"}
      <div class="setting stack">
        <span><strong>{ts.everyPage}</strong><small>{lookText(prefs.card("collection"))}</small></span>
        <div class="segs">{@render lookRows(prefs.values.cardGlobal, (c) => prefs.setCard("global", c), ts.everyPage)}</div>
      </div>
    {:else}
      {#each CARD_PAGES.map(([p]) => [p, ts.pageNames[p]] as const) as [pg, label] (pg)}
        <div class="setting stack">
          <span><strong>{label}</strong><small>{lookText(prefs.pageCard(pg))}</small></span>
          <div class="segs">{@render lookRows(prefs.pageCard(pg), (c) => prefs.setPageCard(pg as CardPage, c), label)}</div>
        </div>
      {/each}
    {/if}
    <h3>{ts.collection}</h3>
    <label class="setting">
      <span><strong>{ts.rarityGlow}</strong><small>{ts.rarityGlowSub}</small></span>
      <input class="toggle" type="checkbox" role="switch" bind:checked={prefs.rarityGlow} />
    </label>
  </section>
{/snippet}

{#snippet look()}
  <section class="panel glass">
    <h2><Palette size={18} /> {ts.sections.look}</h2>
    <div class="setting">
      <span><strong>{ts.language}</strong><small>{ts.languageSub}</small></span>
      {#if LANGS.length > 4}
        <select value={langChoice} onchange={(e) => setLang(e.currentTarget.value)} aria-label={ts.language}>
          {#each LANGS as [l, name] (l)}<option value={l}>{name}</option>{/each}
        </select>
      {:else}
        {@render seg(langChoice, LANGS, (v) => v !== langChoice && setLang(v), ts.language)}
      {/if}
    </div>
    <div class="setting tall">
      <span><strong>{ts.design}</strong><small>{ts.designSub}</small></span>
      <!-- Each design shown in its own colours and font. -->
      <div class="designs" role="group" aria-label={ts.design}>
        {#each DESIGNS as d (d.id)}
          {#if d.id === "khonsu"}<h4>{t.own.themes}</h4>{:else if d.id === firstOwn}<h4>{t.own.designs} <small>{t.own.designsSub}</small></h4>{/if}
          <button class:on={theme.design === d.id} aria-pressed={theme.design === d.id} style={designStyle(d.id, theme.palette, theme.darkIn(d.id))} onclick={() => (theme.design = d.id)}>
            <span class="sample"><i></i><i></i><i></i></span>
            <b>{d.name}</b>
          </button>
        {/each}
      </div>
    </div>
    <div class="setting">
      <span><strong>{ts.theme}</strong><small>{hasLight(theme.design) ? ts.themeSub : ts.darkOnly}</small></span>
      {#if hasLight(theme.design)}{@render seg(theme.mode, MODES, (v) => (theme.mode = v), ts.theme)}{/if}
    </div>
    <div class="setting">
      <span><strong>{ts.size}</strong><small>{ts.sizeSub}</small></span>
      {@render seg(prefs.uiScale, SCALES, (v) => (prefs.uiScale = v), ts.size)}
    </div>
    <div class="setting">
      <span><strong>{ts.animations}</strong><small>{ts.animationsSub}</small></span>
      {@render seg(prefs.motion, [["system", t.common.on], ["off", t.common.off]], (v) => (prefs.motion = v as "system" | "off"), ts.animations)}
    </div>
    <div class="setting">
      <span><strong>{ts.openOn}</strong><small>{ts.openOnSub}</small></span>
      {@render seg(prefs.openOn, [["home", ts.home], ["last", ts.lastTab]], (v) => (prefs.openOn = v as "home" | "last"), ts.openOn)}
    </div>
    {#if inMenu !== null}
      <label class="setting">
        <span><strong>{ts.menuTitle}</strong><small>{menuMsg || ts.menuSub}</small></span>
        <input class="toggle" type="checkbox" role="switch" checked={inMenu} onchange={toggleMenu} />
      </label>
    {/if}
    {#if screen.touch}
      <label class="setting">
        <span><strong>{ts.vibrationTitle}</strong><small>{ts.vibrationSub}</small></span>
        <input class="toggle" type="checkbox" role="switch" bind:checked={prefs.haptics} />
      </label>
    {/if}
    <label class="setting">
      <span><strong>{ts.scanSoundTitle}</strong><small>{ts.scanSoundSub}</small></span>
      <input class="toggle" type="checkbox" role="switch" bind:checked={prefs.scanSound} />
    </label>
    <label class="setting">
      <span><strong>{ts.commanderColours}</strong><small>{ts.commanderColoursSub}</small></span>
      <input class="toggle" type="checkbox" role="switch" bind:checked={theme.dynamic} />
    </label>
    {#if theme.dynamic}
      <h3>{ts.otherTabsUse}</h3>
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
            <p class="hint">{ts.noCommander}</p>
          {/each}
        </div>
      {/if}
    {/if}
  </section>
{/snippet}

{#snippet play()}
  <section class="panel glass">
    <h2><Swords size={18} /> {ts.sections.play}</h2>
    <div class="setting stack">
      <span><strong>{ts.startLife}</strong><small>{ts.startLifeSub}</small></span>
      <div class="segs">
        {@render seg(otherLife ? -1 : prefs.startLife, [[20, "20"], [30, "30"], [40, "40"], [-1, t.common.other]], (v) => (prefs.startLife = v === -1 ? 25 : v), ts.startLife)}
        {#if otherLife}<input class="life" type="number" min="1" max="999" bind:value={prefs.startLife} aria-label={ts.startLife} />{/if}
      </div>
    </div>
    <label class="setting">
      <span><strong>{ts.keepOn}</strong><small>{ts.keepOnSub}</small></span>
      <input class="toggle" type="checkbox" role="switch" bind:checked={prefs.keepAwake} />
    </label>
  </section>
{/snippet}

{#snippet proxies()}
  <section class="panel glass">
    <h2><Printer size={18} /> {ts.sections.proxies}</h2>
    <label class="setting">
      <span><strong>{ts.proxyLang}</strong><small>{ts.proxyLangSub}</small></span>
      <select bind:value={prefs.proxyLang}>
        {#each PROXY_LANGS as l (l)}<option value={l}>{LANG_NAMES[l] ?? l.toUpperCase()}</option>{/each}
      </select>
    </label>
  </section>
{/snippet}

{#snippet profile()}
  <section class="panel glass">
    <h2><UserRound size={18} /> {ts.sections.profile}</h2>
    <p class="hint">{ts.profileHint}</p>
    <form class="inline" onsubmit={(e) => (e.preventDefault(), saveMe())}>
      <input bind:value={meName} placeholder={ts.yourNamePh} autocapitalize="words" oninput={() => (meMsg = "")} />
      <button type="submit" disabled={!meName.trim()}>{meId ? t.common.save : ts.createProfile}</button>
    </form>
    {#if meMsg}<p class="hint">{meMsg}</p>{/if}
  </section>
{/snippet}

{#snippet importPanel()}
  <section class="panel glass">
    <h2><Download size={18} /> {ts.sections.import}</h2>
    <button class="link-row" onclick={() => (page = "import")}>
      <span><strong>{ts.importDeckOrBox}</strong><small>{ts.sub.importWhat}</small></span>
      <ChevronRight size={18} />
    </button>
  </section>
{/snippet}

{#snippet syncPanel()}
    <section class="panel glass">
      <h2><RefreshCw size={18} /> {ts.sections.sync}</h2>

      {#if sync.needsChoice !== null}
        <div class="choice">
          <p>
            <strong>{ts.firstSync}</strong>{ts.firstSyncText(sync.needsChoice)}
          </p>
          <button class="primary" disabled={sync.running} onclick={() => sync.run("replace")}>
            {ts.replaceWithServer}
          </button>
          <p class="hint">{ts.replaceHint}</p>
          <button disabled={sync.running} onclick={() => sync.run("merge")}>{ts.keepBoth}</button>
          <p class="hint">{ts.keepBothHint}</p>
        </div>
      {/if}

      <div class="setting">
        <span>
          <strong>{sync.running ? t.sync.syncing : ts.syncTitle}</strong>
          {#if st}<small>{ts.lastSyncLine(when(st.last_sync_at, true), st.pending)}</small>{/if}
        </span>
        <button class="primary" disabled={sync.running || !st?.url || !st?.has_token} onclick={() => sync.run()}>
          {sync.running ? t.sync.syncing : ts.syncNow}
        </button>
      </div>
      {#if sync.error}<p class="error">{sync.error}</p>{/if}
      {#if sync.last?.result === "done" && sync.last.skipped.length}
        <p class="warn">{ts.leftOut(sync.last.skipped.join("; "))}</p>
      {/if}

      <h3>{ts.server}</h3>
      <p class="hint">{ts.serverHint}</p>
      <div class="fields">
        <label>{ts.address} <input bind:value={url} placeholder="https://sync.example.com" autocapitalize="off" spellcheck="false" /></label>
        <label>
          {ts.token}
          <input
            type="password"
            bind:value={token}
            placeholder={st?.has_token ? ts.tokenSaved : ts.tokenFrom}
            autocapitalize="off"
            spellcheck="false"
          />
        </label>
        <label>{ts.deviceName} <input bind:value={deviceName} placeholder={ts.devicePh} /></label>
      </div>
      <div class="buttons">
        <button onclick={save}>{t.common.save}</button>
        <button disabled={!st?.url || !st?.has_token} onclick={test}>{ts.testConnection}</button>
      </div>
      {#if syncMsg}<p class="hint">{syncMsg}</p>{/if}

      <h3>{ts.conflicts} {#if sync.conflicts}<span class="badge">{ts.newCount(sync.conflicts)}</span>{/if}</h3>
      {#if conflicts.length === 0}
        <p class="hint">{ts.noConflicts}</p>
      {:else}
        <ul class="conflicts">
          {#each conflicts as c (c.id)}
            <li class:new={!c.seen}><small>{when(c.at, true)}</small> {c.summary}</li>
          {/each}
        </ul>
        {#if sync.conflicts}<button onclick={seen}>{ts.markRead}</button>{/if}
      {/if}
    </section>
{/snippet}

{#snippet backup()}
  <section class="panel glass">
    <h2><Archive size={18} /> {ts.sections.backup}</h2>
    <div class="setting">
      <span>
        <strong>{ts.exportBackup}</strong>
        <small>{ts.exportSub}</small>
      </span>
      <button onclick={doExport}>{ts.export}</button>
    </div>
    <div class="setting">
      <span><strong>{ts.restoreBackup}</strong><small>{ts.restoreSub(sync.enabled)}</small></span>
      <label class="pick">
        {ts.chooseFile}
        <input type="file" accept=".json,application/json" onchange={pickBackup} disabled={busy} />
      </label>
    </div>
    {#if restoreText !== null}
      <div class="choice">
        <p>
          {ts.restoreAsk} <strong>{restoreName}</strong>{ts.restoreIt}<strong>{ts.restoreReplaces}</strong>{ts.restoreQ(sync.enabled)}
        </p>
        <div class="buttons">
          <button class="danger" disabled={busy} onclick={doRestore}>{ts.replaceEverything}</button>
          <button disabled={busy} onclick={() => (restoreText = null)}>{t.common.cancel}</button>
        </div>
      </div>
    {/if}
    {#if backupMsg}<p class="hint">{backupMsg}</p>{/if}
  </section>
{/snippet}

{#snippet data()}
  <section class="panel glass">
    <h2><HardDrive size={18} /> {ts.sections.data}</h2>
    <p class="hint">{ts.dataHint}</p>
    <div class="setting">
      <span><strong>{ts.cardData}</strong><small>{storage ? ts.cardDataSub(storage.cards.toLocaleString(locale), storage.printings.toLocaleString(locale)) : "…"}</small></span>
      <button disabled={dataBusy} onclick={() => dataTask(async () => { const r = await refreshCardData(1); return ts.checkedUpdated(r.checked, r.updated); })}>{ts.updateNow}</button>
    </div>
    <div class="setting">
      <span><strong>{ts.cardLists}</strong><small>{ts.cardListsSub(storage ? ago(storage.lists_at) : "…")}</small></span>
      <button disabled={dataBusy} onclick={() => dataTask(async () => { const r = await refreshCardLists(true); return ts.listsUpdated(r.refreshed.length); })}>{ts.updateNow}</button>
    </div>
    {#if lang === "fr"}
      <div class="setting">
        <span
          ><strong>{ts.frenchNames}</strong><small
            >{frStatus ? ts.frenchNamesSub(frStatus.french, frStatus.none, frStatus.waiting) : "…"}{frenchWork.running ? ts.frenchRunning : ""}{frenchWork.error ? ` · ${frenchWork.error}` : ""}</small
          ></span
        >
        <button disabled={frenchWork.running} onclick={() => void refreshFrench()}>{ts.updateNow}</button>
      </div>
    {/if}
    <div class="setting">
      <span><strong>{ts.pictures}</strong><small>{storage ? ts.picturesSub(storage.image_files.toLocaleString(locale), storage.image_megabytes) : "…"}{ts.picturesTail}</small></span>
      <button disabled={dataBusy} onclick={() => dataTask(async () => ts.picturesDeleted(await clearCache("images")))}>{t.common.clear}</button>
    </div>
    <div class="setting">
      <span><strong>{ts.web}</strong><small>{storage ? ts.webSub(storage.web_entries, storage.web_megabytes) : "…"}{ts.webTail}</small></span>
      <button disabled={dataBusy} onclick={() => dataTask(async () => ts.answersDeleted(await clearCache("web")))}>{t.common.clear}</button>
    </div>
    {#if dataMsg}<p class="hint" role="status">{dataMsg}</p>{/if}
  </section>
{/snippet}

{#snippet about()}
  <section class="panel glass">
    <h2><Info size={18} /> {ts.sections.about}</h2>
    {#if info}<p><strong>Khonsu : MTG Commander Deckbuilder</strong></p>
    <p>{ts.versionLine(info.version, info.platform, sync.enabled)}</p>{/if}
    {#if info?.platform === "linux"}
      <div class="setting">
        <span><strong>{ts.graphics}</strong><small>{graphicsMsg || ts.graphicsSub}</small></span>
        <button onclick={() => graphicsReport().catch((e) => (graphicsMsg = String(e)))}>{ts.graphicsOpen}</button>
      </div>
    {/if}
    <p class="hint">{ts.licence}</p>
    <p class="hint">{ts.sources}</p>
    <p class="hint">{ts.fanContent}</p>
  </section>
{/snippet}

<style>
  /* As tall as the screen, so a swipe back works below a short page too. */
  .view,
  .settings:not(.wide) {
    min-height: 75vh;
  }
  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-bottom: 12px;
    border-radius: var(--r-pill);
  }
  .view {
    max-width: 44rem;
    margin: 0 auto;
  }
  .settings {
    max-width: 44rem;
    margin: 0 auto;
  }
  /* Tablet and PC: the list on the left (stays in view), the section on the right. */
  .settings.wide {
    max-width: 72rem;
    display: grid;
    grid-template-columns: minmax(220px, 280px) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .settings.wide .list {
    position: sticky;
    top: 0;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .srow {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 12px 14px;
    border-radius: calc(18px * var(--rp));
    text-align: left;
    background: var(--glass);
    border: 1px solid var(--edge);
  }
  .wide .srow {
    padding: 8px 12px;
    border-radius: calc(16px * var(--rp));
  }
  .wide .sicon {
    width: 32px;
    height: 32px;
  }
  .srow.on {
    border-color: color-mix(in srgb, var(--a1) 60%, transparent);
    background: color-mix(in srgb, var(--a1) 16%, var(--glass));
  }
  .sicon {
    flex: none;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: calc(12px * var(--rs));
    color: var(--soft-text);
    background: color-mix(in srgb, var(--a1) 14%, transparent);
  }
  .stext {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .stext small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .detail {
    min-width: 0;
  }
  /* A setting whose controls need the whole width: text above, controls under it. */
  .setting.stack {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
  }
  /* Phone: a row's choices go under its text and share the width (they would run off the edge). */
  .settings:not(.wide) .setting:has(> .seg) {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
  }
  .settings:not(.wide) .setting > .seg,
  .settings:not(.wide) .segs > .seg {
    flex: 1 1 auto;
  }
  .settings:not(.wide) .seg button {
    flex: 1;
    padding-inline: 8px;
    white-space: nowrap;
  }
  .setting.tall {
    flex-direction: column;
    align-items: stretch;
    gap: 10px;
  }
  .designs {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(98px, 1fr));
    gap: 10px;
  }
  .designs h4 {
    grid-column: 1 / -1;
    margin: 6px 0 0;
    font-size: 14px;
  }
  .designs h4 small {
    font-weight: 400;
  }
  .designs button {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    border: 1px solid var(--line-strong);
    border-radius: 12px;
    background: var(--bg);
    color: var(--text);
    font-family: var(--font);
    text-align: left;
  }
  .designs button.on {
    outline: 3px solid var(--a1);
    outline-offset: 2px;
  }
  .designs b {
    font-size: 14px;
    font-weight: 600;
  }
  .sample {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 5px;
  }
  .sample i {
    height: 14px;
    border-radius: min(var(--r-pill), 7px);
    background: var(--glass-strong);
  }
  .sample i:first-child {
    grid-column: 1 / -1;
    height: 24px;
    border-radius: calc(7px * var(--rs));
    background: var(--glass);
  }
  .sample i:last-child {
    background: var(--fill);
  }
  .segs {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .life {
    width: 6rem;
  }
  select {
    flex: none;
    max-width: 50%;
    background: var(--surface, rgba(255, 255, 255, 0.04));
    color: inherit;
    border: 1px solid var(--edge);
    border-radius: calc(12px * var(--rs));
    padding: 9px 12px;
    font: inherit;
  }
  select option {
    color: #000;
  }
  .panel {
    padding: 16px 18px;
    border-radius: calc(22px * var(--rp));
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
    border-radius: calc(16px * var(--rp));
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
    border-radius: calc(12px * var(--rs));
    padding: 10px 12px;
    font: inherit;
  }
  /* A switch drawn from the checkbox. */
  .toggle {
    appearance: none;
    flex: none;
    width: 46px;
    height: 28px;
    margin: 0;
    border-radius: var(--r-pill);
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
    background: var(--accent-fill);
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
    border-radius: calc(14px * var(--rp));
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
    border-radius: calc(14px * var(--rp));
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
    border-radius: var(--r-pill);
    padding: 8px 16px;
  }
  button:disabled {
    opacity: 0.5;
  }
  button.primary {
    background: var(--fill);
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
    border-radius: calc(16px * var(--rp));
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
    border-radius: var(--r-pill);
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
    background: var(--f1);
    color: var(--on-accent);
    border-radius: calc(9px * var(--rs));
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
