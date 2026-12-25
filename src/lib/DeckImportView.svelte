<script lang="ts">
  // Importing a deck (round 42, OPEN-QUESTIONS item 28): one full screen, opened by the Decks tab's
  // "+ Import a deck", Settings › Import and a deck's ⋯ › Import into this deck.
  // 1. The list: a link (Archidekt, Moxfield, EDHREC), a pasted list or a file; into a new deck or one of yours.
  // 2. The check: the commander's art, what you own (boxes / other decks / missing and its price), "Is this
  //    deck built?" (a plan by default for a link or a paste, built for a file), the lines to check
  //    (names corrected, lines not found), the commander, and the cards as pictures by type.
  //    Into one of your decks: what is added, taken out (their real copies go to a box chosen for each,
  //    or stay in the deck) and unchanged; or "Only add new cards" (DeckAddImport).
  // Phone: one step after the other. Tablet and PC: three columns (the list, the cards, the check).
  import { onMount, untrack } from "svelte";
  import { t } from "$lib/i18n";
  import { cn } from "$lib/cardnames.svelte";
  import {
    applyDeckImport,
    applyDeckUpdate,
    canPair,
    cardImage,
    keep,
    listLocations,
    nameFromFile,
    previewDeckImport,
    previewDeckUpdate,
    readDeckLink,
    remember,
    searchCards,
    type DeckDiff,
    type DeckPreview,
    type LinkedDeck,
    type LocationSummary,
    type PreviewLine,
    type Suggestion,
  } from "$lib/api";
  import { portal } from "$lib/portal";
  import { backable } from "$lib/back";
  import { swipeBack } from "$lib/pager";
  import { screen } from "$lib/size.svelte";
  import { euros } from "$lib/euros";
  import { showCommander, theme } from "$lib/theme.svelte";
  import { plural, typeGroup } from "$lib/grouping";
  import Sheet from "$lib/Sheet.svelte";
  import DeckAddImport from "$lib/DeckAddImport.svelte";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import LinkIcon from "@lucide/svelte/icons/link";
  import ClipboardPaste from "@lucide/svelte/icons/clipboard-paste";
  import FileUp from "@lucide/svelte/icons/file-up";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import CircleAlert from "@lucide/svelte/icons/circle-alert";
  import Crown from "@lucide/svelte/icons/crown";
  import Package from "@lucide/svelte/icons/package";
  import Layers from "@lucide/svelte/icons/layers";
  import X from "@lucide/svelte/icons/x";
  import Plus from "@lucide/svelte/icons/plus";
  import Minus from "@lucide/svelte/icons/minus";
  import Search from "@lucide/svelte/icons/search";
  import ArrowRight from "@lucide/svelte/icons/arrow-right";
  import Pencil from "@lucide/svelte/icons/pencil";

  const ti = t.importDeck;

  let {
    deckId = null,
    onclose,
  }: {
    /** Opened from a deck: that deck is the one imported into. */
    deckId?: number | null;
    /** `done`: what happened, and the deck to show (created or updated); nothing when left without importing. */
    onclose: (done?: { message: string; deckId: number | null }) => void;
  } = $props();

  type Source = "link" | "paste" | "file";
  // svelte-ignore state_referenced_locally
  let source = $state<Source>(deckId === null ? remember("importDeckSource", "link") : "paste");
  $effect(() => keep("importDeckSource", source));

  let url = $state("");
  let linked = $state<LinkedDeck | null>(null);
  let pasteText = $state("");
  let files = $state<{ name: string; text: string }[]>([]);
  let dragging = $state(false);

  let decks = $state<LocationSummary[]>([]);
  let boxes = $state<LocationSummary[]>([]);
  // svelte-ignore state_referenced_locally
  let target = $state<"new" | number>(deckId ?? "new");
  let mode = $state<"update" | "add">("update");

  /** The list being checked, as it was when checked (corrections are made in it). */
  let text = $state("");
  let name = $state("");
  let nameTouched = $state(false);
  let crowned = $state<number[] | null>(null);
  let preview = $state<DeckPreview | null>(null);
  let diff = $state<DeckDiff | null>(null);
  let physical = $state(false);
  let wish = $state(true);
  /** For each card taken out with real copies in the deck: "" (not chosen yet), "stay", or a box id. */
  let removedTo = $state<Record<string, string>>({});
  let step = $state<"source" | "check">("source");
  let busy = $state("");
  let error = $state("");
  let sheet = $state<null | "lines" | "crown">(null);
  let showAllCrowns = $state(false);

  const existing = $derived(target === "new" ? null : (decks.find((d) => d.id === target) ?? null));
  const wide = $derived(screen.wide);

  onMount(async () => {
    const all = await listLocations();
    decks = all.filter((l) => l.kind === "deck");
    boxes = all.filter((l) => l.kind === "box");
  });

  // The commander's colours while the screen is open; the screen under it gets its own back afterwards.
  const before = { art: theme.screenArt, accent: theme.screenAccent };
  onMount(() => () => showCommander(before.art, before.accent));
  const commanders = $derived((preview?.lines ?? []).filter((l) => l.board === "commander"));
  const heroArt = $derived(commanders[0]?.scryfall_id ?? null);
  $effect(() => {
    const art = heroArt;
    untrack(() => showCommander(art ?? before.art, art ? null : before.accent));
  });

  // ---------- The list ----------

  /** What a pasted list looks like, read in the interface while typing (the real check is Rust's). */
  function glance(s: string): { n: number; cmd: string | null; name: string | null } {
    let section = "deck";
    let n = 0;
    let cmd: string | null = null;
    let listName: string | null = null;
    for (const raw of s.split(/\r?\n/)) {
      const line = raw.trim();
      if (!line || line.startsWith("//") || line.startsWith("#")) continue;
      const head = /^(about|commanders?|deck|main ?deck|mainboard|sideboard|maybeboard|maybe|considering|companion|tokens?)\s*:?$/i.exec(line);
      if (head) {
        section = head[1].toLowerCase();
        continue;
      }
      if (section === "about") {
        const m = /^name\s+(.+)$/i.exec(line);
        if (m) listName = m[1].trim();
        continue;
      }
      const card = /^(?:SB:\s*)?(\d+)\s*x?\s+(.+)$/i.exec(line);
      if (!card || /^(sideboard|maybeboard|maybe|considering|tokens?)$/.test(section) || line.startsWith("SB:")) continue;
      n += Number(card[1]);
      const cardName = card[2].replace(/\s*\(.*$/, "").replace(/\s*\*[A-Z]+\*.*$/, "").replace(/\s*\[.*$/, "").trim();
      if (/^commanders?$/.test(section) || /\[commander/i.test(card[2]) || /\*CMDR\*/.test(card[2])) cmd ??= cardName;
    }
    return { n, cmd, name: listName };
  }

  const isLink = (s: string) => /^\s*(https?:\/\/|www\.)\S+\s*$/i.test(s);
  const pasted = $derived(glance(pasteText));
  const current = $derived(source === "link" ? (linked?.text ?? "") : source === "paste" ? pasteText : (files[0]?.text ?? ""));
  const several = $derived(source === "file" && files.length > 1 && target === "new");
  const cardsSeen = $derived(source === "link" ? (linked?.cards ?? 0) : source === "paste" ? pasted.n : glance(current).n);

  async function readLink() {
    if (!url.trim()) return;
    busy = ti.reading;
    error = "";
    linked = null;
    try {
      linked = await readDeckLink(url.trim());
    } catch (e) {
      error = String(e);
    } finally {
      busy = "";
    }
  }

  function onPasteText() {
    // A link pasted into the list box: read it as a link.
    if (isLink(pasteText)) {
      url = pasteText.trim();
      pasteText = "";
      source = "link";
      void readLink();
    }
  }

  async function takeFiles(list: FileList | File[] | null | undefined) {
    const chosen = [...(list ?? [])];
    if (!chosen.length) return;
    files = await Promise.all(chosen.map(async (f) => ({ name: f.name, text: await f.text() })));
    source = "file";
    // A file is the list of a deck you have built (ManaBox, MTG Arena): its cards are in it.
    physical = true;
  }

  function pickFiles(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    void takeFiles(input.files).then(() => (input.value = ""));
  }

  function drop(e: DragEvent) {
    e.preventDefault();
    dragging = false;
    if (e.dataTransfer?.files.length) void takeFiles(e.dataTransfer.files);
    else {
      const s = e.dataTransfer?.getData("text/plain") ?? "";
      if (s) takeText(s);
    }
  }

  /** Ctrl V on the screen (outside a field), or text dropped: a link or a list. */
  function takeText(s: string) {
    if (isLink(s)) {
      source = "link";
      url = s.trim();
      void readLink();
    } else {
      source = "paste";
      pasteText = s;
    }
  }

  // ---------- The check ----------

  function suggestedName(): string {
    return glance(text).name ?? (source === "link" ? linked?.name : null) ?? (source === "file" && files[0] ? nameFromFile(files[0].name) : null) ?? ti.defaultName;
  }

  async function check(again = false) {
    if (!again) {
      text = current;
      crowned = null;
      removedTo = {};
      if (!nameTouched) name = suggestedName();
      physical = source === "file";
    }
    if (!text.trim()) return;
    busy = ti.checking;
    error = "";
    try {
      if (existing) {
        const up = await previewDeckUpdate(existing.id, text, crowned);
        preview = up.preview;
        diff = up.diff;
        const next: Record<string, string> = {};
        for (const r of up.diff.removed) if (r.owned.here > 0) next[r.oracle_id] = removedTo[r.oracle_id] ?? "";
        removedTo = next;
      } else {
        preview = await previewDeckImport(name.trim() || ti.defaultName, text, crowned);
        diff = null;
      }
      step = "check";
    } catch (e) {
      error = String(e);
    } finally {
      busy = "";
    }
  }

  async function checkSeveral() {
    busy = ti.checking;
    error = "";
    const done: string[] = [];
    try {
      for (const f of files) {
        await applyDeckImport(nameFromFile(f.name), f.text, null, true);
        done.push(nameFromFile(f.name));
      }
      onclose({ message: ti.createdN(done.length), deckId: null });
    } catch (e) {
      error = `${done.length ? ti.createdN(done.length) + " " : ""}${String(e)}`;
    } finally {
      busy = "";
    }
  }

  async function rename() {
    nameTouched = true;
    if (preview && !existing) await check(true);
  }

  /** Where a card of the list is, for its picture's label. */
  function status(l: PreviewLine): { cls: string; text: string } {
    if (l.type_line.startsWith("Basic ")) return { cls: "basic", text: ti.basic };
    if (existing && l.here >= l.qty) return { cls: "here", text: ti.hereTag };
    if (l.in_boxes) return { cls: "box", text: l.place ?? ti.inBoxes };
    if (l.in_decks) return { cls: "deck", text: l.place ?? ti.inDecks };
    return { cls: "miss", text: ti.missingTag };
  }

  const tally = $derived.by(() => {
    let inBoxes = 0,
      inDecks = 0,
      missing = 0,
      here = 0;
    for (const l of preview?.lines ?? []) {
      if (l.board === "maybe" || l.type_line.startsWith("Basic ")) continue;
      const h = Math.min(l.qty, l.here);
      const b = Math.min(l.qty - h, l.in_boxes);
      const d = Math.min(l.qty - h - b, l.in_decks);
      here += h;
      inBoxes += b;
      inDecks += d;
      missing += l.qty - h - b - d;
    }
    return { inBoxes, inDecks, missing, here };
  });

  const ORDER = ["Creature", "Planeswalker", "Instant", "Sorcery", "Artifact", "Enchantment", "Battle", "Land", "Other"];
  const groupOf = (l: PreviewLine) => (/\bLand\b/.test(l.type_line.split(" // ")[0]) && !/\bCreature\b/.test(l.type_line.split(" // ")[0]) ? "Land" : typeGroup(l.type_line));
  const groups = $derived.by(() => {
    const lines = (preview?.lines ?? []).filter((l) => l.board === "main");
    const out: { key: string; label: string; count: number; lines: PreviewLine[] }[] = [];
    for (const g of ORDER) {
      const ls = lines.filter((l) => groupOf(l) === g).sort((a, b) => a.name.localeCompare(b.name));
      if (ls.length) out.push({ key: g, label: plural(g), count: ls.reduce((n, l) => n + l.qty, 0), lines: ls });
    }
    const maybe = (preview?.lines ?? []).filter((l) => l.board === "maybe");
    if (maybe.length) out.push({ key: "maybe", label: ti.maybeboard, count: maybe.reduce((n, l) => n + l.qty, 0), lines: maybe });
    return out;
  });

  // ---------- Lines to check ----------

  const corrected = $derived((preview?.lines ?? []).filter((l) => l.corrected_from));
  const notFound = $derived(preview?.not_found ?? []);
  const toCheck = $derived(corrected.length + notFound.length);
  /** The line whose card is being searched ("Other card…" or a line not found), its search and results. */
  let fixing = $state<number | null>(null);
  let query = $state("");
  let found = $state<Suggestion[]>([]);
  let searching = $state(false);
  let searchTimer: ReturnType<typeof setTimeout> | undefined;

  function startFix(line: number, q: string) {
    fixing = line;
    query = q;
    found = [];
    void runSearch();
  }

  function runSearch() {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(async () => {
      const q = query.trim();
      if (q.length < 2) return void (found = []);
      searching = true;
      try {
        found = (await searchCards(q, "WUBRG")).slice(0, 8);
      } catch {
        found = [];
      } finally {
        searching = false;
      }
    }, 350);
  }

  const lines = () => text.split(/\r?\n/);

  /** Writes the chosen card on that line of the list (same quantity and section), then checks again. */
  async function useCard(line: number, cardName: string) {
    const all = lines();
    const qty = /^\s*(?:SB:\s*)?(\d+)/i.exec(all[line - 1] ?? "")?.[1] ?? "1";
    all[line - 1] = `${qty} ${cardName}`;
    text = all.join("\n");
    fixing = null;
    await check(true);
  }

  /** Leaves a line out (emptied, so the other lines keep their numbers). */
  async function leaveOut(line: number) {
    const all = lines();
    all[line - 1] = "";
    text = all.join("\n");
    if (crowned) crowned = crowned.filter((l) => l !== line);
    fixing = null;
    await check(true);
  }

  // ---------- The commander ----------

  async function crown(line: number) {
    const p = preview;
    if (!p) return;
    const now = crowned ?? p.lines.filter((l) => l.board === "commander").map((l) => l.line);
    if (now.includes(line)) crowned = now.filter((l) => l !== line);
    else {
      const idOf = (n: number) => p.lines.find((l) => l.line === n)?.scryfall_id ?? "";
      const both = now.length === 1 && (await canPair(idOf(now[0]), idOf(line)).catch(() => false));
      crowned = both ? [now[0], line] : [line];
    }
    await check(true);
  }

  const crownable = $derived(
    (preview?.lines ?? []).filter((l) => l.board !== "maybe" && (showAllCrowns || l.can_lead || l.board === "commander")),
  );

  // ---------- Updating one of your decks ----------

  const addedQty = $derived((diff?.added ?? []).reduce((n, c) => n + c.qty, 0));
  const removedQty = $derived((diff?.removed ?? []).reduce((n, c) => n + c.qty, 0));
  const undecided = $derived(Object.values(removedTo).some((v) => v === ""));

  function setAll(e: Event) {
    const v = (e.currentTarget as HTMLSelectElement).value;
    if (!v) return;
    for (const k of Object.keys(removedTo)) removedTo[k] = v;
  }

  // ---------- Import ----------

  const ready = $derived(
    !busy &&
      !!preview &&
      (existing ? mode === "update" && addedQty + removedQty > 0 && !undecided : !!name.trim()),
  );

  const mainLabel = $derived.by(() => {
    if (step === "source" || !preview) return several ? ti.createN(files.length) : ti.checkN(cardsSeen);
    if (existing) return undecided ? ti.chooseEach : ti.updateBtn(existing.name, addedQty, removedQty);
    return ti.create(name.trim() || ti.defaultName);
  });

  async function run() {
    if (!preview) return;
    busy = ti.checking;
    error = "";
    try {
      if (existing) {
        const removed = Object.entries(removedTo).map(([oracle_id, v]) => ({ oracle_id, to_box: v === "stay" ? null : Number(v) }));
        await applyDeckUpdate(existing.id, text, crowned, removed);
        onclose({ message: ti.updated(existing.name), deckId: existing.id });
      } else {
        const deckName = name.trim() || ti.defaultName;
        const list = await applyDeckImport(deckName, text, crowned, physical, wish && !physical && tally.missing > 0);
        const id = list.find((l) => l.kind === "deck" && l.name === deckName)?.id ?? null;
        onclose({ message: ti.created(deckName), deckId: id });
      }
    } catch (e) {
      error = String(e);
    } finally {
      busy = "";
    }
  }

  function main() {
    if (busy) return;
    if (several) return void checkSeveral();
    if (step === "source" || (wide && preview && text !== current)) return void check();
    if (ready) void run();
  }

  const canMain = $derived(
    !busy && (step === "source" || (wide && text !== current) ? (several || !!current.trim()) : ready),
  );

  // Changing where the list goes, or the list itself on the PC, checks it again.
  function retarget(v: "new" | number) {
    target = v;
    mode = "update";
    if (preview) void check();
  }

  // ---------- Back, keys ----------

  function back() {
    if (step === "check" && !wide && deckId === null) {
      step = "source";
      return true;
    }
    if (step === "check" && !wide && deckId !== null && current !== text) {
      step = "source";
      return true;
    }
    onclose();
  }

  onMount(() => backable(() => back()));

  function onkey(e: KeyboardEvent) {
    if (sheet) return;
    const field = (e.target as HTMLElement | null)?.closest("input, textarea, select");
    if (e.key === "Escape" && !field) {
      e.preventDefault();
      back();
    } else if (e.key === "Enter" && !field && canMain) {
      e.preventDefault();
      main();
    }
  }

  function onpaste(e: ClipboardEvent) {
    if (sheet || (e.target as HTMLElement | null)?.closest("input, textarea")) return;
    const s = e.clipboardData?.getData("text/plain") ?? "";
    if (s.trim()) {
      e.preventDefault();
      takeText(s);
    }
  }
</script>

<svelte:window onkeydown={onkey} onpaste={onpaste} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="layer"
  class:wide
  class:dragging
  use:portal
  use:swipeBack={back}
  ondragover={(e) => (e.preventDefault(), (dragging = true))}
  ondragleave={(e) => e.target === e.currentTarget && (dragging = false)}
  ondrop={drop}
  role="dialog"
  tabindex="-1"
  aria-modal="true"
  aria-label={ti.title}
>
  {#if heroArt && (wide || step === "check")}
    <div class="hero" class:side={wide} style:background-image="url({cardImage(heroArt, 'art_crop')})"></div>
  {/if}

  <!-- 1. The list -->
  {#if wide || step === "source"}
    <section class="src">
      <header>
        <button class="round" onclick={() => onclose()} aria-label={t.common.close}><ChevronLeft size={20} /></button>
        <div class="tt">
          <b>{existing && deckId !== null ? ti.updateTitle(existing.name) : ti.title}</b>
          <small>{ti.sub}</small>
        </div>
      </header>

      <div class="seg big">
        <button class:on={source === "link"} onclick={() => (source = "link")}><LinkIcon size={15} /> {ti.link}</button>
        <button class:on={source === "paste"} onclick={() => (source = "paste")}><ClipboardPaste size={15} /> {ti.paste}</button>
        <button class:on={source === "file"} onclick={() => (source = "file")}><FileUp size={15} /> {ti.file}</button>
      </div>

      {#if source === "link"}
        <form class="input" onsubmit={(e) => (e.preventDefault(), readLink())}>
          <LinkIcon size={17} />
          <input
            bind:value={url}
            placeholder={ti.linkPh}
            inputmode="url"
            autocapitalize="off"
            autocomplete="off"
            spellcheck="false"
            onpaste={() => setTimeout(() => isLink(url) && readLink())}
          />
          {#if url}<button type="button" class="clear" onclick={() => ((url = ""), (linked = null))} aria-label={t.common.close}><X size={16} /></button>{/if}
          <button type="submit" class="pill" disabled={!url.trim() || !!busy}>{ti.read}</button>
        </form>
        {#if linked}
          <div class="found"><CircleCheck size={16} /><span><b>{linked.name}</b> · {ti.fromSite(linked.source, linked.cards, linked.maybe)}</span></div>
        {:else}
          <div class="lpanel sites">
            <div class="muted small">{ti.sitesTitle}</div>
            {#each ti.sites as [letter, site, what], i (site)}
              <div class="site">
                <span class="lg" style:background={["#1f6feb", "#7b4bd6", "#2b6e4f", "var(--faint)"][i]}>{letter}</span>
                <div class="t">{site}<small>{what}</small></div>
              </div>
            {/each}
          </div>
        {/if}
      {:else if source === "paste"}
        <textarea class="list" bind:value={pasteText} placeholder={ti.pastePh} spellcheck="false" oninput={onPasteText}></textarea>
        {#if pasted.n}
          <div class="found"><CircleCheck size={16} /><span>{ti.seen(pasted.n, pasted.cmd, pasted.name)}</span></div>
        {/if}
        <p class="lnote">{ti.pasteHelp}</p>
      {:else}
        <label class="drop">
          <FileUp size={26} />
          <b>{ti.chooseFile}</b>
          <small class="muted">{ti.dropHere}</small>
          <input type="file" multiple={target === "new"} onchange={pickFiles} />
        </label>
        {#if files.length}
          <div class="found"><CircleCheck size={16} /><span>{files.length > 1 ? ti.files(files.length) : files[0].name} · {ti.nCards(cardsSeen)}</span></div>
          {#if files.length > 1}<ul class="flist">{#each files as f (f.name)}<li>{nameFromFile(f.name)}</li>{/each}</ul>{/if}
        {/if}
        <p class="lnote">{ti.fileKinds}</p>
      {/if}

      {#if deckId === null}
        <div class="lpanel into">
          <div class="muted small">{ti.into}</div>
          <div class="seg">
            <button class:on={target === "new"} onclick={() => retarget("new")}>{ti.newDeck}</button>
            <button class:on={target !== "new"} onclick={() => decks.length && retarget(decks[0].id)} disabled={!decks.length}>{ti.myDeck}</button>
          </div>
          {#if target !== "new"}
            <select value={target} onchange={(e) => retarget(Number((e.currentTarget as HTMLSelectElement).value))} aria-label={ti.whichDeck}>
              {#each decks as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
            </select>
          {/if}
        </div>
      {/if}

      {#if wide}
        <div class="keys">
          {#each ti.keys as [k, what] (k)}<span><kbd>{k}</kbd> {what}</span>{/each}
        </div>
      {/if}
      {#if error && (step === "source" || wide)}<p class="error">{error}</p>{/if}
    </section>
  {/if}

  <!-- 2. The check -->
  {#if wide || step === "check"}
    <section class="side">
      {#if !wide}
        <header class="over">
          <button class="round" onclick={back} aria-label={t.common.close}><ChevronLeft size={20} /></button>
        </header>
      {/if}
      {#if preview}
        <div class="title" class:on-art={!!heroArt}>
          {#if existing}
            <h1>{existing.name}</h1>
          {:else}
            <label class="name">
              <input bind:value={name} onchange={rename} aria-label={ti.deckName} />
              <Pencil size={16} />
            </label>
          {/if}
          <p>
            {existing ? ti.updateTitle(existing.name) : ti.newDeckSub} · {ti.from(source === "link" && linked ? linked.source : ti.sourceNames[source])} · {ti.nCards(preview.total_cards)}
          </p>
        </div>

        {#if !existing && preview.exists}
          <p class="lnote warn">
            {ti.exists}
            <button onclick={() => retarget(decks.find((d) => d.name === name.trim())?.id ?? "new")}>{ti.updateInstead}</button>
          </p>
        {/if}

        {#if existing && diff}
          <div class="seg">
            <button class:on={mode === "update"} onclick={() => (mode = "update")}>{ti.updateList}</button>
            <button class:on={mode === "add"} onclick={() => (mode = "add")}>{ti.onlyAdd}</button>
          </div>
        {/if}

        {#if existing && diff && mode === "add"}
          {#key text}
            <div class="lpanel"><DeckAddImport deckId={existing.id} initial={text} ondone={(m) => onclose({ message: m, deckId: existing.id })} /></div>
          {/key}
        {:else}
          {#if existing && diff}
            <div class="lpanel stats">
              <div><b class="ok">+{addedQty}</b><small>{ti.added}</small></div>
              <div><b class="bad">−{removedQty}</b><small>{ti.takenOut}</small></div>
              <div><b>{diff.unchanged}</b><small>{ti.unchanged}</small></div>
            </div>
          {:else}
            {@const all = tally.inBoxes + tally.inDecks + tally.missing || 1}
            <div class="lpanel">
              <div class="stats">
                <div><b class="box">{tally.inBoxes}</b><small>{ti.inBoxes}</small></div>
                <div><b class="deck">{tally.inDecks}</b><small>{ti.inDecks}</small></div>
                <div><b class="bad">{tally.missing}</b><small>{ti.missing}{preview.missing_price ? ` · ≈ ${euros(preview.missing_price)}` : ""}</small></div>
              </div>
              <div class="obar">
                <i style:flex={tally.inBoxes / all} class="box"></i><i style:flex={tally.inDecks / all} class="deck"></i><i style:flex={tally.missing / all} class="bad"></i>
              </div>
            </div>

            <div class="lpanel">
              <b class="q">{ti.built}</b>
              <div class="seg">
                <button class:on={!physical} onclick={() => (physical = false)}>{ti.plan}</button>
                <button class:on={physical} onclick={() => (physical = true)}>{ti.isBuilt}</button>
              </div>
              <p class="lnote">{physical ? ti.builtHelp : ti.planHelp}</p>
              {#if !physical && tally.missing}
                <label class="trow"><span>{ti.wish(tally.missing)}</span><input type="checkbox" class="toggle" bind:checked={wish} /></label>
              {/if}
            </div>
          {/if}

          {#if toCheck || preview.errors.length}
            <div class="lpanel fix">
              <span class="warn"><CircleAlert size={19} /></span>
              <div class="t">
                {ti.toCheck(corrected.length, notFound.length)}{preview.errors.length ? ` ${ti.unreadable(preview.errors.join("; "))}` : ""}
                {#if corrected[0]}<small class="muted">{corrected[0].corrected_from} → {corrected[0].name}{corrected.length > 1 ? "…" : ""}</small>{/if}
              </div>
              {#if toCheck}<button class="pill" onclick={() => (sheet = "lines")}>{ti.check}</button>{/if}
            </div>
          {/if}

          <div class="lpanel cmd">
            {#if commanders.length}
              <div class="cmds">
                {#each commanders as c (c.line)}
                  <div class="it cmd"><img src={cardImage(c.scryfall_id, "small")} alt={cn(c.name, c.oracle_id)} /><span class="crown"><Crown size={13} /></span></div>
                {/each}
              </div>
              <div class="t">
                <small class="muted">{ti.commander}</small>
                <b>{commanders.map((c) => cn(c.name, c.oracle_id)).join(" + ")}</b>
                <small class="where {status(commanders[0]).cls}">
                  {#if status(commanders[0]).cls === "box"}<Package size={12} />{:else if status(commanders[0]).cls === "deck" || status(commanders[0]).cls === "here"}<Layers size={12} />{/if}
                  {status(commanders[0]).text}
                </small>
              </div>
            {:else}
              <div class="t"><b class="warn">{ti.noCommander}</b></div>
            {/if}
            <button class="pill" onclick={() => (sheet = "crown")}><Crown size={14} /> {commanders.length ? ti.change : ti.choose}</button>
          </div>

          {#if existing && diff}
            {#if diff.added.length}
              <div class="lpanel">
                <div class="lhead"><div class="ltt"><b>{ti.addedN(addedQty)}</b></div></div>
                {#each diff.added as c (c.oracle_id + c.board)}
                  <div class="lrow">
                    <span class="ok"><Plus size={17} /></span>
                    <img class="thumb" src={cardImage(c.scryfall_id, "art_crop")} alt="" loading="lazy" />
                    <div class="t">
                      {c.qty > 1 ? `${c.qty} ` : ""}{cn(c.name, c.oracle_id)}
                      <small class={c.owned.in_boxes ? "box" : c.owned.in_decks ? "deck" : "bad"}>
                        {c.owned.place ?? ti.missingTag}{c.board === "maybe" ? ` · ${ti.maybeboard}` : ""}
                      </small>
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
            {#if diff.removed.length}
              <div class="lpanel">
                <div class="lhead"><div class="ltt"><b>{ti.takenOutN(removedQty)}</b></div></div>
                {#if Object.keys(removedTo).length > 1}
                  <label class="allto">
                    {ti.allTo}
                    <select onchange={setAll}>
                      <option value="">{ti.askEach}</option>
                      <option value="stay">{ti.leaveIn}</option>
                      {#each boxes as b (b.id)}<option value={String(b.id)}>{ti.toBox(b.name)}</option>{/each}
                    </select>
                  </label>
                {/if}
                {#each diff.removed as c (c.oracle_id + c.board)}
                  <div class="lrow">
                    <span class="bad"><Minus size={17} /></span>
                    <img class="thumb" src={cardImage(c.scryfall_id, "art_crop")} alt="" loading="lazy" />
                    <div class="t">
                      {c.qty > 1 ? `${c.qty} ` : ""}{cn(c.name, c.oracle_id)}
                      <small class="muted">{c.owned.here ? ti.copyIn(Math.min(c.qty, c.owned.here)) : ti.noCopy}</small>
                    </div>
                    {#if c.oracle_id in removedTo}
                      <select class:ask={removedTo[c.oracle_id] === ""} bind:value={removedTo[c.oracle_id]} aria-label={ti.whereCopies}>
                        <option value="" disabled>{ti.askEach}</option>
                        <option value="stay">{ti.leaveIn}</option>
                        {#each boxes as b (b.id)}<option value={String(b.id)}>{ti.toBox(b.name)}</option>{/each}
                      </select>
                    {/if}
                  </div>
                {/each}
              </div>
            {/if}
            <p class="lnote">{addedQty + removedQty ? ti.unchangedNote(diff.unchanged) : ti.nothingChanges}</p>
          {/if}
        {/if}

        {#if error && step === "check"}<p class="error">{error}</p>{/if}

        <!-- The cards, under the check on the phone (beside it on the PC). -->
        {#if !wide && !(existing && diff)}
          {@render cards()}
        {/if}
      {:else if wide}
        <div class="empty muted">{busy || ti.checkN(cardsSeen)}</div>
      {/if}
    </section>
  {/if}

  {#if wide}
    <section class="mid">
      {#if preview && !(existing && diff && mode === "add")}
        <div class="glass sum">
          <span class="muted">{ti.byType(preview.total_cards)}</span>
          <span class="chip"><i class="dot box"></i>{ti.inBoxes} {tally.inBoxes}</span>
          <span class="chip"><i class="dot deck"></i>{ti.inDecks} {tally.inDecks}</span>
          <span class="chip"><i class="dot bad"></i>{ti.missing} {tally.missing}</span>
        </div>
        {@render cards()}
      {/if}
    </section>
  {/if}

  <!-- The main button -->
  {#if !(existing && diff && mode === "add" && step === "check")}
    <div class="bar glass">
      {#if busy}<span class="busy muted">{busy}</span>{/if}
      <button class="primary" disabled={!canMain} onclick={main}>
        {mainLabel}
        {#if step === "source"}<ArrowRight size={17} />{/if}
      </button>
    </div>
  {/if}
</div>

{#snippet cards()}
  {#each groups as g (g.key)}
    <div class="thead"><b>{g.label}</b><span class="muted">{g.count}</span><span class="ln"></span></div>
    <div class="grid">
      {#each g.lines as l (l.line)}
        {@const st = status(l)}
        <div class="it" title={cn(l.name, l.oracle_id)}>
          <img src={cardImage(l.scryfall_id, "small")} alt={cn(l.name, l.oracle_id)} loading="lazy" />
          {#if l.qty > 1}<span class="q">×{l.qty}</span>{/if}
          <span class="st {st.cls}">
            {#if st.cls === "box"}<Package size={10} />{:else if st.cls === "deck" || st.cls === "here"}<Layers size={10} />{:else if st.cls === "miss"}<X size={10} />{/if}
            {st.text}
          </span>
        </div>
      {/each}
    </div>
  {/each}
{/snippet}

{#if sheet === "lines" && preview}
  <Sheet label={ti.linesTitle} onclose={() => ((sheet = null), (fixing = null))}>
    <h3>{ti.linesTitle}</h3>
    <p class="muted small">{ti.linesHelp}</p>
    {#if corrected.length}
      <div class="lpanel">
        <div class="muted small">{ti.corrected(corrected.length)}</div>
        {#each corrected as l (l.line)}
          <div class="lrow">
            <span class="ok"><CircleCheck size={18} /></span>
            <div class="t">{cn(l.name, l.oracle_id)}<small class="muted">{ti.was(l.corrected_from ?? "")}</small></div>
            <button class="pill" onclick={() => startFix(l.line, l.corrected_from ?? l.name)}>{ti.otherCard}</button>
          </div>
          {#if fixing === l.line}{@render finder(l.line)}{/if}
        {/each}
      </div>
    {/if}
    {#if notFound.length}
      <div class="lpanel">
        <div class="muted small">{ti.notFound(notFound.length)}</div>
        {#each notFound as nf (nf.line)}
          <div class="nf"><span class="bad">{ti.line(nf.line)}</span> · “{nf.text}”</div>
          {#if fixing === nf.line}
            {@render finder(nf.line)}
          {:else}
            <div class="nfa">
              <button class="pill" onclick={() => startFix(nf.line, nf.name)}><Search size={14} /> {ti.searchPh}</button>
              <button class="link" onclick={() => leaveOut(nf.line)}>{ti.leaveOut}</button>
            </div>
          {/if}
        {/each}
      </div>
    {/if}
    {#if busy}<p class="muted small">{busy}</p>{/if}
    <button class="primary wide-btn" onclick={() => ((sheet = null), (fixing = null))}>{ti.done}</button>
  </Sheet>
{/if}

{#snippet finder(line: number)}
  <div class="finder">
    <div class="input">
      <Search size={16} />
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value={query} oninput={runSearch} placeholder={ti.searchPh} autofocus autocomplete="off" />
    </div>
    {#if searching}<p class="muted small">…</p>{/if}
    {#each found as s (s.oracle_id ?? s.name)}
      <button class="lrow pick" onclick={() => useCard(line, s.name)}>
        {#if s.scryfall_id}<img class="thumb" src={cardImage(s.scryfall_id, "art_crop")} alt="" loading="lazy" />{/if}
        <span class="t">{cn(s.name, s.oracle_id)}<small class="muted">{s.type_line}</small></span>
        <span class="lrb"><Plus size={17} /></span>
      </button>
    {/each}
    <button class="link" onclick={() => leaveOut(line)}>{ti.leaveOut}</button>
  </div>
{/snippet}

{#if sheet === "crown" && preview}
  <Sheet label={ti.crownTitle} onclose={() => (sheet = null)}>
    <h3>{ti.crownTitle}</h3>
    <p class="muted small">{ti.crownHelp}</p>
    <div class="crowns">
      {#each crownable as l (l.line)}
        <button class="it" class:cmd={l.board === "commander"} disabled={!!busy} onclick={() => crown(l.line)} title={cn(l.name, l.oracle_id)}>
          <img src={cardImage(l.scryfall_id, "small")} alt={cn(l.name, l.oracle_id)} loading="lazy" />
          {#if l.board === "commander"}<span class="crown"><Crown size={13} /></span>{/if}
        </button>
      {/each}
    </div>
    <button class="link" onclick={() => (showAllCrowns = !showAllCrowns)}>
      {showAllCrowns ? ti.onlyLeaders : ti.allCards(preview.lines.filter((l) => l.board !== "maybe").length)}
    </button>
    <button class="primary wide-btn" onclick={() => (sheet = null)}>{ti.done}</button>
  </Sheet>
{/if}

<style>
  .layer {
    position: fixed;
    inset: 0;
    z-index: 38;
    background: radial-gradient(120% 70% at 50% 0%, var(--bg2), var(--bg) 70%);
    color: var(--text);
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: calc(env(safe-area-inset-top) + 12px) 14px calc(env(safe-area-inset-bottom) + 92px);
  }
  .layer.dragging {
    box-shadow: inset 0 0 0 3px var(--a1);
  }
  .small {
    font-size: 13px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 4px 0 14px;
    position: relative;
  }
  header .tt {
    flex: 1;
    min-width: 0;
  }
  header b {
    display: block;
    font-size: 20px;
    font-weight: 600;
  }
  header small {
    color: var(--muted);
    font-size: 13px;
  }
  header.over {
    margin-bottom: 0;
  }
  .seg.big button {
    gap: 6px;
    padding: 9px 8px;
    font-size: 14px;
  }
  .lpanel {
    display: block;
  }
  .input {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 12px;
    border: 1px solid var(--edge);
    background: var(--glass);
    border-radius: calc(16px * var(--rp));
    padding: 6px 6px 6px 14px;
    color: var(--muted);
  }
  .input input {
    flex: 1;
    min-width: 0;
    border: none;
    background: none;
    padding: 6px 0;
    font-size: 15px;
    outline: none;
  }
  .input .clear {
    background: none;
    border: none;
    padding: 4px;
    color: var(--muted);
  }
  .found {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin-top: 10px;
    font-size: 13px;
    padding: 8px 12px;
    border-radius: calc(14px * var(--rp));
    background: color-mix(in srgb, var(--win) 14%, transparent);
    border: 1px solid color-mix(in srgb, var(--win) 40%, transparent);
  }
  .found :global(svg) {
    flex: none;
    color: var(--win);
    margin-top: 1px;
  }
  .sites .site {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 0;
    border-top: 1px solid var(--edge);
    font-size: 14px;
  }
  .sites .muted {
    padding-bottom: 6px;
  }
  .site .lg {
    width: 30px;
    height: 30px;
    border-radius: calc(9px * var(--rs));
    display: grid;
    place-items: center;
    font-weight: 800;
    font-size: 13px;
    flex: none;
    color: #fff;
  }
  .site .t small {
    display: block;
    color: var(--muted);
    font-size: 12px;
  }
  textarea.list {
    width: 100%;
    margin-top: 12px;
    min-height: 260px;
    resize: vertical;
    border-radius: calc(18px * var(--rp));
    border: 1px solid var(--edge);
    background: var(--glass-strong);
    padding: 12px 14px;
    font-family: ui-monospace, "DejaVu Sans Mono", monospace;
    font-size: 12.5px;
    line-height: 1.55;
    box-sizing: border-box;
  }
  .drop {
    margin-top: 12px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 28px 14px;
    border-radius: calc(18px * var(--rp));
    border: 1.5px dashed var(--edge);
    background: var(--glass);
    cursor: pointer;
    text-align: center;
  }
  .drop input {
    display: none;
  }
  .flist {
    margin: 8px 4px 0;
    padding-left: 18px;
    font-size: 13px;
    color: var(--text-soft);
  }
  .into .seg,
  .into select {
    margin-top: 8px;
  }
  .into select {
    width: 100%;
  }
  .keys {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 18px;
    font-size: 12.5px;
    color: var(--muted);
  }
  kbd {
    font: inherit;
    font-size: 11.5px;
    padding: 1px 6px;
    border-radius: calc(6px * var(--rs));
    border: 1px solid var(--edge);
    background: var(--glass);
    color: var(--text);
  }
  .error {
    color: var(--danger);
    font-size: 13.5px;
    margin: 10px 4px;
  }

  /* The check */
  .hero {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: 300px;
    background-size: cover;
    background-position: 50% 22%;
    -webkit-mask-image: linear-gradient(180deg, #000 50%, transparent);
    mask-image: linear-gradient(180deg, #000 50%, transparent);
    pointer-events: none;
  }
  .title {
    position: relative;
    margin-top: 10px;
  }
  .title.on-art {
    margin-top: 96px;
    color: #fff;
    text-shadow: 0 2px 10px rgba(0, 0, 0, 0.7);
  }
  .title h1 {
    margin: 0;
    font-size: 26px;
    font-weight: 650;
  }
  .title .name {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .title .name input {
    flex: 1;
    min-width: 0;
    font-size: 26px;
    font-weight: 650;
    background: none;
    border: none;
    border-bottom: 1px dashed transparent;
    padding: 0;
    color: inherit;
    text-shadow: inherit;
  }
  .title .name input:focus {
    border-bottom-color: currentColor;
    outline: none;
  }
  .title p {
    margin: 2px 0 0;
    font-size: 13px;
    opacity: 0.85;
  }
  .side > .seg {
    margin-top: 12px;
    position: relative;
    background: color-mix(in srgb, var(--bg) 82%, transparent);
  }
  .where.miss {
    color: var(--danger);
  }
  .cmd small.where {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    text-align: center;
  }
  .stats b {
    display: block;
    font-size: 24px;
    font-weight: 650;
    line-height: 1.15;
  }
  .stats small {
    display: block;
    font-size: 12px;
    color: var(--muted);
  }
  .stats > div + div {
    border-left: 1px solid var(--edge);
  }
  .box {
    color: var(--st-box);
  }
  .deck {
    color: var(--st-other);
  }
  .bad {
    color: var(--danger);
  }
  .ok {
    color: var(--win);
  }
  .warn {
    color: #e0a63a;
  }
  .obar {
    display: flex;
    height: 7px;
    border-radius: 4px;
    overflow: hidden;
    margin-top: 10px;
    gap: 2px;
  }
  .obar i.box,
  .dot.box {
    background: var(--st-box);
  }
  .obar i.deck,
  .dot.deck {
    background: var(--st-other);
  }
  .obar i.bad,
  .dot.bad {
    background: var(--danger);
  }
  .q {
    display: block;
    font-size: 15px;
    font-weight: 600;
    margin-bottom: 8px;
  }
  .trow {
    display: flex;
    align-items: center;
    gap: 10px;
    justify-content: space-between;
    margin-top: 10px;
    font-size: 14px;
  }
  .lnote.warn button {
    color: var(--a1);
  }
  .fix,
  .cmd {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .fix .t,
  .cmd .t {
    flex: 1;
    min-width: 0;
    font-size: 14px;
  }
  .fix small,
  .cmd small,
  .cmd b {
    display: block;
    font-size: 12px;
  }
  .cmd b {
    font-size: 15px;
    font-weight: 600;
  }
  .cmds {
    display: flex;
    gap: 6px;
  }
  .cmds .it {
    width: 52px;
  }
  .pill {
    flex: none;
    cursor: pointer;
    color: var(--text);
  }
  .lrow .t {
    flex: 1;
    min-width: 0;
    font-size: 14px;
  }
  .lrow .t small {
    display: block;
    font-size: 12px;
    margin-top: 1px;
  }
  .lrow > span:first-child {
    display: flex;
  }
  .thumb {
    width: 50px;
    height: 36px;
    object-fit: cover;
    border-radius: calc(8px * var(--rs));
    flex: none;
    object-position: 50% 18%;
  }
  .lrow select,
  .allto select {
    max-width: 44%;
    flex: none;
    font-size: 13.5px;
  }
  .lrow select.ask {
    border-color: var(--a1);
  }
  .allto {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13.5px;
    margin: 8px 0;
  }
  .allto select {
    flex: 1;
    max-width: none;
  }

  /* Card pictures */
  .thead {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 16px 4px 8px;
    font-size: 14px;
  }
  .thead .ln {
    flex: 1;
    height: 1px;
    background: var(--edge);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
    gap: 8px;
  }
  .it {
    position: relative;
    border-radius: 4.6% / 3.3%;
    overflow: hidden;
    aspect-ratio: 488 / 680;
    box-shadow: 0 0 0 1px var(--edge), 0 6px 14px rgba(0, 0, 0, 0.22);
    padding: 0;
    border: none;
    background: var(--glass);
  }
  .it img {
    width: 100%;
    height: 100%;
    display: block;
  }
  .it .st {
    position: absolute;
    left: 4px;
    right: 4px;
    bottom: 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 3px;
    padding: 2px 5px;
    border-radius: var(--r-pill);
    font-size: 10px;
    font-weight: 700;
    color: #fff;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* White words on the status colour, darkened: the dark theme's colours are paler. */
  .it .st {
    --keep: 85%;
  }
  :global([data-theme="dark"]) .it .st {
    --keep: 60%;
  }
  .it .st.box {
    background: color-mix(in srgb, var(--st-box) var(--keep), #000);
  }
  .it .st.deck {
    background: color-mix(in srgb, var(--st-other) var(--keep), #000);
  }
  .it .st.here {
    background: color-mix(in srgb, var(--win) var(--keep), #000);
  }
  .it .st.miss {
    background: color-mix(in srgb, var(--danger) var(--keep), #000);
  }
  .it .st.basic {
    background: rgba(10, 12, 30, 0.7);
  }
  .it .q {
    position: absolute;
    right: 4px;
    top: 4px;
    padding: 1px 6px;
    border-radius: var(--r-pill);
    font-size: 10.5px;
    font-weight: 700;
    background: rgba(10, 12, 30, 0.82);
    color: #fff;
  }
  .it.cmd {
    box-shadow: 0 0 0 2px var(--a1), 0 0 18px var(--glow);
  }
  .crown {
    position: absolute;
    left: 50%;
    top: -1px;
    transform: translateX(-50%);
    width: 28px;
    height: 20px;
    border-radius: 0 0 calc(10px * var(--rs)) calc(10px * var(--rs));
    display: grid;
    place-items: center;
    background: var(--fill);
    color: var(--on-accent);
  }

  /* Sheets */
  .nf {
    font-size: 14px;
    padding: 8px 0 6px;
    border-top: 1px solid var(--edge);
  }
  .nfa {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-bottom: 8px;
  }
  .finder {
    padding-bottom: 8px;
  }
  .finder .input {
    margin-top: 6px;
  }
  .finder .pick {
    width: 100%;
    background: none;
    border-left: none;
    border-right: none;
    border-bottom: none;
    text-align: left;
    color: var(--text);
    margin: 0;
  }
  .link {
    background: none;
    border: none;
    padding: 6px 0;
    color: var(--a1);
    text-decoration: underline;
    font-size: 13.5px;
  }
  .crowns {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
    gap: 8px;
    margin: 10px 0;
    max-height: 50vh;
    overflow-y: auto;
    padding: 4px;
  }
  .wide-btn {
    width: 100%;
    margin-top: 14px;
  }

  /* The main button */
  .bar {
    position: fixed;
    z-index: 2;
    left: 10px;
    right: 10px;
    bottom: calc(env(safe-area-inset-bottom) + 12px);
    padding: 10px;
    border-radius: calc(26px * var(--rp));
    display: flex;
    flex-direction: column;
    gap: 6px;
    background: color-mix(in srgb, var(--bg) 86%, transparent);
  }
  /* Swiping back: stays in place on a scrolled list (lib/pager.ts, swipeBack). */
  :global(html.swiping) .bar {
    translate: 0 var(--scrolled, 0px);
  }
  .bar .primary {
    width: 100%;
    height: 50px;
    font-size: 16px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
  }
  /* Not see-through when it cannot be pressed yet: the cards scroll under the bar. */
  .bar .primary:disabled {
    opacity: 1;
    filter: saturate(0.35) brightness(0.6);
  }
  .bar .busy {
    font-size: 12.5px;
    text-align: center;
  }

  /* Tablet and PC: the list, the cards, the check */
  .layer.wide {
    display: grid;
    grid-template-columns: 340px minmax(0, 1fr) 416px;
    gap: 14px;
    padding: 12px;
    overflow: hidden;
  }
  .wide > section {
    overflow-y: auto;
    min-height: 0;
  }
  .wide .src {
    grid-column: 1;
    grid-row: 1;
    padding: 16px;
    border-radius: calc(22px * var(--rp));
    background: var(--glass-strong);
    border: 1px solid var(--edge);
  }
  .wide .mid {
    grid-column: 2;
    grid-row: 1;
    padding: 0 4px 20px;
  }
  .wide .side {
    grid-column: 3;
    grid-row: 1;
    position: relative;
    padding: 16px 16px 90px;
    border-radius: calc(22px * var(--rp));
    background: var(--glass-strong);
    border: 1px solid var(--edge);
    isolation: isolate;
  }
  .wide .hero.side {
    left: auto;
    right: 12px;
    top: 12px;
    width: 416px;
    border-radius: calc(22px * var(--rp)) calc(22px * var(--rp)) 0 0;
    z-index: 0;
  }
  .wide .side > :global(*) {
    position: relative;
  }
  .wide .bar {
    left: auto;
    right: 24px;
    width: 392px;
    bottom: 24px;
  }
  .wide .sum {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 14px;
    border-radius: var(--r-pill);
    font-size: 14px;
  }
  .wide .sum > .muted {
    flex: 1;
  }
  .chip {
    white-space: nowrap;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 10px;
    border-radius: var(--r-pill);
    font-size: 12px;
    border: 1px solid var(--edge);
    background: var(--glass);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .wide .grid {
    grid-template-columns: repeat(auto-fill, minmax(112px, 1fr));
    gap: 10px;
  }
  .empty {
    padding: 40px 10px;
    text-align: center;
  }
  @media (max-width: 1100px) {
    .layer.wide {
      grid-template-columns: 300px minmax(0, 1fr) 360px;
    }
    .wide .hero.side {
      width: 360px;
    }
    .wide .bar {
      width: 336px;
    }
  }
</style>
