<script lang="ts">
  import { tick } from "svelte";
  import { t } from "$lib/i18n";
  import { cn, nameHas } from "$lib/cardnames.svelte";
  const tpm = t.playmat;
  // Playmat (round 41): a solo table to try a deck, full screen and always dark, the commander's art as
  // the mat. Touch a card on the battlefield to tap it; hold it (or right-click) for its actions; swipe
  // a card of the hand up to play it. The battlefield sorts itself (creatures, other permanents, lands
  // and mana rocks, same lands stacked). On a computer, cards drag between zones and keys work.
  // The game rules are in lib/playmat.ts (plain data, so a later online mode can share them).
  import ArrowDownToLine from "@lucide/svelte/icons/arrow-down-to-line";
  import ArrowUpToLine from "@lucide/svelte/icons/arrow-up-to-line";
  import BookOpen from "@lucide/svelte/icons/book-open";
  import ChevronLeft from "@lucide/svelte/icons/chevron-left";
  import Copy from "@lucide/svelte/icons/copy";
  import Crown from "@lucide/svelte/icons/crown";
  import Dices from "@lucide/svelte/icons/dices";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import Hand from "@lucide/svelte/icons/hand";
  import Heart from "@lucide/svelte/icons/heart";
  import Layers from "@lucide/svelte/icons/layers";
  import Minus from "@lucide/svelte/icons/minus";
  import Play from "@lucide/svelte/icons/play";
  import Plus from "@lucide/svelte/icons/plus";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import RotateCw from "@lucide/svelte/icons/rotate-cw";
  import Search from "@lucide/svelte/icons/search";
  import Shuffle from "@lucide/svelte/icons/shuffle";
  import Skull from "@lucide/svelte/icons/skull";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import Undo2 from "@lucide/svelte/icons/undo-2";
  import X from "@lucide/svelte/icons/x";
  import { cardImage, keep, playDeck, remember, type PlayDeck } from "$lib/api";
  import { backable } from "$lib/back";
  import { dragClose } from "$lib/dragclose";
  import { portal } from "$lib/portal";
  import { keepScreenOn } from "$lib/wakelock";
  import CardDetailView from "$lib/CardDetailView.svelte";
  import { buzz } from "$lib/prefs.svelte";
  import { screen } from "$lib/size.svelte";
  import { accentVars } from "$lib/palette";
  import { designVars } from "$lib/designs";
  import { theme } from "$lib/theme.svelte";
  import {
    ZONE_NAMES,
    copyOf,
    createToken,
    draw,
    find,
    handFacts,
    isCreature,
    isLand,
    keepHand,
    mill,
    move,
    mulligan,
    mulliganSize,
    newGame,
    nextTurn,
    play,
    roll,
    rows,
    shuffleLibrary,
    tax,
    toggleTap,
    untapAll,
    card as cardIn,
    type Game,
    type PCard,
    type Pile,
    type Zone,
  } from "$lib/playmat";

  let { deckId, fresh = false, onclose }: { deckId: number; fresh?: boolean; onclose: () => void } = $props();

  let deck = $state<PlayDeck | null>(null);
  let g = $state<Game | null>(null);
  let history = $state<string[]>([]);
  let error = $state("");
  let menuFor = $state<number | null>(null); // card whose actions are open
  let browse = $state<Zone | "top" | "tokens" | "log" | null>(null);
  let topCount = $state(3);
  let searchText = $state("");
  let kind = $state<string | null>(null); // library search chip
  let more = $state(false); // the ... menu
  let detail = $state<string | null>(null); // Card details (oracle id)
  let toast = $state("");

  const wide = $derived(screen.size !== "phone");
  const side = $derived(screen.size === "short"); // phone held sideways: no room for the log
  const pc = $derived(screen.size === "pc");

  $effect(() => backable(() => onclose()));
  $effect(() => (menuFor != null ? backable(() => void (menuFor = null)) : undefined));
  $effect(() => (browse ? backable(() => void (browse = null)) : undefined));
  $effect(() => (more ? backable(() => void (more = false)) : undefined));

  // Keep the screen on, like Play a game.
  $effect(keepScreenOn);

  $effect(() => {
    void deckId;
    load();
  });

  async function load() {
    try {
      deck = await playDeck(deckId);
      // The game in progress survives the app reloading, as long as the decklist is unchanged.
      const saved = remember<{ list: string; game: Game } | null>(`game.${deckId}`, null);
      if (!fresh && saved && saved.list === listKey()) {
        history = [];
        g = saved.game;
      } else start();
    } catch (e) {
      error = String(e);
    }
  }

  const listKey = () => (deck ? deck.cards.map((c) => `${c.scryfall_id}:${c.qty}`).join(",") : "");
  $effect(() => {
    if (g && deck) keep(`game.${deckId}`, { list: listKey(), game: $state.snapshot(g) });
  });

  function start() {
    if (!deck) return;
    history = [];
    g = newGame(deck.cards);
    menuFor = null;
    browse = null;
    more = false;
  }

  /** Runs a change on the game, keeping the state before it for Undo. */
  function act(f: (g: Game) => void) {
    if (!g) return;
    history.push(JSON.stringify($state.snapshot(g)));
    if (history.length > 60) history.shift();
    f(g);
  }
  function undo() {
    const last = history.pop();
    if (last) g = JSON.parse(last);
    menuFor = null;
  }
  function say(m: string) {
    toast = m;
    setTimeout(() => toast === m && (toast = ""), 2500);
  }

  // ---------- Touch, hold, right-click, drag ----------
  let holdTimer: ReturnType<typeof setTimeout> | null = null;
  let mousePress = false; // a mouse button is down on a card (no long press with a mouse)
  let held = false;
  let swiping = false;
  let startXY = [0, 0];
  let lifted = $state<number | null>(null); // the hand's card under the finger
  // Dragging a card with the mouse (and any pointer on tablet and PC layouts): a picture follows the pointer,
  // the zone under it lights up, letting go moves the card there (from the hand onto the battlefield = play it).
  // The browser's own drag and drop is not used: the desktop app's window does not pass it through.
  let drag = $state<{ id: number; from: Zone; x: number; y: number } | null>(null);
  let dragFrom: { id: number; from: Zone } | null = null;
  let over = $state<Zone | null>(null); // the zone under a dragged card
  // A hand card being swiped: it follows the finger; far enough up, the battlefield glows ("armed").
  let pull = $state<{ id: number; dx: number; dy: number } | null>(null);
  const armed = $derived(
    (!!pull && pull.dy < -50 && Math.abs(pull.dy) > 1.5 * Math.abs(pull.dx)) || (drag?.from === "hand" && over === "battlefield"),
  );
  // A tap is acted on in the click that follows it, not on pointerup: an overlay opened on pointerup
  // would get that click on whatever button it put under the finger (a hand card went to the library).
  let tapped: number | null = null;

  function down(e: PointerEvent, c: PCard, zone: Zone) {
    if (e.button !== 0) return;
    held = false;
    swiping = false;
    tapped = null;
    mousePress = false;
    startXY = [e.clientX, e.clientY];
    dragFrom = null;
    if (e.pointerType === "mouse" || wide) {
      dragFrom = { id: c.id, from: zone };
      try {
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      } catch {
        // not a live pointer (synthetic events)
      }
      // The mouse opens a card's actions with a right click, not by holding the button.
      if (e.pointerType === "mouse") {
        mousePress = true;
        return;
      }
    }
    if (zone === "hand" && !dragFrom) {
      lifted = c.id;
      // The card keeps getting the finger's moves while it is swiped beyond its own edges.
      try {
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      } catch {
        // not a live pointer (synthetic events)
      }
    }
    holdTimer = setTimeout(() => {
      held = true;
      lifted = null;
      pull = null;
      menuFor = c.id;
      buzz(20);
    }, 450);
  }
  function moved(e: PointerEvent, c: PCard, zone: Zone) {
    const dx = e.clientX - startXY[0];
    const dy = e.clientY - startXY[1];
    if (dragFrom && (drag || Math.hypot(dx, dy) > 8)) {
      cancelHold();
      drag = { ...dragFrom, x: e.clientX, y: e.clientY };
      over = zoneAt(e.clientX, e.clientY);
      return;
    }
    if (Math.hypot(dx, dy) > 10) {
      if (holdTimer) swiping = true;
      cancelHold();
    }
    if (swiping && zone === "hand" && !held) {
      const was = armed;
      pull = { id: c.id, dx, dy: Math.min(dy, 0) };
      if (armed && !was) buzz(8);
    }
  }
  function cancelHold() {
    if (holdTimer) clearTimeout(holdTimer);
    holdTimer = null;
  }
  /** The zone under the pointer (the dragged picture lets the pointer through). */
  function zoneAt(x: number, y: number): Zone | null {
    const el = document.elementFromPoint(x, y)?.closest("[data-zone]") as HTMLElement | null;
    return (el?.dataset.zone as Zone | undefined) ?? null;
  }
  function up(e: PointerEvent, c: PCard, zone: Zone) {
    lifted = null;
    dragFrom = null;
    if (drag) {
      mousePress = false;
      const to = over;
      const { id, from } = drag;
      drag = null;
      over = null;
      cancelHold();
      if (to && to !== from) act((g) => (from === "hand" && to === "battlefield" ? play(g, id) : move(g, id, to)));
      return;
    }
    // Swipe a card of the hand upwards: play it.
    if (swiping) {
      swiping = false;
      const play_ = zone === "hand" && armed;
      pull = null;
      if (play_) {
        act((g) => play(g, c.id));
        buzz(10);
      }
      return;
    }
    if (mousePress) {
      mousePress = false;
      tapped = c.id;
      return;
    }
    if (!holdTimer) return; // already held
    cancelHold();
    if (!held) tapped = c.id;
  }
  /** The click after a tap (or Enter on a focused card): tap a permanent, open any other card
   *  (shown big with its actions). */
  function clicked(e: MouseEvent, c: PCard, zone: Zone) {
    const keyboard = e.detail === 0;
    if (tapped !== c.id && !keyboard) return;
    tapped = null;
    if (zone === "battlefield") act((g) => toggleTap(g, c.id));
    else menuFor = c.id;
  }
  function context(e: MouseEvent, c: PCard) {
    e.preventDefault();
    cancelHold();
    menuFor = c.id;
  }

  const dropZone = (zone: Zone) => ({ "data-zone": zone });

  /** The commander's art as the mat: drawn once, very small, into a canvas the page stretches over the
   *  screen (the stretching blurs it). A CSS blur over the whole screen was redone on every change and
   *  made the mat crawl on the PC (Linux's WebKitGTK). */
  function softArt(canvas: HTMLCanvasElement, url: string) {
    let gone = false;
    const draw = (src: string) => {
      const img = new Image();
      img.onload = () => {
        if (gone) return;
        // Halving a few times keeps the colours smooth (one big step would pick scattered pixels).
        let from: CanvasImageSource = img;
        let w = img.naturalWidth;
        let h = img.naturalHeight;
        while (w > 64) {
          const step = document.createElement("canvas");
          step.width = Math.max(32, Math.round(w / 2));
          step.height = Math.max(1, Math.round((h * step.width) / w));
          step.getContext("2d")!.drawImage(from, 0, 0, step.width, step.height);
          from = step;
          w = step.width;
          h = step.height;
        }
        canvas.width = w;
        canvas.height = h;
        const ctx = canvas.getContext("2d")!;
        ctx.drawImage(from, 0, 0, w, h);
      };
      img.src = src;
    };
    draw(url);
    return {
      update: draw,
      destroy: () => (gone = true),
    };
  }

  // ---------- Keys (computer) ----------
  let hovered: number | null = null;
  function key(e: KeyboardEvent) {
    if (!g || e.target instanceof HTMLInputElement) return;
    if (e.key === "Escape") {
      if (detail) return;
      e.preventDefault();
      if (menuFor != null) menuFor = null;
      else if (browse) browse = null;
      else if (more) more = false;
      else onclose();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      return undo();
    }
    if (e.ctrlKey || e.metaKey || e.altKey || menuFor != null || browse || more || detail) return;
    const k = e.key.toLowerCase();
    if (k === "d") act((g) => draw(g));
    else if (k === "n") act(nextTurn);
    else if (k === "u") act(untapAll);
    else if (k === "s") openSearch();
    else if (k === "t") browse = "tokens";
    else if (k === " " && hovered != null && find(g, hovered)?.[0] === "battlefield") {
      const id = hovered;
      act((g) => toggleTap(g, id));
    } else return;
    e.preventDefault();
  }

  // ---------- What the screen shows ----------
  const field = $derived(g ? rows(g) : { creatures: [], others: [], mana: [] });
  const menuCard = $derived(g && menuFor != null ? cardIn(g, menuFor) : null);
  const menuZone = $derived(g && menuFor != null ? (find(g, menuFor)?.[0] ?? null) : null);
  const commanderArt = $derived.by(() => {
    const c = deck?.cards.find((c) => c.commander);
    return c ? cardImage(c.scryfall_id, "art_crop") : null;
  });
  const lands = $derived(g?.zones.battlefield.filter(isLand).length ?? 0);
  const untappedLands = $derived(g?.zones.battlefield.filter((c) => isLand(c) && !c.tapped).length ?? 0);
  const facts = $derived(g ? handFacts(g.zones.hand) : null);

  const KINDS: [string, RegExp][] = [
    ["Lands", /\bLand\b/],
    ["Creatures", /\bCreature\b/],
    ["Instants", /\bInstant\b/],
    ["Sorceries", /\bSorcery\b/],
    ["Artifacts", /\bArtifact\b/],
    ["Enchantments", /\bEnchantment\b/],
    ["Planeswalkers", /\bPlaneswalker\b/],
  ];
  const browsed = $derived.by(() => {
    if (!g || !browse || browse === "tokens" || browse === "log") return [];
    if (browse === "top") return g.zones.library.slice(0, topCount);
    if (browse === "library") {
      const q = searchText.trim().toLowerCase();
      const re = KINDS.find(([k]) => k === kind)?.[1];
      return [...g.zones.library]
        .filter((c) => !q || nameHas(c.name, c.oracleId, q) || c.typeLine.toLowerCase().includes(q))
        .filter((c) => !re || re.test(c.typeLine))
        .sort((a, b) => a.name.localeCompare(b.name));
    }
    return [...g.zones[browse]].reverse();
  });
  function openSearch() {
    searchText = "";
    kind = null;
    browse = "library";
  }

  const spell = (c: PCard) => /\b(Instant|Sorcery)\b/.test(c.typeLine.split(" // ")[0]) && !c.flipped;
  const img = (c: PCard, size: "small" | "normal" = "small") => cardImage(c.scryfallId, size, c.flipped);

  /** Moves the open card and closes its menu; a card taken from a library search shuffles it.
   *  "Play it" from the hand or the command zone casts instants and sorceries into the graveyard. */
  function send(to: Zone, bottom = false) {
    const id = menuFor;
    if (id == null) return;
    const searching = browse === "library";
    const casting = to === "battlefield" && (menuZone === "hand" || menuZone === "command");
    act((g) => {
      if (casting) play(g, id);
      else move(g, id, to, bottom);
      if (searching && to !== "library") shuffleLibrary(g);
    });
    menuFor = null;
    if (searching) browse = null;
  }
  function rolled(sides: number) {
    let n = 0;
    act((g) => (n = roll(g, sides)));
    more = false;
    say(sides === 2 ? (n === 1 ? tpm.heads : tpm.tails) : `d${sides}: ${n}`);
  }

  // ---------- Card sizes on big screens ----------
  // Sizes are made for a 1440×900 window; a bigger window scales them up (`kk`: hand, piles, left column),
  // and the battlefield too (`k`), shrinking back step by step while its cards would not fit without scrolling.
  let winW = $state(0);
  let winH = $state(0);
  const kk = $derived(wide && !side ? Math.min(2.4, Math.max(1, Math.min((winW - 530) / 1000, winH / 900))) : 1);
  let k = $state(1);
  let fieldEl = $state<HTMLElement | null>(null);
  $effect(() => {
    void field;
    k = kk; // the field changed: start again from the largest size
  });
  $effect(() => {
    const now = k;
    const el = fieldEl;
    if (!el || now <= 1) return;
    tick().then(() => {
      if (k === now && el.scrollHeight > el.clientHeight + 1) k = Math.max(1, Math.round(now * 92) / 100);
    });
  });

  // ---------- The hand, fanned out to fit ----------
  let handWidth = $state(0);
  const handCard = $derived((pc ? 128 : wide ? 118 : 112) * kk);
  function fanAt(i: number, n: number) {
    const w = handCard;
    const step = n < 2 ? 0 : Math.min(w * 0.78, (handWidth - w - 8) / (n - 1));
    const left = (handWidth - (w + step * (n - 1))) / 2 + i * step;
    const mid = (n - 1) / 2;
    const turn = n < 2 ? 0 : (i - mid) * Math.min(3, 18 / n);
    const drop = Math.abs(i - mid) ** 2 * Math.min(2, 12 / n);
    return `left:${left}px;transform:translateY(${drop}px) rotate(${turn}deg)`;
  }

  // Always dark, in the light theme too: the accent has to be the dark theme's.
  const accent = $derived(
    Object.entries(theme.design === "khonsu" ? accentVars(theme.palette, true) : designVars(theme.design, theme.palette, true))
      .map(([k, v]) => `${k}:${v}`)
      .join(";"),
  );
</script>

<svelte:window onkeydown={key} bind:innerWidth={winW} bind:innerHeight={winH} />

{#snippet face(c: PCard, size: "small" | "normal" = "small")}
  <img decoding="async" src={img(c, size)} alt={cn(c.name, c.oracleId)} draggable="false" />
  {#if c.zombie}<span class="zmark">Zombie 2/2</span>{:else if c.token}<span class="zmark tok">{tpm.token}</span>{/if}
  {#if c.counters}<span class="ct" class:neg={c.counters < 0}>{c.counters > 0 ? `+${c.counters}` : c.counters}</span>{/if}
{/snippet}

{#snippet cardView(c: PCard, zone: Zone, n = 1)}
  <button
    class="pc"
    class:tapped={c.tapped}
    class:dragged={drag?.id === c.id}
    data-nodrag
    onpointerdown={(e) => down(e, c, zone)}
    onpointermove={(e) => moved(e, c, zone)}
    onpointerup={(e) => up(e, c, zone)}
    onpointercancel={() => (cancelHold(), (swiping = false), (lifted = null), (pull = null), (drag = null), (dragFrom = null), (over = null))}
    onclick={(e) => clicked(e, c, zone)}
    onpointerenter={() => (hovered = c.id)}
    onpointerleave={() => hovered === c.id && (hovered = null)}
    oncontextmenu={(e) => context(e, c)}
    title={cn(c.name, c.oracleId)}
  >
    {@render face(c)}
    {#if n > 1}<span class="many">×{n}</span>{/if}
  </button>
{/snippet}

{#snippet pile(p: Pile)}
  <div class="slot" class:t={p.cards[0].tapped}>{@render cardView(p.cards[0], "battlefield", p.cards.length)}</div>
{/snippet}

{#snippet back(count: number)}
  <span class="back"><i><Layers size={16} /></i><b>{count}</b></span>
{/snippet}

{#snippet piles()}
  <div class="piles">
    <div class="z cmd" {...dropZone("command")} class:over={over === "command"}>
      <div class="zl">{tpm.command}</div>
      <div class="zrow">
        {#each g!.zones.command as c (c.id)}{@render cardView(c, "command")}{:else}<span class="empty">—</span>{/each}
      </div>
      {#each g!.zones.command.filter((c) => c.casts) as c (c.id)}
        <small class="tax"><Crown size={12} /> {tpm.tax(tax(c), g!.zones.command.length > 1 ? cn(c.name, c.oracleId).split(",")[0] : "")}</small>
      {/each}
    </div>
    <button class="z" onclick={() => act((g) => draw(g))} {...dropZone("library")} class:over={over === "library"} title={tpm.drawCard}>
      <span class="zl">{tpm.library}</span>{@render back(g!.zones.library.length)}
    </button>
    <button class="z" onclick={() => (browse = "graveyard")} {...dropZone("graveyard")} class:over={over === "graveyard"}>
      <span class="zl">{tpm.graveyard}</span>
      {#if g!.zones.graveyard.length}
        {@const top = g!.zones.graveyard[g!.zones.graveyard.length - 1]}
        <span class="ztop"><img src={img(top)} alt={top.name} draggable="false" /><b class="many">{g!.zones.graveyard.length}</b></span>
      {:else}<span class="dash">0</span>{/if}
    </button>
    <button class="z" onclick={() => (browse = "exile")} {...dropZone("exile")} class:over={over === "exile"}>
      <span class="zl">{tpm.exile}</span>
      {#if g!.zones.exile.length}
        {@const top = g!.zones.exile[g!.zones.exile.length - 1]}
        <span class="ztop"><img src={img(top)} alt={top.name} draggable="false" /><b class="many">{g!.zones.exile.length}</b></span>
      {:else}<span class="dash">0</span>{/if}
    </button>
  </div>
{/snippet}

{#snippet life()}
  <div class="life">
    <button onclick={() => act((g) => (g.life -= 1))} aria-label={tpm.loseLife}><Minus size={17} /></button>
    <b><Heart size={15} />{g!.life}</b>
    <button onclick={() => act((g) => (g.life += 1))} aria-label={tpm.gainLife}><Plus size={17} /></button>
  </div>
{/snippet}

{#snippet actions(column = false)}
  <div class="acts" class:column>
    <button class="btn" onclick={() => act((g) => draw(g))}><Plus size={16} />{tpm.draw}</button>
    <button class="btn" onclick={openSearch}><Search size={16} />{tpm.search}</button>
    <button class="btn" onclick={() => (browse = "tokens")}><Sparkles size={16} />{tpm.tokens}</button>
    {#if column}<button class="btn" onclick={() => rolled(6)}><Dices size={16} />{tpm.dice}</button>{/if}
    <button class="btn acc" onclick={() => (act(nextTurn), buzz(10))}><RefreshCw size={16} />{tpm.nextTurnBtn}{column && !side ? tpm.untapDrawHint : ""}</button>
  </div>
{/snippet}

{#snippet logList()}
  <ol class="log">
    {#each g!.log as l, i (i)}
      {@const m = /^T(\d+) · (.*)$/.exec(l)}
      <li>{#if m}<small>T{m[1]}</small>{m[2]}{:else}{l}{/if}</li>
    {/each}
  </ol>
{/snippet}

{#snippet battlefield()}
  <div class="field" bind:this={fieldEl} {...dropZone("battlefield")} class:over={over === "battlefield"} class:armed>
    {#if pull}<div class="playhere" class:on={armed}>{armed ? tpm.letGo : tpm.swipeUp}</div>{/if}
    {#if !g!.zones.battlefield.length}
      <p class="hint">{tpm.handHint}</p>
    {/if}
    {#if field.creatures.length}<div class="frow big">{#each field.creatures as p (p.key)}{@render pile(p)}{/each}</div>{/if}
    {#if field.others.length}<div class="frow mid">{#each field.others as p (p.key)}{@render pile(p)}{/each}</div>{/if}
    {#if field.mana.length}<div class="frow small">{#each field.mana as p (p.key)}{@render pile(p)}{/each}</div>{/if}
  </div>
{/snippet}

{#snippet hand()}
  <div class="handzone" {...dropZone("hand")} class:over={over === "hand"}>
    <div class="hhead"><span class="zl">{tpm.hand(g!.zones.hand.length)}</span>{#if screen.touch}<span class="hint small">{tpm.swipeCard}</span>{/if}</div>
    <div class="fan" bind:clientWidth={handWidth} style:--hw="{handCard}px">
      {#each g!.zones.hand as c, i (c.id)}
        <div
          class="fc"
          class:lift={lifted === c.id}
          class:pulled={pull?.id === c.id}
          class:armed={pull?.id === c.id && armed}
          style={fanAt(i, g!.zones.hand.length)}
          style:translate={pull?.id === c.id ? `${pull.dx}px ${pull.dy}px` : undefined}
        >
          {@render cardView(c, "hand")}
        </div>
      {/each}
    </div>
  </div>
{/snippet}

<div class="mat" style={accent} class:wide class:side class:pcsize={pc} style:--k={k} style:--kk={kk} use:portal data-noswipe>
  {#if commanderArt}<canvas class="art" use:softArt={commanderArt}></canvas>{/if}
  <div class="shade"></div>

  {#if error}
    <div class="center"><p>{error}</p><button class="btn" onclick={onclose}>{tpm.back}</button></div>
  {:else if !g}
    <div class="center"><p class="hint">{tpm.shuffling}</p></div>
  {:else if !wide}
    <!-- ---------- Phone upright ---------- -->
    <div class="phone">
      <div class="top">
        <button class="rb" onclick={onclose} aria-label={tpm.back}><ChevronLeft size={20} /></button>
        <div class="ttl"><b>{tpm.turnLands(g.turn, lands, untappedLands)}</b><small>{tpm.landsOpen(lands, untappedLands)}</small></div>
        {@render life()}
        <button class="rb" disabled={!history.length} onclick={undo} aria-label={tpm.undo}><Undo2 size={18} /></button>
        <button class="rb" onclick={() => (more = true)} aria-label={tpm.more}><Ellipsis size={18} /></button>
      </div>
      {@render piles()}
      {@render battlefield()}
      {@render hand()}
      {@render actions()}
    </div>
  {:else}
    <!-- ---------- Sideways phone, tablet, computer: three columns ---------- -->
    <div class="cols">
      <aside class="left">
        <div class="lhead">
          <button class="rb" onclick={onclose} aria-label={tpm.back}><ChevronLeft size={20} /></button>
          <div class="ttl"><b>{tpm.turnLands(g.turn, lands, untappedLands)}</b><small>{tpm.landsOpen(lands, untappedLands)}</small></div>
        </div>
        {@render life()}
        {@render piles()}
      </aside>
      <main class="middle">
        {@render battlefield()}
        {@render hand()}
      </main>
      <aside class="right glass">
        <div class="rhead">
          <button class="rb" disabled={!history.length} onclick={undo} aria-label={tpm.undo}><Undo2 size={18} /></button>
          <button class="rb" onclick={() => (more = true)} aria-label={tpm.more}><Ellipsis size={18} /></button>
        </div>
        {@render actions(true)}
        {#if !side}
          <div class="zl lh">{tpm.whatHappened}</div>
          {@render logList()}
          {#if pc}
            <div class="keys">
              <span><kbd>D</kbd>{tpm.keyDraw}</span><span><kbd>N</kbd>{tpm.keyNext}</span><span><kbd>U</kbd>{tpm.keyUntap}</span>
              <span><kbd>{t.common.key.space}</kbd>{tpm.keyTap}</span><span><kbd>S</kbd>{tpm.keySearch} · <kbd>T</kbd>{tpm.keyTokens}</span>
              <span><kbd>Ctrl Z</kbd>{tpm.keyUndo} · <kbd>{t.common.key.esc}</kbd>{tpm.keyBack}</span>
            </div>
          {/if}
        {/if}
      </aside>
    </div>
  {/if}

  <!-- ---------- Opening hand ---------- -->
  {#if g && !g.kept}
    <div class="opening">
      <button class="rb oback" onclick={onclose} aria-label={tpm.back}><ChevronLeft size={20} /></button>
      <div class="otitle">
        <h2>{tpm.openingHand}</h2>
        <p>
          {tpm.handLine(g.zones.hand.length, facts?.lands ?? 0, facts?.rocks ?? 0)}
          {#if g.mulligans}{tpm.mulligans(g.mulligans)}{:else}{tpm.freeMulligan}{/if}
        </p>
      </div>
      <div class="ohand">
        {#each g.zones.hand as c (c.id)}
          <button class="pc" onclick={() => (menuFor = c.id)} title={cn(c.name, c.oracleId)}>{@render face(c)}</button>
        {/each}
      </div>
      <div class="ofacts">
        <div><span>{tpm.lands}</span><b>{facts?.lands}</b></div>
        <div><span>{tpm.spells}</span><b>{facts?.spells}</b></div>
        {#if facts?.cheap.length}<div><span>{tpm.cheapest}</span><b>{facts.cheap.join(" · ")}</b></div>{/if}
      </div>
      <div class="obtns">
        <button class="btn acc big" onclick={() => act(keepHand)}>{tpm.keep(g.zones.hand.length)}</button>
        <button class="btn" disabled={mulliganSize(g.mulligans) === 0} onclick={() => act(mulligan)}>
          <Shuffle size={16} />{tpm.mulligan(mulliganSize(g.mulligans))}
        </button>
        <small class="hint">{tpm.mulliganHint}</small>
      </div>
    </div>
  {/if}

  <!-- ---------- The ... menu ---------- -->
  {#if more && g}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="dim" onclick={() => (more = false)}>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="menu" onclick={(e) => e.stopPropagation()}>
        <button onclick={() => (act(untapAll), (more = false))}><RotateCw size={17} />{tpm.untapAll}</button>
        <button onclick={() => ((browse = "top"), (more = false))}><Search size={17} />{tpm.lookTop}</button>
        <button onclick={() => (act((g) => mill(g, 1)), (more = false))}><Skull size={17} />{tpm.mill1}</button>
        <button onclick={() => (act(shuffleLibrary), (more = false), say(tpm.shuffled))}><Shuffle size={17} />{tpm.shuffle}</button>
        <div class="mrow">
          <button onclick={() => rolled(6)}><Dices size={17} />d6</button>
          <button onclick={() => rolled(20)}>d20</button>
          <button onclick={() => rolled(2)}>{tpm.coin}</button>
        </div>
        {#if !wide || side}<button onclick={() => ((browse = "log"), (more = false))}><BookOpen size={17} />{tpm.whatHappened}</button>{/if}
        <button class="danger" onclick={start}><RefreshCw size={17} />{tpm.newGame}</button>
      </div>
    </div>
  {/if}

  <!-- ---------- A zone's cards (search, graveyard, exile, top of library, tokens, log) ---------- -->
  {#if browse && g}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="dim" onclick={() => (browse = null)}>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="sheet tall" onclick={(e) => e.stopPropagation()}>
        <div class="handle"></div>
        <div class="shead">
          <h3>
            {#if browse === "tokens"}{tpm.tokens}{:else if browse === "log"}{tpm.whatHappened}{:else if browse === "top"}{tpm.topOfLibrary}{:else}{ZONE_NAMES[browse]}{/if}
            {#if browse !== "tokens" && browse !== "log"}<small>{browse === "library" ? tpm.nCards(g.zones.library.length) : browsed.length}</small>{/if}
          </h3>
          <button class="rb" onclick={() => (browse = null)} aria-label={t.common.close}><X size={17} /></button>
        </div>
        {#if browse === "log"}
          {@render logList()}
        {:else if browse === "tokens"}
          {#if deck?.tokens.length}
            <div class="bgrid">
              {#each deck.tokens as [id, name, type] (id)}
                <button class="pick" onclick={() => (act((g) => createToken(g, { scryfallId: id, name, typeLine: type ?? "Token" })), (browse = null))}>
                  <img loading="lazy" decoding="async" src={cardImage(id)} alt={name} />
                  <span>{name}</span>
                </button>
              {/each}
            </div>
          {:else}
            <p class="hint">{tpm.noTokens}</p>
          {/if}
          <p class="hint">{tpm.copiesHint}</p>
        {:else}
          {#if browse === "top"}
            <div class="stepper">
              <span>{tpm.howMany}</span>
              <button onclick={() => (topCount = Math.max(1, topCount - 1))} aria-label={tpm.fewer}><Minus size={15} /></button>
              <b>{topCount}</b>
              <button onclick={() => (topCount = Math.min(g!.zones.library.length, topCount + 1))} aria-label={tpm.more}><Plus size={15} /></button>
            </div>
            <p class="hint">{tpm.topHint}</p>
          {:else if browse === "library"}
            <label class="find"><Search size={17} /><input placeholder={tpm.nameOrType} bind:value={searchText} /><small>{tpm.found(browsed.length)}</small></label>
            <div class="chips">
              {#each KINDS as [k] (k)}
                <button class="chip" class:on={kind === k} onclick={() => (kind = kind === k ? null : k)}>{tpm.kinds[k] ?? k}</button>
              {/each}
            </div>
          {/if}
          <div class="bgrid">
            {#each browsed as c (c.id)}
              <button class="pick" onclick={() => (menuFor = c.id)} title={cn(c.name, c.oracleId)}><img loading="lazy" decoding="async" src={img(c)} alt={cn(c.name, c.oracleId)} /></button>
            {:else}
              <p class="hint">{tpm.empty}</p>
            {/each}
          </div>
          {#if browse === "library"}
            <button class="btn wide-btn" onclick={() => (act(shuffleLibrary), (browse = null))}>{tpm.doneShuffle}</button>
          {/if}
        {/if}
      </div>
    </div>
  {/if}

  <!-- ---------- One card, big, with its actions (like Collection's card view; swipe down closes) ---------- -->
  {#if menuCard && menuZone}
    {@const c = menuCard}
    {@const close = () => (menuFor = null)}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="dim top-layer" onclick={close}></div>
    <div class="cardview" use:dragClose={close} role="dialog" aria-modal="true" aria-label={cn(c.name, c.oracleId)}>
      <div class="grab"></div>
      <div class="cvpic">
        {@render face(c, "normal")}
      </div>
      <div class="cvside">
        <div class="shead">
          <div class="cname">
            <b>{cn(c.name, c.oracleId)}</b>
            <small>{ZONE_NAMES[menuZone]}{c.tapped ? tpm.tapped : ""}{c.zombie ? tpm.zombieToken : c.token ? tpm.tokenSuffix : ""}{c.commander && c.casts ? tpm.taxSuffix(tax(c)) : ""}</small>
          </div>
          {#if menuZone === "battlefield"}
            <div class="stepper" title={tpm.counters}>
              <button onclick={() => act((g) => (cardIn(g, c.id)!.counters -= 1))} aria-label={tpm.minusCounter}><Minus size={15} /></button>
              <b>{c.counters > 0 ? `+${c.counters}` : c.counters}</b>
              <button onclick={() => act((g) => (cardIn(g, c.id)!.counters += 1))} aria-label={tpm.plusCounter}><Plus size={15} /></button>
            </div>
          {/if}
          <span class="cvbtns">
            {#if c.hasBack}
              <button class="rb" onclick={() => act((g) => (cardIn(g, c.id)!.flipped = !c.flipped))} aria-label={tpm.turnOver} title={tpm.turnOver}><RefreshCw size={17} /></button>
            {/if}
            <button class="rb" onclick={close} aria-label={t.common.close}><X size={17} /></button>
          </span>
        </div>
        <div class="agrid">
          {#if menuZone === "battlefield"}
            <button class="acc" onclick={() => (act((g) => toggleTap(g, c.id)), close())}><RotateCw size={18} />{c.tapped ? tpm.untap : tpm.tap}</button>
          {:else}
            <button class="acc" onclick={() => send("battlefield")}>
              <Play size={18} />{menuZone === "hand" || menuZone === "command" ? (spell(c) ? tpm.castIt : tpm.playIt) : tpm.battlefield}
            </button>
          {/if}
          {#if menuZone !== "hand"}<button onclick={() => send("hand")}><Hand size={18} />{menuZone === "battlefield" ? tpm.backToHand : tpm.toHand}</button>{/if}
          {#if menuZone !== "graveyard"}<button onclick={() => send("graveyard")}><Skull size={18} />{tpm.graveyard}</button>{/if}
          {#if menuZone !== "exile"}<button onclick={() => send("exile")}><X size={18} />{tpm.exile}</button>{/if}
          {#if c.commander && menuZone !== "command"}<button onclick={() => send("command")}><Crown size={18} />{tpm.commandZone}</button>{/if}
          {#if !c.token}
            {#if menuZone !== "library"}<button onclick={() => send("library")}><ArrowUpToLine size={18} />{tpm.libraryTop}</button>{/if}
            <button onclick={() => send("library", true)}><ArrowDownToLine size={18} />{tpm.libraryBottom}</button>
          {/if}
          {#if (menuZone === "battlefield" || menuZone === "graveyard") && !c.zombie}
            <button onclick={() => (act((g) => copyOf(g, c.id, false)), close())}><Copy size={18} />{tpm.tokenCopy}</button>
            {#if isCreature(c)}
              <button onclick={() => (act((g) => copyOf(g, c.id, true)), close())}><Skull size={18} />{tpm.zombieCopy}</button>
            {/if}
          {/if}
          {#if c.oracleId}<button onclick={() => (detail = c.oracleId!)}><BookOpen size={18} />{tpm.cardDetails}</button>{/if}
        </div>
        <p class="hint small">{screen.touch ? tpm.sheetHintTouch : tpm.sheetHintMouse}</p>
      </div>
    </div>
  {/if}

  {#if toast}<div class="toast">{toast}</div>{/if}
  {#if drag && g}
    {@const at = find(g, drag.id)}
    {#if at}<div class="ghost" style:left="{drag.x}px" style:top="{drag.y}px">{@render face(g.zones[at[0]][at[1]])}</div>{/if}
  {/if}
</div>

{#if detail}<CardDetailView page="decks" oracleId={detail} onclose={() => (detail = null)} />{/if}

<style>
  .mat {
    position: fixed;
    inset: 0;
    z-index: 46; /* above the tab bar (45), under the app's sheets (50) so Card details shows on top */
    overflow: hidden;
    background: #07070c;
    color: #fff;
    user-select: none;
    -webkit-user-select: none;
    --line: rgba(255, 255, 255, 0.14);
    --chip: rgba(20, 18, 30, 0.8);
    --dimtext: rgba(255, 255, 255, 0.62);
  }
  .art {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: 50% 25%;
    opacity: 0.55;
  }
  .shade {
    position: absolute;
    inset: 0;
    background: radial-gradient(ellipse at 50% 40%, rgba(8, 7, 14, 0.35), rgba(8, 7, 14, 0.88) 75%);
  }
  .center {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    gap: 12px;
    text-align: center;
    padding: 20px;
  }
  .hint {
    color: var(--dimtext);
    font-size: 0.82rem;
    margin: 0;
  }
  .hint.small {
    font-size: 0.75rem;
  }
  button {
    font: inherit;
    color: inherit;
  }
  .rb {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    flex: none;
    display: grid;
    place-items: center;
    background: var(--chip);
    border: 1px solid var(--line);
    padding: 0;
  }
  .rb:disabled {
    opacity: 0.4;
  }
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 10px 12px;
    border-radius: var(--r-pill);
    border: 1px solid var(--line);
    background: var(--chip);
    font-size: 0.86rem;
    white-space: nowrap;
  }
  .btn.acc,
  .agrid button.acc {
    background: var(--fill);
    border-color: transparent;
    color: var(--on-accent, #fff);
    box-shadow: 0 0 18px var(--glow);
  }
  .btn:disabled {
    opacity: 0.45;
  }
  .ttl {
    flex: 1;
    min-width: 0;
    line-height: 1.2;
  }
  .ttl b {
    display: block;
    font-size: 1.05rem;
    font-weight: 600;
  }
  .ttl small {
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ttl small,
  .zl {
    font-size: 0.75rem;
    color: var(--dimtext);
  }
  .zl {
    letter-spacing: 0.08em;
    text-transform: uppercase;
    font-size: 0.68rem;
  }
  .life {
    display: flex;
    align-items: center;
    padding: 3px;
    border-radius: var(--r-pill);
    background: var(--chip);
    border: 1px solid var(--line);
  }
  .life button {
    width: 34px;
    height: 34px;
    border: none;
    background: none;
    border-radius: 50%;
    display: grid;
    place-items: center;
  }
  .life b {
    flex: 1;
    min-width: 54px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    font-size: 1.45rem;
    font-weight: 700;
  }

  /* ---------- cards ---------- */
  .pc {
    position: relative;
    display: block;
    width: var(--cw, 60px);
    padding: 0;
    border: none;
    background: none;
    border-radius: 4.75% / 3.4%;
    box-shadow:
      0 0 0 1px rgba(0, 0, 0, 0.6),
      0 6px 14px rgba(0, 0, 0, 0.45);
    touch-action: none;
    transition: transform 160ms;
    flex: none;
  }
  .pc img {
    display: block;
    width: 100%;
    aspect-ratio: 63 / 88;
    border-radius: 4.75% / 3.4%;
    object-fit: cover;
  }
  .pc.tapped {
    transform: rotate(90deg);
  }
  .pc.dragged {
    opacity: 0.35;
  }
  .ghost {
    position: fixed;
    z-index: 30;
    width: calc(92px * var(--kk, 1));
    pointer-events: none;
    translate: -50% -60%;
    rotate: -4deg;
    border-radius: 4.75% / 3.4%;
    overflow: hidden;
    box-shadow: 0 14px 30px rgba(0, 0, 0, 0.6);
  }
  .ghost :global(img) {
    display: block;
    width: 100%;
    aspect-ratio: 63 / 88;
  }
  .slot {
    flex: none;
    display: grid;
    place-items: center;
  }
  .slot.t {
    width: calc(var(--cw) * 88 / 63);
    height: calc(var(--cw) * 88 / 63);
  }
  .ct {
    position: absolute;
    right: -6px;
    top: -6px;
    min-width: 22px;
    height: 22px;
    padding: 0 5px;
    border-radius: calc(11px * var(--rs));
    display: grid;
    place-items: center;
    font-size: 0.72rem;
    font-weight: 800;
    color: #06210f;
    background: #3ddc97;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.5);
  }
  .ct.neg {
    background: #ff6b74;
    color: #2a0508;
  }
  .many {
    position: absolute;
    left: 50%;
    bottom: -8px;
    transform: translateX(-50%);
    padding: 1px 8px;
    border-radius: var(--r-pill);
    font-size: 0.72rem;
    font-weight: 700;
    background: rgba(10, 10, 20, 0.88);
    border: 1px solid rgba(255, 255, 255, 0.2);
    white-space: nowrap;
  }
  /* A Ratadrabik copy keeps the card's own picture, marked as a 2/2 black Zombie. */
  .zmark {
    position: absolute;
    left: 4%;
    right: 4%;
    bottom: 6%;
    padding: 2px 4px;
    border-radius: calc(6px * var(--rs));
    text-align: center;
    font-size: clamp(0.5rem, calc(var(--cw, 60px) * 0.15), 0.78rem);
    font-weight: 800;
    color: #fff;
    background: rgba(12, 10, 16, 0.86);
    border: 1px solid rgba(160, 255, 170, 0.45);
    box-shadow: 0 0 10px rgba(60, 220, 120, 0.35);
    white-space: nowrap;
    overflow: hidden;
  }
  .zmark.tok {
    border-color: rgba(255, 255, 255, 0.3);
    box-shadow: none;
  }

  /* ---------- piles ---------- */
  .piles {
    display: grid;
    grid-template-columns: auto 1fr 1fr 1fr;
    gap: 10px;
    align-items: start;
  }
  .z {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    padding: 0;
    border: none;
    background: none;
    min-width: 0;
    border-radius: calc(12px * var(--rs));
  }
  .z.cmd {
    align-items: flex-start;
    --cw: 56px;
  }
  .zrow {
    display: flex;
    gap: 6px;
  }
  .tax {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: 0.72rem;
    color: var(--dimtext);
  }
  .back,
  .ztop,
  .dash {
    position: relative;
    width: 56px;
    aspect-ratio: 63 / 88;
    border-radius: 4.75% / 3.4%;
    display: grid;
    place-items: center;
  }
  .back {
    background:
      radial-gradient(circle at 50% 42%, color-mix(in srgb, var(--a1) 55%, transparent), transparent 46%),
      repeating-linear-gradient(45deg, rgba(255, 255, 255, 0.05) 0 6px, transparent 6px 12px),
      linear-gradient(160deg, color-mix(in srgb, var(--a2) 40%, #222), #0d0b10);
    border: 3px solid #15120c;
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.12),
      2px 2px 0 #0b0a08,
      4px 4px 0 #15120c,
      5px 5px 10px rgba(0, 0, 0, 0.5);
  }
  .back i {
    display: none;
  }
  .back b {
    font-size: 1.35rem;
    font-weight: 800;
    text-shadow: 0 2px 6px #000;
  }
  .ztop img {
    width: 100%;
    border-radius: 4.75% / 3.4%;
    box-shadow: 0 6px 14px rgba(0, 0, 0, 0.45);
  }
  .dash {
    border: 1px dashed rgba(255, 255, 255, 0.28);
    background: rgba(255, 255, 255, 0.04);
    font-weight: 700;
    color: var(--dimtext);
  }
  .empty {
    color: var(--dimtext);
  }
  .over {
    outline: 2px dashed var(--a1);
    outline-offset: 4px;
    box-shadow: 0 0 24px var(--glow);
  }

  /* ---------- battlefield ---------- */
  .field {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 6px 2px 10px;
    border-radius: calc(14px * var(--rp));
  }
  .frow {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 10px;
  }
  .frow.big {
    --cw: 70px;
  }
  .frow.mid {
    --cw: 56px;
  }
  .frow.small {
    --cw: 44px;
    gap: 12px 10px;
  }

  /* ---------- hand ---------- */
  .handzone {
    flex: none;
    border-radius: calc(14px * var(--rp));
  }
  .hhead {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    padding: 0 4px 6px;
  }
  .fan {
    position: relative;
    height: calc(var(--hw) * 88 / 63 * 0.92);
    --cw: var(--hw);
  }
  .fc {
    position: absolute;
    top: 6px;
    transform-origin: 50% 120%;
    transition:
      transform 160ms,
      left 200ms;
  }
  .fc.lift {
    z-index: 2;
    translate: 0 -18px;
  }
  .fc.pulled {
    z-index: 3;
    transition: none;
  }
  .fc.armed :global(.pc) {
    box-shadow:
      0 0 0 2px var(--a1),
      0 0 26px var(--glow);
  }
  .field {
    position: relative;
    transition:
      box-shadow 180ms,
      background 180ms;
  }
  .field.armed {
    background: color-mix(in srgb, var(--a1) 8%, transparent);
    box-shadow:
      inset 0 0 0 2px var(--a1),
      0 0 30px var(--glow);
    animation: glow 900ms ease-in-out infinite alternate;
  }
  @keyframes glow {
    from {
      box-shadow:
        inset 0 0 0 2px color-mix(in srgb, var(--a1) 60%, transparent),
        0 0 14px var(--glow);
    }
    to {
      box-shadow:
        inset 0 0 0 2px var(--a1),
        0 0 34px var(--glow);
    }
  }
  .playhere {
    position: absolute;
    left: 50%;
    top: 10px;
    translate: -50% 0;
    z-index: 1;
    padding: 6px 14px;
    border-radius: var(--r-pill);
    font-size: 0.8rem;
    background: rgba(12, 10, 18, 0.85);
    border: 1px dashed rgba(255, 255, 255, 0.35);
    color: var(--dimtext);
    pointer-events: none;
    white-space: nowrap;
  }
  .playhere.on {
    border: 1px solid var(--a1);
    color: #fff;
    box-shadow: 0 0 18px var(--glow);
  }
  /* ---------- buttons ---------- */
  .acts {
    display: flex;
    gap: 7px;
  }
  .acts .btn {
    flex: none;
  }
  .acts .btn.acc {
    flex: 1;
  }
  .acts.column {
    display: grid;
    grid-template-columns: 1fr 1fr;
  }
  .acts.column .btn.acc {
    grid-column: 1 / -1;
    height: 50px;
    font-size: 0.95rem;
  }

  /* ---------- phone upright ---------- */
  .phone {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: calc(10px + env(safe-area-inset-top)) 12px calc(12px + env(safe-area-inset-bottom));
  }
  .top {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .phone .acts .btn {
    padding: 11px 11px;
    font-size: 0.84rem;
  }

  /* ---------- three columns ---------- */
  .cols {
    position: absolute;
    inset: 0;
    display: grid;
    grid-template-columns: calc(210px * var(--kk, 1)) 1fr 260px;
    gap: 16px;
    padding: calc(14px + env(safe-area-inset-top)) 14px calc(14px + env(safe-area-inset-bottom));
  }
  .side .cols {
    grid-template-columns: 150px 1fr 112px;
    gap: 10px;
    padding: 8px 10px;
  }
  .left {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 0;
    overflow-y: auto;
  }
  .lhead,
  .rhead {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .left .piles {
    grid-template-columns: 1fr 1fr;
  }
  .left .z.cmd {
    grid-column: 1 / -1;
    --cw: calc(96px * var(--kk, 1));
  }
  .left .back,
  .left .ztop,
  .left .dash {
    width: calc(86px * var(--kk, 1));
  }
  .side .left .z.cmd {
    --cw: 56px;
  }
  .side .left .back,
  .side .left .ztop,
  .side .left .dash {
    width: 56px;
  }
  .side .ttl small {
    display: none;
  }
  .middle {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    gap: 6px;
  }
  .wide .frow.big {
    --cw: calc(96px * var(--k, 1));
  }
  .wide .frow.mid {
    --cw: calc(78px * var(--k, 1));
  }
  .wide .frow.small {
    --cw: calc(66px * var(--k, 1));
  }
  .pcsize .frow.big {
    --cw: calc(124px * var(--k, 1));
  }
  .pcsize .frow.mid {
    --cw: calc(100px * var(--k, 1));
  }
  .pcsize .frow.small {
    --cw: calc(84px * var(--k, 1));
  }
  .side .frow.big {
    --cw: 62px;
  }
  .side .frow.mid {
    --cw: 50px;
  }
  .side .frow.small {
    --cw: 44px;
  }
  .side .fan {
    height: calc(var(--hw) * 88 / 63 * 0.45);
  }
  .side .handzone .hhead {
    display: none;
  }
  .right {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    padding: 14px;
    border-radius: calc(22px * var(--rp));
    background: rgba(20, 18, 30, 0.55);
    border: 1px solid rgba(255, 255, 255, 0.12);
  }
  .side .right {
    padding: 0;
    background: none;
    border: none;
    gap: 8px;
  }
  .side .rhead {
    justify-content: flex-end;
  }
  .side .acts.column {
    grid-template-columns: 1fr;
    flex: 1;
    align-content: start;
  }
  .side .acts.column .btn.acc {
    margin-top: auto;
  }
  .lh {
    margin-top: 6px;
  }
  .log {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 0.85rem;
  }
  .log li {
    padding: 6px 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }
  .log small {
    color: rgba(255, 255, 255, 0.5);
    margin-right: 6px;
  }
  .keys {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 0.76rem;
    color: var(--dimtext);
  }
  kbd {
    font-family: inherit;
    font-size: 0.7rem;
    padding: 1px 6px;
    border-radius: calc(6px * var(--rs));
    border: 1px solid var(--line);
    background: var(--chip);
    color: #fff;
    margin-right: 4px;
  }

  /* ---------- opening hand ---------- */
  .opening {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    padding: calc(64px + env(safe-area-inset-top)) 16px calc(20px + env(safe-area-inset-bottom));
    background: rgba(6, 5, 10, 0.9);
    overflow-y: auto;
  }
  .oback {
    position: absolute;
    left: 12px;
    top: calc(10px + env(safe-area-inset-top));
  }
  .otitle {
    text-align: center;
  }
  .otitle h2 {
    margin: 0;
    font-size: 1.5rem;
    font-weight: 600;
  }
  .otitle p {
    margin: 4px 0 0;
    color: var(--dimtext);
    font-size: 0.88rem;
  }
  .ohand {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
    max-width: 760px;
    --cw: min(88px, 21vw);
  }
  .wide .ohand {
    --cw: calc(128px * var(--kk, 1));
    max-width: calc(760px * var(--kk, 1));
  }
  .side .ohand {
    --cw: 84px;
    max-width: none;
    flex-wrap: nowrap;
  }
  .ofacts {
    width: min(100%, 520px);
    padding: 12px 16px;
    border-radius: calc(20px * var(--rp));
    background: var(--chip);
    border: 1px solid var(--line);
    font-size: 0.9rem;
  }
  .ofacts div {
    display: flex;
    justify-content: space-between;
    padding: 3px 0;
  }
  .obtns {
    width: min(100%, 520px);
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    text-align: center;
  }
  .obtns .btn {
    height: 50px;
    font-size: 0.95rem;
  }
  .obtns .btn.big {
    height: 54px;
    font-size: 1.05rem;
    font-weight: 600;
  }

  /* ---------- overlays ---------- */
  .dim {
    position: absolute;
    inset: 0;
    z-index: 10;
    background: rgba(4, 4, 8, 0.74);
  }
  .dim.top-layer {
    z-index: 20;
  }
  .menu {
    position: absolute;
    top: calc(58px + env(safe-area-inset-top));
    right: 12px;
    width: 250px;
    padding: 6px;
    border-radius: calc(18px * var(--rp));
    background: hsla(250, 20%, 12%, 0.97);
    border: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    box-shadow: 0 14px 40px rgba(0, 0, 0, 0.55);
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 11px 12px;
    border: none;
    background: none;
    border-radius: calc(12px * var(--rs));
    text-align: left;
    font-size: 0.92rem;
  }
  .menu .mrow {
    display: flex;
  }
  .menu .mrow button {
    flex: 1;
    justify-content: center;
  }
  .menu .danger {
    color: #ff8a92;
  }
  .sheet {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    max-height: 62%;
    overflow-y: auto;
    padding: 0 16px calc(16px + env(safe-area-inset-bottom));
    background: hsla(250, 20%, 10%, 0.97);
    border-top: 1px solid var(--line);
    border-radius: calc(26px * var(--rp)) calc(26px * var(--rp)) 0 0;
    box-shadow: 0 -10px 40px rgba(0, 0, 0, 0.5);
  }
  .sheet.tall {
    top: calc(90px + env(safe-area-inset-top));
    max-height: none;
  }
  .wide .sheet {
    left: 50%;
    width: min(640px, 100%);
    translate: -50% 0;
  }
  .handle {
    width: 44px;
    height: 5px;
    border-radius: 3px;
    background: rgba(255, 255, 255, 0.3);
    margin: 10px auto 8px;
  }
  .shead {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 12px;
  }
  .shead h3 {
    flex: 1;
    margin: 0;
    font-size: 1.15rem;
    font-weight: 600;
  }
  .shead h3 small {
    font-weight: 400;
    font-size: 0.85rem;
    color: var(--dimtext);
    margin-left: 6px;
  }
  .cname {
    flex: 1;
    min-width: 0;
  }
  .cname b {
    display: block;
    font-size: 1.1rem;
    font-weight: 600;
  }
  .cname small {
    font-size: 0.78rem;
    color: var(--dimtext);
  }
  .stepper {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px;
    border-radius: var(--r-pill);
    border: 1px solid var(--line);
  }
  .stepper > span {
    padding: 0 8px;
    font-size: 0.85rem;
    color: var(--dimtext);
  }
  .stepper button {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    border: none;
    background: rgba(255, 255, 255, 0.08);
    display: grid;
    place-items: center;
  }
  .stepper b {
    min-width: 30px;
    text-align: center;
    font-size: 1.05rem;
  }
  .agrid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .agrid button,
  .arow button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    padding: 11px 4px;
    border-radius: calc(16px * var(--rp));
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.12);
    font-size: 0.8rem;
    text-align: center;
  }
  .arow {
    display: flex;
    gap: 8px;
    margin-top: 8px;
  }
  .arow button {
    flex: 1;
    flex-direction: row;
    justify-content: center;
  }
  .arow:empty {
    display: none;
  }
  /* One card, big: a bottom sheet on the phone (swipe down closes), picture and actions side by side
     on wider screens. dragClose moves it with "translate", so the centred dialog uses "transform". */
  .cardview {
    position: absolute;
    z-index: 21;
    left: 0;
    right: 0;
    bottom: 0;
    max-height: 97%;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 0 16px calc(16px + env(safe-area-inset-bottom));
    background: hsla(250, 20%, 10%, 0.97);
    border-top: 1px solid var(--line);
    border-radius: calc(26px * var(--rp)) calc(26px * var(--rp)) 0 0;
    box-shadow: 0 -10px 40px rgba(0, 0, 0, 0.5);
    animation: rise 200ms ease;
  }
  @keyframes rise {
    from {
      transform: translateY(30%);
      opacity: 0.4;
    }
  }
  .grab {
    width: 44px;
    height: 5px;
    border-radius: 3px;
    background: rgba(255, 255, 255, 0.3);
    margin: 10px auto 10px;
  }
  .cvpic {
    position: relative;
    width: min(100%, 420px, calc((100dvh - 330px) * 63 / 88));
    margin: 0 auto 14px;
    --cw: 100%;
    border-radius: 4.75% / 3.4%;
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.6);
  }
  .cvpic img {
    display: block;
    width: 100%;
    border-radius: 4.75% / 3.4%;
  }
  .cvbtns {
    display: flex;
    gap: 6px;
    flex: none;
  }
  .cvpic .zmark {
    font-size: 1.05rem;
    bottom: 8%;
    padding: 5px;
    border-radius: calc(10px * var(--rs));
  }
  .cvpic .ct {
    min-width: 34px;
    height: 34px;
    border-radius: calc(17px * var(--rp));
    font-size: 1rem;
  }
  .cvside .hint {
    text-align: center;
    margin-top: 12px;
  }
  .wide .cardview {
    left: 50%;
    top: 50%;
    right: auto;
    bottom: auto;
    transform: translate(-50%, -50%);
    width: min(860px, 96vw);
    max-height: 94%;
    border-radius: calc(26px * var(--rp));
    border: 1px solid var(--line);
    padding: 18px;
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 22px;
    align-items: start;
    animation: none;
  }
  .wide .grab {
    display: none;
  }
  .wide .cvpic {
    width: min(360px, calc((94dvh - 40px) * 63 / 88));
    margin: 0;
  }
  .side .cardview {
    width: 96vw;
  }
  .find {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 46px;
    padding: 0 14px;
    border-radius: var(--r-pill);
    background: rgba(255, 255, 255, 0.07);
  }
  .find input {
    flex: 1;
    min-width: 0;
    border: none;
    background: none;
    color: #fff;
    font: inherit;
    outline: none;
  }
  .find small {
    color: var(--dimtext);
  }
  .chips {
    display: flex;
    gap: 7px;
    overflow-x: auto;
    margin: 10px 0 12px;
    scrollbar-width: none;
  }
  .chip {
    flex: none;
    padding: 6px 13px;
    border-radius: var(--r-pill);
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.06);
    font-size: 0.82rem;
  }
  .chip.on {
    background: color-mix(in srgb, var(--a1) 22%, transparent);
    border-color: color-mix(in srgb, var(--a1) 55%, transparent);
    color: var(--soft-text);
  }
  .bgrid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(104px, 1fr));
    gap: 10px 8px;
    margin: 10px 0;
  }
  .pick {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 0;
    border: none;
    background: none;
    font-size: 0.75rem;
    text-align: center;
  }
  .pick img {
    width: 100%;
    border-radius: 4.75% / 3.4%;
    box-shadow: 0 6px 14px rgba(0, 0, 0, 0.45);
  }
  .wide-btn {
    width: 100%;
    height: 48px;
  }
  .toast {
    position: absolute;
    left: 50%;
    top: 40%;
    translate: -50% 0;
    z-index: 30;
    padding: 12px 22px;
    border-radius: var(--r-pill);
    font-size: 1.3rem;
    font-weight: 700;
    background: rgba(12, 10, 18, 0.92);
    border: 1px solid var(--line);
    box-shadow: 0 0 30px var(--glow);
    pointer-events: none;
  }
  :global(html.still) .field.armed {
    animation: none;
  }
  :global(html.still) .cardview,
  :global(html.still) .pc,
  :global(html.still) .fc {
    transition: none;
    animation: none;
  }
</style>
