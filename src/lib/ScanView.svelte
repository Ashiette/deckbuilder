<script lang="ts">
  // Scan cards: every card under the camera is outlined, named (scan-core, on this device, no network) and
  // listed below with its copies, printing, foil and language, then everything goes into a box.
  // Where there is no camera (the Linux app, a refused permission), photos are read instead.
  // Always dark, like the Playmat: the camera's picture fills it.
  import { onMount, untrack } from "svelte";
  import Check from "@lucide/svelte/icons/check";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import CircleAlert from "@lucide/svelte/icons/circle-alert";
  import Flashlight from "@lucide/svelte/icons/flashlight";
  import Images from "@lucide/svelte/icons/images";
  import Minus from "@lucide/svelte/icons/minus";
  import Pause from "@lucide/svelte/icons/pause";
  import Play from "@lucide/svelte/icons/play";
  import Plus from "@lucide/svelte/icons/plus";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import X from "@lucide/svelte/icons/x";
  import Sheet from "$lib/Sheet.svelte";
  import { locale, t } from "$lib/i18n";
  import {
    addScanned, cardImage, keep, places, remember, scanCards, scanClose, scanPhoto, scanReady, scanUpdate,
    type Place, type Scanned, type ScanPrinting,
  } from "$lib/api";
  import { cn } from "$lib/cardnames.svelte";
  import { backable } from "$lib/back";
  import { accentVars, themeVars } from "$lib/palette";
  import { portal } from "$lib/portal";
  import { buzz, prefs, stillMotion } from "$lib/prefs.svelte";
  import { addLine, already, cut, Watcher, type Mark, type ScanLine } from "$lib/scan";
  import { addedNotes, AGAIN, play, soundOff, soundOn } from "$lib/sound";
  import { theme } from "$lib/theme.svelte";
  import { keepScreenOn } from "$lib/wakelock";

  let { onclose, ondone }: { onclose: () => void; ondone: (message: string) => void } = $props();
  const ts = t.scan;
  const ta = t.collection.add;

  const LANGS = ["en", "fr", "de", "it", "es", "pt", "ja", "ru", "ko", "zhs", "zht"];
  const vars = $derived(
    Object.entries({ ...themeVars(theme.palette, true), ...accentVars(theme.palette, true) })
      .map(([k, v]) => `${k}:${v}`)
      .join(";"),
  );

  // The list survives leaving the screen or the app: nothing scanned is lost before it is in a box.
  let lines = $state<ScanLine[]>(remember("scanList", []));
  $effect(() => keep("scanList", $state.snapshot(lines)));
  const total = $derived(lines.reduce((n, l) => n + l.qty, 0));
  const unsure = $derived(lines.filter((l) => !l.certain).length);

  let video: HTMLVideoElement | undefined = $state();
  let camera = $state<"starting" | "on" | "none" | "refused">("starting");
  let paused = $state(false);
  let marks = $state<Mark[]>([]);
  /** Marks (by key) whose card was already in the list: only a tap adds a copy. */
  let listed = $state<number[]>([]);
  /** What was just added, shown for a moment: the marks (by key) and lines that light up. */
  let added = $state<{ id: number; names: string[]; marks: number[]; lines: number[] } | null>(null);
  let addedTimer: ReturnType<typeof setTimeout> | undefined;
  let rows: HTMLUListElement | undefined = $state();
  let note = $state("");
  let error = $state("");
  let busy = $state("");
  let known = $state<{ date: string; printings: number } | null>(null);
  let light = $state<boolean | null>(null);
  let choosing = $state<ScanLine | null>(null);
  let emptying = $state(false);
  let boxes = $state<Place[]>([]);
  let box = $state<number | "new" | null>(remember("addToBox", null));
  let newBox = $state("");
  const boxName = $derived(box === "new" ? newBox.trim() : (boxes.find((b) => b.id === box)?.name ?? ""));

  const watcher = new Watcher();
  const canvas = document.createElement("canvas");
  let stream: MediaStream | null = null;
  let gone = false;

  $effect(() => untrack(() => backable(() => onclose())));
  $effect(keepScreenOn);

  onMount(() => {
    void start();
    soundOn();
    scanReady().then((r) => (known = r)).catch((e) => (error = String(e)));
    places()
      .then((p) => {
        boxes = p.filter((x) => x.kind === "box");
        if (box === null || (box !== "new" && !boxes.some((b) => b.id === box))) box = boxes[0]?.id ?? "new";
      })
      .catch((e) => (error = String(e)));
    // Android takes the camera away while the app is in the background.
    const seen = () => {
      if (document.visibilityState === "hidden") stop();
      else if (!stream && camera === "on") void start();
    };
    document.addEventListener("visibilitychange", seen);
    return () => {
      gone = true;
      document.removeEventListener("visibilitychange", seen);
      stop();
      clearTimeout(addedTimer);
      soundOff();
      scanClose().catch(() => {});
    };
  });

  function stop() {
    stream?.getTracks().forEach((k) => k.stop());
    stream = null;
    light = null;
  }

  async function start() {
    if (!navigator.mediaDevices?.getUserMedia) return void (camera = "none");
    try {
      const s = await navigator.mediaDevices.getUserMedia({
        audio: false,
        video: { facingMode: { ideal: "environment" }, width: { ideal: 1920 }, height: { ideal: 1080 } },
      });
      if (gone || document.visibilityState === "hidden") return s.getTracks().forEach((k) => k.stop());
      stream = s;
      const track = s.getVideoTracks()[0];
      const can = (track.getCapabilities?.() ?? {}) as { torch?: boolean; focusMode?: string[] };
      if (can.focusMode?.includes("continuous")) {
        await track.applyConstraints({ advanced: [{ focusMode: "continuous" } as MediaTrackConstraintSet] }).catch(() => {});
      }
      light = can.torch ? false : null;
      camera = "on";
      if (video) {
        video.srcObject = s;
        await video.play();
      }
      void look(s);
    } catch (e) {
      const name = (e as DOMException)?.name;
      camera = name === "NotAllowedError" ? "refused" : "none";
    }
  }

  async function toggleLight() {
    const track = stream?.getVideoTracks()[0];
    if (!track || light === null) return;
    const on = !light;
    await track.applyConstraints({ advanced: [{ torch: on } as MediaTrackConstraintSet] }).then(() => (light = on)).catch(() => (light = null));
  }

  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

  async function jpeg(source: CanvasImageSource, x: number, y: number, w: number, h: number, most: number, quality: number) {
    const k = Math.min(1, most / h);
    canvas.width = Math.round(w * k);
    canvas.height = Math.round(h * k);
    canvas.getContext("2d")!.drawImage(source, x, y, w, h, 0, 0, canvas.width, canvas.height);
    // "data:image/jpeg;base64,…": only what is after the comma.
    return canvas.toDataURL("image/jpeg", quality).split(",")[1];
  }

  /** One picture after the other, as fast as they are read, while this camera stream lives. */
  async function look(mine: MediaStream) {
    while (!gone && stream === mine) {
      if (paused || choosing || emptying || busy || !video?.videoWidth) {
        await wait(150);
        continue;
      }
      const began = performance.now();
      try {
        const v = video.getBoundingClientRect();
        const c = cut({ w: video.videoWidth, h: video.videoHeight }, { w: v.width, h: v.height });
        const cards = await scanCards(await jpeg(video, c.x, c.y, c.w, c.h, 1440, 0.86), watcher.known);
        if (gone || paused) continue;
        const now = watcher.see(cards).map((m) => ({ key: m.key, ...count(m.found!) }));
        marks = watcher.marks;
        listed.push(...now.filter((n) => n.was === "again").map((n) => n.key));
        tell(now);
        error = "";
      } catch (e) {
        error = String(e);
        await wait(1000);
      }
      // A breath between pictures: the phone stays cool and the screen smooth.
      await wait(Math.max(40, 120 - (performance.now() - began)));
    }
  }

  /** A tap on a card in the camera's picture: another copy of it. */
  function another(m: Mark) {
    if (m.state !== "counted" || !m.found || m.found.printings[0].token) return;
    const line = addLine(lines, $state.snapshot(m.found) as Scanned);
    listed = listed.filter((k) => k !== m.key);
    tell([{ key: m.key, was: "added", line }]);
  }

  type Counted = { was: "added" | "again" | "token"; line?: ScanLine };

  /** Shows, plays and vibrates what one picture (or a tap) did. An added card always wins over one already there. */
  function tell(all: (Counted & { key?: number })[]) {
    const news = all.filter((n) => n.was === "added");
    if (news.length) {
      const id = (added?.id ?? 0) + 1;
      added = {
        id,
        names: news.map((n) => cn(n.line!.printing.name)),
        marks: news.flatMap((n) => n.key ?? []),
        lines: news.map((n) => n.line!.key),
      };
      clearTimeout(addedTimer);
      addedTimer = setTimeout(() => (added = null), 1800);
      if (prefs.scanSound) play(addedNotes(news.length));
      buzz(news.every((n) => n.line!.certain) ? 25 : 50);
      rows?.scrollTo({ top: 0 }); // the newest lines are at the top
    } else if (all.some((n) => n.was === "again")) {
      if (prefs.scanSound) play(AGAIN);
    } else if (all.length) buzz(30);
  }

  /** Copies of a mark's card in the list. */
  const copies = (m: Mark) => (m.found && lines.length ? (already(lines, m.found)?.qty ?? 0) : 0);

  /** Lists a card, once: identical cards are only added by a tap. */
  function count(found: Scanned): Counted {
    const p = found.printings[0];
    if (p.token) {
      note = ts.token(p.name);
      return { was: "token" };
    }
    if (already(lines, found)) return { was: "again" };
    return { was: "added", line: addLine(lines, found) };
  }

  /** Photos, with one or several cards each. */
  async function photos(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const files = [...(input.files ?? [])];
    input.value = "";
    let missed = 0;
    const all: Counted[] = [];
    note = "";
    for (const [i, file] of files.entries()) {
      busy = ts.readingPhoto(i + 1, files.length);
      try {
        const img = await createImageBitmap(file);
        const cards = (await scanPhoto(await jpeg(img, 0, 0, img.width, img.height, 1900, 0.9))).filter((c) => c.found);
        img.close();
        if (!cards.length) missed++;
        for (const c of cards) all.push(count(c.found!));
      } catch {
        missed++;
      }
    }
    busy = "";
    tell(all);
    const twice = all.filter((n) => n.was === "again").length;
    note = [missed && ts.notFound(missed), twice && ts.photosAgain(twice)].filter(Boolean).join(" ") || note;
  }

  function choose(l: ScanLine, p: ScanPrinting) {
    l.printing = p;
    l.certain = true;
    if (!p.has_foil) l.foil = false;
    if (!p.has_normal) l.foil = true;
    choosing = null;
  }

  async function learn() {
    busy = ts.learning;
    error = "";
    try {
      note = ts.learnt(await scanUpdate());
      known = await scanReady();
    } catch (e) {
      error = String(e);
    } finally {
      busy = "";
    }
  }

  async function save() {
    busy = ta.adding;
    error = "";
    try {
      const [id, n] = await addScanned(
        box === "new" ? null : box,
        box === "new" ? newBox.trim() : null,
        lines.map((l) => ({ scryfall_id: l.printing.scryfall_id, qty: l.qty, foil: l.foil, lang: l.lang })),
      );
      keep("addToBox", id);
      const name = boxName;
      lines = [];
      keep("scanList", []);
      ondone(ta.done(n, name));
    } catch (e) {
      error = String(e);
    } finally {
      busy = "";
    }
  }

  const unknown = $derived(marks.filter((m) => m.state !== "counted").length);
  const says = $derived(
    camera === "starting" ? ts.starting : paused ? ts.pause : !marks.length ? ts.aim : unknown ? ts.reading(unknown) : ts.allRead,
  );
  /** Where a mark's name goes: on its title, which shows even when other cards lie on it. */
  const place = (m: Mark) => {
    const [a, b, , d] = m.corners;
    const at = (i: 0 | 1) => (a[i] + b[i]) / 2 + (d[i] - a[i]) * 0.07;
    const wide = Math.abs(b[0] - a[0]) * 100;
    return `left:${Math.min(82, Math.max(18, at(0) * 100))}%;top:clamp(84px + env(safe-area-inset-top), ${at(1) * 100}%, 100% - 62px);max-width:${Math.min(70, Math.max(36, wide))}%`;
  };
  /** The middle of a mark, for its tick. */
  const centre = (m: Mark) => {
    const at = (i: 0 | 1) => (m.corners.reduce((n, c) => n + c[i], 0) / 4) * 100;
    return `left:${at(0)}%;top:${at(1)}%`;
  };
  const day = (d: string) => new Date(d).toLocaleDateString(locale, { day: "numeric", month: "long", year: "numeric" });
</script>

{#snippet photoButton(primary: boolean)}
  <label class="photo" class:primary class:off={!!busy}>
    <Images size={18} /> <span>{ts.choosePhotos}</span>
    <input type="file" accept="image/*" multiple onchange={photos} disabled={!!busy} />
  </label>
{/snippet}

<div class="scan" class:still={stillMotion()} style={vars} use:portal data-noswipe role="dialog" aria-label={ts.title}>
  <section class="view">
    {#if camera === "on" || camera === "starting"}
      <!-- svelte-ignore a11y_media_has_caption -->
      <video bind:this={video} playsinline muted autoplay></video>
      <!-- An outline on every card seen; its name is a button: a tap adds another copy. -->
      <div class="marks" class:paused>
        <svg viewBox="0 0 1 1" preserveAspectRatio="none" aria-hidden="true">
          {#each marks as m (m.key)}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <polygon class={m.state} class:listed={listed.includes(m.key)} points={m.corners.map((c) => c.join(",")).join(" ")} onclick={() => another(m)} />
          {/each}
          {#key added?.id}
            {#each marks.filter((m) => added?.marks.includes(m.key)) as m (m.key)}
              <polygon class="burst" points={m.corners.map((c) => c.join(",")).join(" ")} />
            {/each}
          {/key}
        </svg>
        {#key added?.id}
          {#each marks.filter((m) => added?.marks.includes(m.key)) as m (m.key)}
            <span class="tick" style={centre(m)} aria-hidden="true"><Check size={34} strokeWidth={3} /></span>
          {/each}
        {/key}
        {#each marks.filter((m) => m.found) as m (m.key)}
          {@const n = copies(m)}
          <button class="name {m.state}" class:listed={listed.includes(m.key)} style={place(m)} disabled={m.state !== "counted"} onclick={() => another(m)} aria-label={m.state === "counted" ? ts.addCopy(cn(m.found!.printings[0].name)) : null}>
            {#if m.state === "counted"}{#if listed.includes(m.key)}<Plus size={14} />{:else}<Check size={14} />{/if}{/if}
            <span>{cn(m.found!.printings[0].name)}</span>{#if n > 1}<b>×{n}</b>{/if}
          </button>
        {/each}
      </div>
      {#if !added}<p class="says" role="status">{busy || says}</p>{/if}
    {:else}
      <div class="nocam">
        <p>{camera === "refused" ? ts.refused : ts.noCamera}</p>
        {@render photoButton(true)}
        {#if busy}<p class="muted" role="status">{busy}</p>{/if}
      </div>
    {/if}
    <p class="says added" class:shown={!!added} role="status">
      {#if added}<Check size={16} strokeWidth={3} /><span>{added.names.length === 1 ? ts.added(added.names[0]) : ts.addedMany(added.names.length)}</span>{/if}
    </p>
    <header>
      <button class="round" onclick={onclose} aria-label={t.common.back}><ChevronLeft size={20} /></button>
      <h1>{ts.title}</h1>
      {#if camera === "on"}
        {#if light !== null}<button class="round" class:on={light} aria-pressed={light} onclick={toggleLight} aria-label={ts.light}><Flashlight size={19} /></button>{/if}
        <button class="round" onclick={() => (paused = !paused)} aria-label={paused ? ts.resume : ts.pause}>
          {#if paused}<Play size={19} />{:else}<Pause size={19} />{/if}
        </button>
        <label class="round" class:off={!!busy} title={ts.choosePhotos}>
          <Images size={19} /><input type="file" accept="image/*" multiple onchange={photos} disabled={!!busy} aria-label={ts.choosePhotos} />
        </label>
      {/if}
    </header>
  </section>

  <section class="list">
    <div class="head">
      <h2>{ts.scanned(total)}</h2>
      {#if unsure}<span class="check"><CircleAlert size={14} /> {ts.toCheck(unsure)}</span>{/if}
      {#if lines.length}<button class="round small" onclick={() => (emptying = true)} aria-label={ts.clear}><Trash2 size={16} /></button>{/if}
    </div>
    {#if note}<p class="note" role="status">{note}</p>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if lines.length}
      <ul bind:this={rows}>
        {#each lines as l, i (l.key)}
          <li class:fresh={added?.lines.includes(l.key)}>
            <button class="pic" onclick={() => (choosing = l)} aria-label={ts.whichOne(cn(l.printing.name))}><img src={cardImage(l.printing.scryfall_id, "small")} alt="" /></button>
            <span class="nm">
              <b>{cn(l.printing.name)}</b>
              <span class="opts">
                <button class="mini" class:warn={!l.certain} onclick={() => (choosing = l)}>
                  {#if !l.certain}<CircleAlert size={13} />{/if}{l.printing.set} #{l.printing.number}
                </button>
                <button class="mini" class:on={l.foil} aria-pressed={l.foil} disabled={!l.printing.has_foil || !l.printing.has_normal} onclick={() => (l.foil = !l.foil)}><Sparkles size={13} /> {ts.foil}</button>
                <select class="mini" value={l.lang ?? "en"} onchange={(e) => (l.lang = e.currentTarget.value === "en" ? null : e.currentTarget.value)} aria-label={ts.language}>
                  {#each LANGS as x (x)}<option value={x}>{x.toUpperCase()}</option>{/each}
                </select>
              </span>
            </span>
            <span class="qty">
              <button class="round small" onclick={() => (l.qty > 1 ? l.qty-- : lines.splice(i, 1))} aria-label={l.qty > 1 ? ta.oneFewer : ta.takeOff}>
                {#if l.qty > 1}<Minus size={15} />{:else}<X size={15} />{/if}
              </button>
              <b>{l.qty}</b>
              <button class="round small" onclick={() => l.qty++} aria-label={ta.oneMore}><Plus size={15} /></button>
            </span>
          </li>
        {/each}
      </ul>
      <div class="save">
        <select bind:value={box} aria-label={ta.box}>
          {#each boxes as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
          <option value="new">{ta.newBox}</option>
        </select>
        {#if box === "new"}<input bind:value={newBox} placeholder={ta.itsName} aria-label={ta.newBoxName} />{/if}
        <button class="primary" disabled={!!busy || !boxName} onclick={save}>{ta.addN(total, boxName)}</button>
      </div>
    {:else}
      <p class="muted empty">{ts.nothing}</p>
      {#if known}
        <p class="muted knows">{ts.knows(known.printings.toLocaleString(locale), day(known.date))} <button class="link" disabled={!!busy} onclick={learn}>{ts.learn}</button></p>
      {/if}
    {/if}
  </section>
</div>

{#if choosing}
  {@const l = choosing}
  <Sheet label={ts.whichOne(cn(l.printing.name))} onclose={() => (choosing = null)} width={640}>
    <h3 class="sheet-title">{ts.whichOne(cn(l.printing.name))}</h3>
    {#if l.others.length}<p class="muted">{ts.sameLook}</p>{/if}
    <div class="prints">
      {#each [l.printing, ...l.others.filter((o) => o.scryfall_id !== l.printing.scryfall_id)] as p (p.scryfall_id)}
        <button class="print" class:on={p.scryfall_id === l.printing.scryfall_id} onclick={() => choose(l, p)}>
          <img src={cardImage(p.scryfall_id, "normal", p.back)} alt="{p.set_name} #{p.number}" loading="lazy" />
          <small><b>{p.set} #{p.number}</b><br />{p.set_name}, {p.year}</small>
        </button>
      {/each}
    </div>
  </Sheet>
{/if}

{#if emptying}
  <Sheet label={ts.clear} onclose={() => (emptying = false)}>
    <h3 class="sheet-title">{ts.clearSure}</h3>
    <div class="acts">
      <button class="danger" onclick={() => ((lines = []), (marks = []), (listed = []), watcher.forget(), (emptying = false))}>{ts.clear}</button>
      <button onclick={() => (emptying = false)}>{t.common.cancel}</button>
    </div>
  </Sheet>
{/if}

<style>
  .scan {
    position: fixed;
    inset: 0;
    z-index: 46; /* above the tab bar (45), under the app's sheets (50) */
    display: grid;
    grid-template-rows: minmax(0, 1fr) minmax(210px, 38%);
    background: var(--bg);
    color: var(--text);
    color-scheme: dark;
  }
  .view {
    position: relative;
    overflow: hidden;
    background: #000;
  }
  video {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  header {
    position: absolute;
    inset: 0 0 auto;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: calc(10px + env(safe-area-inset-top)) 14px 10px;
    background: linear-gradient(rgba(0, 0, 0, 0.65), transparent);
  }
  h1 {
    flex: 1;
    margin: 0;
    font-size: 17px;
    font-weight: 600;
    text-shadow: 0 1px 4px #000;
  }
  .round {
    cursor: pointer;
  }
  .round.on {
    background: var(--f1);
    color: var(--on-accent);
  }
  .round.small {
    width: 36px;
    height: 36px;
  }
  label input[type="file"] {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }
  label:focus-within {
    outline: 2px solid var(--a1);
    outline-offset: 1px;
  }
  .off {
    opacity: 0.5;
  }
  .marks,
  .marks svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .marks.paused {
    opacity: 0.5;
  }
  /* State by line style and width too, not by colour alone. */
  polygon {
    fill: transparent;
    stroke: rgba(255, 255, 255, 0.85);
    stroke-width: 2px;
    stroke-dasharray: 5 5;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
  polygon.reading {
    stroke: var(--a1);
    stroke-dasharray: none;
  }
  polygon.counted {
    stroke: var(--win);
    stroke-width: 3.5px;
    stroke-dasharray: none;
    fill: color-mix(in srgb, var(--win) 14%, transparent);
    cursor: pointer;
  }
  polygon.counted.listed {
    stroke: var(--warn);
    fill: color-mix(in srgb, var(--warn) 14%, transparent);
  }
  .name {
    position: absolute;
    transform: translate(-50%, -50%);
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-height: 24px;
    padding: 1px 8px;
    border: 1px solid rgba(255, 255, 255, 0.35);
    border-radius: var(--r-pill);
    background: rgba(0, 0, 0, 0.78);
    color: #fff;
    font-size: 12.5px;
    opacity: 1;
  }
  .name :global(svg) {
    flex: none;
  }
  .name span {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name.counted {
    border-color: var(--win);
  }
  .name.counted.listed {
    border-color: var(--warn);
  }
  /* A finger is wider than the name is high. */
  .name::after {
    content: "";
    position: absolute;
    inset: -10px 0;
  }
  .says {
    position: absolute;
    left: 50%;
    bottom: 10px;
    transform: translateX(-50%);
    margin: 0;
    padding: 4px 14px;
    border-radius: var(--r-pill);
    background: rgba(0, 0, 0, 0.7);
    color: #fff;
    font-size: 14px;
    width: max-content;
    max-width: calc(100% - 24px);
    text-align: center;
    pointer-events: none;
  }
  /* A card was just added: its place lights up, a tick, its name in green, its line glows. */
  polygon.burst {
    fill: var(--win);
    stroke: #fff;
    stroke-width: 6px;
    stroke-dasharray: none;
    pointer-events: none;
    opacity: 0;
    animation: burst 0.9s ease-out;
  }
  .tick {
    position: absolute;
    display: grid;
    place-items: center;
    width: 60px;
    height: 60px;
    border-radius: 50%;
    background: var(--win);
    color: #06140c;
    box-shadow: 0 2px 14px rgba(0, 0, 0, 0.5);
    pointer-events: none;
    transform: translate(-50%, -50%);
    opacity: 0;
    animation: tick 1.2s ease-out;
  }
  .says.added {
    display: none;
    align-items: center;
    gap: 7px;
    background: var(--win);
    color: #06140c;
    font-weight: 600;
  }
  .says.added.shown {
    display: inline-flex;
  }
  .says.added span {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  li.fresh {
    background: color-mix(in srgb, var(--win) 24%, transparent);
    box-shadow: inset 3px 0 var(--win);
  }
  li {
    transition: background 0.5s, box-shadow 0.5s;
  }
  @keyframes burst {
    0% { opacity: 0.85; }
    100% { opacity: 0; }
  }
  @keyframes tick {
    0% { opacity: 0; transform: translate(-50%, -50%) scale(0.4); }
    18% { opacity: 1; transform: translate(-50%, -50%) scale(1.12); }
    30%, 70% { opacity: 1; transform: translate(-50%, -50%) scale(1); }
    100% { opacity: 0; transform: translate(-50%, -50%) scale(1); }
  }
  /* No animations: the same signs, still, for as long as the message shows. */
  .still .burst {
    animation: none;
    opacity: 0.35;
  }
  .still .tick {
    animation: none;
    opacity: 1;
  }
  .still li {
    transition: none;
  }
  .nocam {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    padding: 70px 24px 20px;
    text-align: center;
  }
  .nocam p {
    margin: 0;
    max-width: 44ch;
  }
  .photo {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 0 18px;
    border-radius: calc(12px * var(--rs));
    background: var(--fill);
    color: var(--on-accent);
    cursor: pointer;
  }
  .list {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: 10px 14px calc(10px + env(safe-area-inset-bottom));
    background: linear-gradient(180deg, var(--bg2), var(--bg) 70%);
    border-top: 1px solid var(--edge);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
  }
  h2 {
    flex: 1;
    margin: 0;
    font-size: 17px;
    font-weight: 500;
  }
  .check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 13px;
    color: var(--warn);
  }
  .note,
  .error,
  .empty,
  .knows {
    margin: 6px 0 0;
    font-size: 13.5px;
  }
  .error {
    color: var(--danger);
  }
  ul {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    list-style: none;
    margin: 6px 0 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 0;
    border-bottom: 1px solid var(--edge);
  }
  .pic {
    flex: none;
    padding: 0;
    border: none;
    background: none;
  }
  .pic img {
    display: block;
    width: 42px;
    aspect-ratio: 63 / 88;
    border-radius: 4.75% / 3.4%;
  }
  .nm {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .nm b {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 500;
  }
  .opts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .mini {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-height: 26px;
    padding: 2px 9px;
    border-radius: var(--r-pill);
    border: 1px solid var(--edge);
    background: none;
    color: var(--muted);
    font: inherit;
    font-size: 12.5px;
  }
  .mini.on {
    color: var(--a1);
    border-color: var(--a1);
  }
  .mini.warn {
    color: var(--warn);
    border-color: var(--warn);
  }
  select option {
    background: var(--bg2);
    color: var(--text);
  }
  .qty {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .qty b {
    min-width: 2ch;
    text-align: center;
  }
  .save {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding-top: 10px;
  }
  .save select,
  .save input {
    flex: 1 1 110px;
    min-width: 0;
    min-height: 44px;
    padding: 0 10px;
    border-radius: calc(10px * var(--rs));
    border: 1px solid var(--edge);
    background: var(--glass-strong);
    color: inherit;
    font: inherit;
  }
  .save .primary {
    flex: 2 1 170px;
    min-height: 44px;
  }
  .sheet-title {
    margin: 0 0 10px;
  }
  .prints {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
    gap: 10px;
  }
  .print {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 4px;
    border: 2px solid transparent;
    border-radius: calc(12px * var(--rs));
    background: none;
    color: inherit;
  }
  .print.on {
    border-color: var(--a1);
  }
  .print img {
    width: 100%;
    aspect-ratio: 63 / 88;
    border-radius: 4.75% / 3.4%;
  }
  .acts {
    display: flex;
    gap: 8px;
  }
  .danger {
    color: var(--danger);
  }
  /* Sideways, tablets and the PC: the camera beside the list. */
  @media (min-aspect-ratio: 1/1) {
    .scan {
      grid-template-rows: none;
      grid-template-columns: minmax(0, 1fr) minmax(320px, 420px);
    }
    .list {
      border-top: none;
      border-left: 1px solid var(--edge);
      padding-top: calc(10px + env(safe-area-inset-top));
    }
  }
</style>
