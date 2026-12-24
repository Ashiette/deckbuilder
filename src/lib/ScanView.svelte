<script lang="ts">
  // Scan cards: put a card in the frame and it is recognised (scan-core, on this device, no network),
  // listed below with its copies, printing, foil and language, then everything goes into a box.
  // Where there is no camera (the Linux app, a refused permission), photos are read instead.
  // Always dark, like the Playmat: the camera's picture fills it.
  import { onMount, untrack } from "svelte";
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
    addScanned, cardImage, keep, places, remember, scanCard, scanClose, scanPhoto, scanReady, scanUpdate,
    type Place, type Scanned, type ScanPrinting,
  } from "$lib/api";
  import { cn } from "$lib/cardnames.svelte";
  import { backable } from "$lib/back";
  import { accentVars, themeVars } from "$lib/palette";
  import { portal } from "$lib/portal";
  import { buzz } from "$lib/prefs.svelte";
  import { addLine, already, cut, Watcher, type ScanLine } from "$lib/scan";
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
  let frame: HTMLElement | undefined = $state();
  let camera = $state<"starting" | "on" | "none" | "refused">("starting");
  let paused = $state(false);
  let mood = $state<Watcher["state"]>("empty");
  let note = $state("");
  let error = $state("");
  let busy = $state("");
  let known = $state<{ date: string; printings: number } | null>(null);
  let light = $state<boolean | null>(null);
  let choosing = $state<ScanLine | null>(null);
  let emptying = $state(false);
  let flash = $state(0);
  /** The card under the camera, once counted or found in the list: a tap adds another copy of it. */
  let last = $state<Scanned | null>(null);
  let again = $state(false);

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
      if (paused || choosing || emptying || busy || !video?.videoWidth || !frame) {
        await wait(150);
        continue;
      }
      const began = performance.now();
      try {
        const [v, f] = [video.getBoundingClientRect(), frame.getBoundingClientRect()];
        const c = cut({ w: video.videoWidth, h: video.videoHeight }, { w: v.width, h: v.height }, { x: f.x - v.x, y: f.y - v.y, w: f.width, h: f.height });
        const found = await scanCard(await jpeg(video, c.x, c.y, c.w, c.h, 1440, 0.86), c.guide, watcher.deep, watcher.glance, watcher.known);
        if (gone || paused) continue;
        const counted = watcher.see(found);
        mood = watcher.state;
        if (mood !== "counted") last = null;
        if (counted) count(counted);
        error = "";
      } catch (e) {
        error = String(e);
        await wait(1000);
      }
      // A breath between pictures: the phone stays cool and the screen smooth.
      await wait(Math.max(40, 120 - (performance.now() - began)));
    }
  }

  /** A tap on the camera's picture: another copy of the card that is there. */
  function another() {
    if (!last) return;
    addLine(lines, last);
    again = false;
    flash++;
    buzz(15);
  }

  /** Lists a card, once: identical cards are only added by a tap. False: it was already there. */
  function count(found: Scanned): boolean {
    const p = found.printings[0];
    if (p.token) {
      note = ts.token(p.name);
      buzz(30);
      return true;
    }
    note = "";
    last = $state.snapshot(found) as Scanned;
    again = !!already(lines, found);
    if (again) return false;
    addLine(lines, found);
    flash++;
    buzz(found.exact ? 15 : 40);
    return true;
  }

  /** Photos of cards, one card each. */
  async function photos(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const files = [...(input.files ?? [])];
    input.value = "";
    let missed = 0;
    let twice = 0;
    note = "";
    for (const [i, file] of files.entries()) {
      busy = ts.readingPhoto(i + 1, files.length);
      try {
        const img = await createImageBitmap(file);
        const found = await scanPhoto(await jpeg(img, 0, 0, img.width, img.height, 1900, 0.9));
        img.close();
        if (!found) missed++;
        else if (!count(found)) twice++;
      } catch {
        missed++;
      }
    }
    busy = "";
    last = null;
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

  const says = $derived(
    camera === "starting" ? ts.starting : paused ? ts.pause : mood === "reading" ? ts.holdOn : last ? (again ? ts.again : ts.nextCard) : ts.aim,
  );
  const day = (d: string) => new Date(d).toLocaleDateString(locale, { day: "numeric", month: "long", year: "numeric" });
</script>

{#snippet photoButton(primary: boolean)}
  <label class="photo" class:primary class:off={!!busy}>
    <Images size={18} /> <span>{ts.choosePhotos}</span>
    <input type="file" accept="image/*" multiple onchange={photos} disabled={!!busy} />
  </label>
{/snippet}

<div class="scan" style={vars} use:portal data-noswipe role="dialog" aria-label={ts.title}>
  <section class="view">
    {#if camera === "on" || camera === "starting"}
      <!-- svelte-ignore a11y_media_has_caption -->
      <video bind:this={video} playsinline muted autoplay></video>
      <div class="hole">
        <div class="frame {mood}" class:again class:paused bind:this={frame}>
          {#key flash}{#if flash}<i class="flash"></i>{/if}{/key}
        </div>
      </div>
      {#if last && !paused}<button class="tap" onclick={another} aria-label={ts.addCopy(cn(last.printings[0].name))}></button>{/if}
      <p class="says" role="status">{busy || says}</p>
    {:else}
      <div class="nocam">
        <p>{camera === "refused" ? ts.refused : ts.noCamera}</p>
        {@render photoButton(true)}
        {#if busy}<p class="muted" role="status">{busy}</p>{/if}
      </div>
    {/if}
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
      <ul>
        {#each lines as l, i (l.key)}
          <li>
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
      <button class="danger" onclick={() => ((lines = []), (last = null), watcher.forget(), (emptying = false))}>{ts.clear}</button>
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
  /* The frame: a card's shape, as big as fits; the rest of the picture is darkened. */
  .hole {
    position: absolute;
    inset: calc(68px + env(safe-area-inset-top)) 14px 50px;
    display: grid;
    place-items: center;
    container-type: size;
  }
  .frame {
    position: relative;
    width: min(100cqw, 100cqh * 63 / 88);
    aspect-ratio: 63 / 88;
    border-radius: 4.75% / 3.4%;
    border: 2px solid rgba(255, 255, 255, 0.85);
    box-shadow: 0 0 0 200vmax rgba(0, 0, 0, 0.45);
    transition: border-color 150ms;
  }
  .frame.reading {
    border-color: var(--a1);
  }
  .frame.counted {
    border-color: var(--win);
  }
  .frame.counted.again {
    border-color: var(--warn);
  }
  /* The whole picture can be tapped; the header stays above it. */
  .tap {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    border: 0;
    border-radius: 0;
    background: none;
    cursor: pointer;
  }
  .tap:focus-visible {
    outline: 3px solid var(--a1);
    outline-offset: -6px;
  }
  .frame.paused {
    border-style: dashed;
  }
  .flash {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: var(--win);
    opacity: 0;
    animation: flash 350ms ease-out;
    pointer-events: none;
  }
  @keyframes flash {
    from {
      opacity: 0.55;
    }
  }
  .says {
    position: absolute;
    left: 50%;
    bottom: 10px;
    transform: translateX(-50%);
    margin: 0;
    padding: 4px 14px;
    border-radius: 999px;
    background: rgba(0, 0, 0, 0.7);
    color: #fff;
    font-size: 14px;
    width: max-content;
    max-width: calc(100% - 24px);
    text-align: center;
    pointer-events: none;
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
    border-radius: 12px;
    background: linear-gradient(135deg, var(--f1), var(--f2));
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
    border-radius: 999px;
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
    border-radius: 10px;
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
    border-radius: 12px;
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
  @media (prefers-reduced-motion: reduce) {
    .flash {
      animation: none;
    }
  }
</style>
