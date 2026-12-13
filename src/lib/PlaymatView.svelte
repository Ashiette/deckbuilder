<script lang="ts">
  import { buzz } from "$lib/prefs.svelte";
  // Playmat: a solo table to try a deck. Touch a card on the battlefield to tap or untap it;
  // hold a card (or right-click it) for its actions. On a computer, cards can also be dragged
  // between zones.
  import { cardImage, keep, playDeck, remember, type PlayDeck } from "$lib/api";
  import {
    ZONE_NAMES,
    copyOf,
    createToken,
    draw,
    find,
    isCreature,
    isLand,
    keepHand,
    mill,
    move,
    mulligan,
    mulliganSize,
    newGame,
    nextTurn,
    shuffleLibrary,
    toggleTap,
    untapAll,
    card as cardIn,
    type Game,
    type PCard,
    type Zone,
  } from "$lib/playmat";

  let { deckId }: { deckId: number } = $props();

  let deck = $state<PlayDeck | null>(null);
  let g = $state<Game | null>(null);
  let history = $state<string[]>([]);
  let error = $state("");
  let menuFor = $state<number | null>(null); // card whose actions are open
  let browse = $state<Zone | "top" | "tokens" | null>(null); // zone list shown in the overlay
  let topCount = $state(3);
  let searchText = $state("");
  let showLog = $state(false);

  $effect(() => {
    void deckId;
    load();
  });

  async function load() {
    try {
      deck = await playDeck(deckId);
      // The game in progress survives the app reloading, as long as the decklist is unchanged.
      const saved = remember<{ list: string; game: Game } | null>(`game.${deckId}`, null);
      if (saved && saved.list === listKey()) {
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

  // ---------- Touch, hold, right-click, drag ----------
  let holdTimer: ReturnType<typeof setTimeout> | null = null;
  let held = false;
  let startXY = [0, 0];

  function down(e: PointerEvent, c: PCard) {
    if (e.button !== 0) return;
    held = false;
    startXY = [e.clientX, e.clientY];
    swiping = false;
    holdTimer = setTimeout(() => {
      held = true;
      menuFor = c.id;
      buzz(20);
    }, 450);
  }
  let swiping = false;
  function moved(e: PointerEvent) {
    if (Math.hypot(e.clientX - startXY[0], e.clientY - startXY[1]) > 10) {
      if (holdTimer) swiping = true;
      cancelHold();
    }
  }
  function cancelHold() {
    if (holdTimer) clearTimeout(holdTimer);
    holdTimer = null;
  }
  function up(e: PointerEvent, c: PCard, zone: Zone) {
    // Swipe a card of the hand upwards: play it.
    if (swiping) {
      swiping = false;
      const dx = e.clientX - startXY[0];
      const dy = e.clientY - startXY[1];
      if (zone === "hand" && dy < -50 && Math.abs(dy) > 1.5 * Math.abs(dx)) act((g) => move(g, c.id, "battlefield"));
      return;
    }
    if (!holdTimer) return; // already held
    cancelHold();
    if (held) return;
    if (zone === "battlefield") act((g) => toggleTap(g, c.id));
    else menuFor = c.id;
  }
  function context(e: MouseEvent, c: PCard) {
    e.preventDefault();
    cancelHold();
    menuFor = c.id;
  }

  let dragging: number | null = null;
  let over = $state<Zone | null>(null);
  function drop(e: DragEvent, zone: Zone) {
    e.preventDefault();
    over = null;
    if (dragging != null) {
      const id = dragging;
      act((g) => move(g, id, zone));
    }
    dragging = null;
  }
  const dropZone = (zone: Zone) => ({
    ondragover: (e: DragEvent) => {
      e.preventDefault();
      over = zone;
    },
    ondragleave: () => (over = over === zone ? null : over),
    ondrop: (e: DragEvent) => drop(e, zone),
  });

  // ---------- The hand, fanned out to fit the screen ----------
  let handWidth = $state(0);
  const handStyle = $derived.by(() => {
    const n = g?.zones.hand.length ?? 0;
    const card = 87; // px, the width of a card in the hand (5.4rem)
    if (n < 2 || !handWidth || n * (card + 4) <= handWidth) return "";
    // Overlap so every card fits, keeping at least 26 px of each one visible (beyond that it scrolls).
    const step = Math.max(26, (handWidth - card - 4) / (n - 1));
    return `margin-right: ${step - card}px`;
  });

  // ---------- What the screen shows ----------
  const lands = $derived(g?.zones.battlefield.filter(isLand) ?? []);
  const others = $derived(g?.zones.battlefield.filter((c) => !isLand(c)) ?? []);
  const menuCard = $derived(g && menuFor != null ? cardIn(g, menuFor) : null);
  const menuZone = $derived(g && menuFor != null ? (find(g, menuFor)?.[0] ?? null) : null);
  const browsed = $derived.by(() => {
    if (!g || !browse || browse === "tokens") return [];
    if (browse === "top") return g.zones.library.slice(0, topCount);
    if (browse === "library") {
      const q = searchText.trim().toLowerCase();
      return [...g.zones.library]
        .filter((c) => !q || c.name.toLowerCase().includes(q) || c.typeLine.toLowerCase().includes(q))
        .sort((a, b) => a.name.localeCompare(b.name));
    }
    return [...g.zones[browse]].reverse();
  });

  const img = (c: PCard, size: "small" | "normal" = "small") => cardImage(c.scryfallId, size, c.flipped);

  /** Moves the open card and closes its menu; a card taken from a library search shuffles it. */
  function send(to: Zone, bottom = false) {
    const id = menuFor;
    if (id == null) return;
    const searching = browse === "library";
    act((g) => {
      move(g, id, to, bottom);
      if (searching && to !== "library") shuffleLibrary(g);
    });
    menuFor = null;
    if (searching) browse = null;
  }
</script>

{#snippet cardView(c: PCard, zone: Zone)}
  <button
    class="card"
    class:tapped={c.tapped}
    class:zombie={c.zombie}
    draggable="true"
    ondragstart={() => ((dragging = c.id), cancelHold())}
    onpointerdown={(e) => down(e, c)}
    onpointermove={moved}
    onpointerup={(e) => up(e, c, zone)}
    onpointercancel={() => (cancelHold(), (swiping = false))}
    style={zone === "hand" ? handStyle : ""}
    oncontextmenu={(e) => context(e, c)}
    title={c.name}
  >
    <img src={img(c)} alt={c.name} draggable="false" />
    {#if c.token}<span class="mark">{c.zombie ? "Zombie 2/2" : "Token"}</span>{/if}
    {#if c.counters}<span class="counters">{c.counters > 0 ? `+${c.counters}` : c.counters}</span>{/if}
  </button>
{/snippet}

{#if error}
  <p class="error">{error}</p>
{:else if !g}
  <p class="hint">Shuffling…</p>
{:else}
  <div class="mat" data-noswipe>
    <div class="top">
      <span class="life">
        <button onclick={() => act((g) => (g.life -= 1))}>−</button>
        <strong>{g.life}</strong>
        <button onclick={() => act((g) => (g.life += 1))}>+</button>
      </span>
      <span>Turn {g.turn}</span>
      <button onclick={() => act(nextTurn)}>Next turn</button>
      <button onclick={() => act(untapAll)}>Untap all</button>
      <button disabled={!history.length} onclick={undo}>Undo</button>
      <button onclick={start}>New game</button>
    </div>

    {#if !g.kept}
      <div class="mull">
        <span>Opening hand: {g.zones.hand.length} cards{g.mulligans ? ` · ${g.mulligans} mulligan${g.mulligans > 1 ? "s" : ""}` : ""}</span>
        <button class="primary" onclick={() => act(keepHand)}>Keep</button>
        <button disabled={mulliganSize(g.mulligans) === 0} onclick={() => act(mulligan)}>
          Mulligan (new hand of {mulliganSize(g.mulligans)})
        </button>
      </div>
    {/if}

    <div class="piles">
      <button onclick={() => act((g) => draw(g))} {...dropZone("library")} class:over={over === "library"}>
        Library <strong>{g.zones.library.length}</strong> · Draw
      </button>
      <button onclick={() => ((searchText = ""), (browse = "library"))}>Search</button>
      <button onclick={() => (browse = "top")}>Look at top…</button>
      <button onclick={() => act((g) => mill(g, 1))}>Mill 1</button>
      <button onclick={() => act(shuffleLibrary)}>Shuffle</button>
      <button onclick={() => (browse = "graveyard")} {...dropZone("graveyard")} class:over={over === "graveyard"}>
        Graveyard <strong>{g.zones.graveyard.length}</strong>
      </button>
      <button onclick={() => (browse = "exile")} {...dropZone("exile")} class:over={over === "exile"}>
        Exile <strong>{g.zones.exile.length}</strong>
      </button>
      <button onclick={() => (browse = "tokens")}>Tokens…</button>
    </div>

    {#if g.zones.command.length}
      <section class="zone command" {...dropZone("command")} class:over={over === "command"}>
        <h4>Command zone</h4>
        <div class="row">{#each g.zones.command as c (c.id)}{@render cardView(c, "command")}{/each}</div>
      </section>
    {/if}

    <section class="zone battlefield" {...dropZone("battlefield")} class:over={over === "battlefield"}>
      <h4>Battlefield</h4>
      <div class="row">
        {#each others as c (c.id)}{@render cardView(c, "battlefield")}{/each}
      </div>
      <div class="row lands">
        {#each lands as c (c.id)}{@render cardView(c, "battlefield")}{/each}
      </div>
      {#if !g.zones.battlefield.length}<p class="hint">Touch a card in your hand to play it. Touch a permanent to tap it; hold it for more.</p>{/if}
    </section>

    <section class="zone hand" {...dropZone("hand")} class:over={over === "hand"}>
      <h4>Hand <span class="count">{g.zones.hand.length}</span></h4>
      <div class="row scroll fan" bind:clientWidth={handWidth}>{#each g.zones.hand as c (c.id)}{@render cardView(c, "hand")}{/each}</div>
      <p class="hint small">Swipe a card up to play it; touch it for more.</p>
    </section>

    <button class="link" onclick={() => (showLog = !showLog)}>{showLog ? "Hide" : "Show"} what happened</button>
    {#if showLog}
      <ol class="log">{#each g.log as l}<li>{l}</li>{/each}</ol>
    {/if}
  </div>

  <!-- ---------- A zone's cards (search, graveyard, exile, top of library, tokens) ---------- -->
  {#if browse}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="overlay" onclick={() => (browse = null)}>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="panel" onclick={(e) => e.stopPropagation()}>
        <button class="close" onclick={() => (browse = null)} aria-label="Close">×</button>
        {#if browse === "tokens"}
          <h3>Tokens</h3>
          {#if deck?.tokens.length}
            <div class="grid">
              {#each deck.tokens as [id, name, type] (id)}
                <button
                  class="pick"
                  onclick={() => (act((g) => createToken(g, { scryfallId: id, name, typeLine: type ?? "Token" })), (browse = null))}
                >
                  <img src={cardImage(id)} alt={name} />
                  <span>{name}</span>
                </button>
              {/each}
            </div>
          {:else}
            <p class="hint">This deck's cards make no tokens Scryfall knows of.</p>
          {/if}
          <p class="hint">Copies of a card (and Ratadrabik's Zombie copies): hold the card on the battlefield or in a graveyard.</p>
        {:else}
          <h3>
            {browse === "top" ? "Top of the library" : ZONE_NAMES[browse]}
            <span class="count">{browsed.length}</span>
          </h3>
          {#if browse === "top"}
            <label>
              How many
              <input type="number" min="1" max={g.zones.library.length} bind:value={topCount} class="num" />
            </label>
            <p class="hint">In order, the top card first. Hold or touch a card to move it.</p>
          {:else if browse === "library"}
            <input class="find" placeholder="Name or type (e.g. Swamp, Creature)…" bind:value={searchText} />
            <p class="hint">Sorted by name. Taking a card out shuffles the library.</p>
          {/if}
          <div class="grid">
            {#each browsed as c (c.id)}
              <button class="pick" onclick={() => (menuFor = c.id)}>
                <img src={img(c)} alt={c.name} />
              </button>
            {:else}
              <p class="hint">Empty.</p>
            {/each}
          </div>
          {#if browse === "library"}
            <button onclick={() => (act(shuffleLibrary), (browse = null))}>Done (shuffle)</button>
          {/if}
        {/if}
      </div>
    </div>
  {/if}

  <!-- ---------- One card's actions ---------- -->
  {#if menuCard && menuZone}
    {@const c = menuCard}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="overlay top-layer" onclick={() => (menuFor = null)}>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="panel actions" onclick={(e) => e.stopPropagation()}>
        <img class="big" class:tapped={c.tapped} src={img(c, "normal")} alt={c.name} />
        <div class="buttons">
          <strong>{c.name}</strong>
          <small>{ZONE_NAMES[menuZone]}{c.token ? " · token" : ""}</small>
          {#if menuZone === "battlefield"}
            <button onclick={() => (act((g) => toggleTap(g, c.id)), (menuFor = null))}>{c.tapped ? "Untap" : "Tap"}</button>
            <span class="pair">
              <button onclick={() => act((g) => (cardIn(g, c.id)!.counters -= 1))}>−1 counter</button>
              <button onclick={() => act((g) => (cardIn(g, c.id)!.counters += 1))}>+1 counter</button>
            </span>
          {:else if menuZone !== "hand"}
            <button onclick={() => send("hand")}>To hand</button>
          {/if}
          {#if menuZone !== "battlefield"}
            <button class="primary" onclick={() => send("battlefield")}>{menuZone === "hand" || menuZone === "command" ? "Play it" : "To the battlefield"}</button>
          {/if}
          {#if c.hasBack}
            <button onclick={() => act((g) => (cardIn(g, c.id)!.flipped = !c.flipped))}>Turn over</button>
          {/if}
          {#if menuZone === "battlefield"}<button onclick={() => send("hand")}>Back to hand</button>{/if}
          {#if menuZone !== "graveyard"}<button onclick={() => send("graveyard")}>To graveyard</button>{/if}
          {#if menuZone !== "exile"}<button onclick={() => send("exile")}>Exile</button>{/if}
          {#if c.commander && menuZone !== "command"}<button onclick={() => send("command")}>To the command zone</button>{/if}
          {#if !c.token}
            <span class="pair">
              <button onclick={() => send("library")}>Library top</button>
              <button onclick={() => send("library", true)}>Library bottom</button>
            </span>
          {/if}
          {#if (menuZone === "battlefield" || menuZone === "graveyard") && !c.zombie}
            <button onclick={() => (act((g) => copyOf(g, c.id, false)), (menuFor = null))}>Make a token copy</button>
            {#if isCreature(c)}
              <button onclick={() => (act((g) => copyOf(g, c.id, true)), (menuFor = null))}>Zombie copy (Ratadrabik)</button>
            {/if}
          {/if}
          <button class="link" onclick={() => (menuFor = null)}>Close</button>
        </div>
      </div>
    </div>
  {/if}
{/if}

<style>
  .mat {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    user-select: none;
    -webkit-user-select: none;
  }
  .top,
  .piles,
  .mull {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    align-items: center;
  }
  .mull {
    padding: 0.4rem;
    border: 1px solid var(--a1);
    border-radius: 0.4rem;
  }
  .life {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    font-size: 1.2rem;
  }
  button {
    background: var(--surface-2);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 0.3rem;
    padding: 0.3rem 0.5rem;
    cursor: pointer;
    font: inherit;
    font-size: 0.9rem;
  }
  button:disabled {
    opacity: 0.4;
  }
  button.primary {
    border-color: var(--a1);
  }
  .over {
    outline: 2px dashed var(--a1);
  }
  .zone {
    border: 1px solid var(--line);
    border-radius: 0.4rem;
    padding: 0.3rem;
    min-height: 3rem;
  }
  .zone h4 {
    margin: 0 0 0.3rem;
    font-size: 0.8rem;
    opacity: 0.7;
  }
  .battlefield {
    min-height: 12rem;
    background: #1b1f1b;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    align-items: flex-start;
  }
  .row.lands {
    margin-top: 0.4rem;
  }
  .row.scroll {
    flex-wrap: nowrap;
    overflow-x: auto;
    padding-bottom: 0.3rem;
  }
  .card {
    position: relative;
    padding: 0;
    border: none;
    background: none;
    width: 4.6rem;
    flex: none;
    transition: transform 0.15s;
    touch-action: pan-y;
  }
  .zone.hand {
    position: sticky;
    bottom: 0;
    z-index: 5;
    background: var(--bg);
  }
  .row.fan {
    gap: 0;
  }
  .hand .card {
    touch-action: pan-x;
    width: 5.4rem;
  }
  .card img {
    width: 100%;
    border-radius: 4px;
    display: block;
    pointer-events: none;
  }
  .card.tapped {
    transform: rotate(90deg) scale(0.85);
    margin: 0 0.6rem;
  }
  .card.zombie img {
    filter: grayscale(0.6) brightness(0.75);
  }
  .mark,
  .counters {
    position: absolute;
    left: 2px;
    bottom: 2px;
    font-size: 0.65rem;
    background: #000c;
    color: #fff;
    padding: 0 0.25rem;
    border-radius: 3px;
  }
  .counters {
    left: auto;
    right: 2px;
    top: 2px;
    bottom: auto;
    background: #2a6;
    font-size: 0.8rem;
  }
  .count {
    opacity: 0.6;
    font-weight: normal;
  }
  .overlay {
    position: fixed;
    inset: 0;
    background: #000a;
    z-index: 30;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .overlay.top-layer {
    z-index: 40;
  }
  .panel {
    position: relative;
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: 0.5rem;
    padding: 0.8rem;
    max-width: min(46rem, 96vw);
    max-height: 90vh;
    overflow-y: auto;
  }
  .close {
    position: absolute;
    right: 0.4rem;
    top: 0.4rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(5.5rem, 1fr));
    gap: 0.4rem;
    margin: 0.5rem 0;
  }
  .pick {
    padding: 0;
    background: none;
    border: none;
    display: flex;
    flex-direction: column;
    align-items: center;
    font-size: 0.75rem;
  }
  .pick img {
    width: 100%;
    border-radius: 4px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.8rem;
  }
  .big {
    width: min(16rem, 70vw);
    border-radius: 0.6rem;
    transition: transform 0.15s;
  }
  .big.tapped {
    transform: rotate(90deg) scale(0.75);
  }
  .buttons {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    min-width: 12rem;
  }
  .pair {
    display: flex;
    gap: 0.35rem;
  }
  .pair button {
    flex: 1;
  }
  .link {
    background: none;
    border: none;
    color: var(--info);
    align-self: flex-start;
    padding: 0;
  }
  .find {
    width: 100%;
    box-sizing: border-box;
    padding: 0.4rem;
    background: var(--surface);
    color: inherit;
    border: 1px solid var(--line-strong);
    border-radius: 0.3rem;
  }
  .num {
    width: 4rem;
  }
  .log {
    font-size: 0.8rem;
    opacity: 0.8;
    margin: 0;
  }
  .hint {
    opacity: 0.7;
    font-size: 0.85rem;
  }
  .hint.small {
    margin: 0.2rem 0 0;
    font-size: 0.75rem;
  }
  .error {
    color: var(--danger);
  }
</style>
