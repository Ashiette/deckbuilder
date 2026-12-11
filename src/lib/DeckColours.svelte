<script lang="ts">
  // A deck's colours (round 33): the tint always comes from the commander's art; the accent (buttons,
  // selected tabs, highlights) is Default (computed), one of the art's main colours, the opposite of the
  // computed one, or any colour on the slider. The whole app previews it live; Use saves it (synced).
  import { onMount } from "svelte";
  import Check from "@lucide/svelte/icons/check";
  import X from "@lucide/svelte/icons/x";
  import { artColours, artPalette, cardImage, setDeckAccent, type DeckView } from "$lib/api";
  import Sheet from "$lib/Sheet.svelte";
  import { showCommander } from "$lib/theme.svelte";

  let { deck, record, onclose }: { deck: DeckView; record: string; onclose: (saved: boolean) => void } = $props();

  const art = $derived(deck.commanders[0]?.scryfall_id ?? null);
  let computed = $state<number | null>(null);
  let fromArt = $state<number[]>([]);
  // svelte-ignore state_referenced_locally
  let hue = $state<number | null>(deck.accent);
  let busy = $state(false);
  let error = $state("");

  onMount(async () => {
    if (!art) return;
    try {
      computed = (await artPalette(art)).accent;
      fromArt = (await artColours(art)).filter((h) => computed === null || dist(h, computed) >= 20).slice(0, 3);
    } catch (e) {
      error = String(e);
    }
  });

  const dist = (a: number, b: number) => Math.min(Math.abs(a - b), 360 - Math.abs(a - b));
  // The opposite of the computed accent, unless one of the art's colours is already close to it.
  const opposite = $derived.by(() => {
    if (computed === null) return null;
    const h = (computed + 180) % 360;
    return fromArt.some((a) => dist(a, h) < 30) ? null : h;
  });

  // Live preview in the whole app while the sheet is open.
  $effect(() => {
    showCommander(art, hue);
  });

  function close(saved: boolean) {
    if (!saved) showCommander(art, deck.accent);
    onclose(saved);
  }

  async function use() {
    busy = true;
    try {
      await setDeckAccent(deck.id, hue);
      close(true);
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }

  const NAMES: [number, string][] = [
    [12, "Red"],
    [35, "Orange"],
    [52, "Gold"],
    [68, "Yellow"],
    [100, "Lime"],
    [150, "Green"],
    [178, "Teal"],
    [200, "Cyan"],
    [222, "Steel blue"],
    [245, "Blue"],
    [270, "Indigo"],
    [292, "Violet"],
    [315, "Magenta"],
    [340, "Pink"],
    [360, "Red"],
  ];
  const nameOf = (h: number) => NAMES.find(([max]) => h <= max)?.[1] ?? "Red";
  const swatch = (h: number) => `linear-gradient(135deg, hsl(${h}, 75%, 60%), hsl(${(h + 20) % 360}, 70%, 46%))`;
  const label = $derived(hue === null ? "the default" : nameOf(hue).toLowerCase());
</script>

<Sheet label="{deck.name}'s colours" onclose={() => close(false)}>
  <header>
    <h2>{deck.name}'s colours</h2>
    <button class="round" onclick={() => close(false)} aria-label="Close"><X size={20} /></button>
  </header>
  <p class="muted lead">The background tint always comes from the art. Choose the accent: buttons, selected tabs, highlights.</p>

  <h3>Accent</h3>
  <div class="swatches">
    {#if computed !== null}
      <button class="sw" class:on={hue === null} onclick={() => (hue = null)}>
        <span class="dot" style:background={swatch(computed)}>{#if hue === null}<Check size={22} />{/if}</span>
        <span>Default</span><small class="muted">computed</small>
      </button>
    {/if}
    {#each fromArt as h (h)}
      <button class="sw" class:on={hue === h} onclick={() => (hue = h)}>
        <span class="dot" style:background={swatch(h)}>{#if hue === h}<Check size={22} />{/if}</span>
        <span>{nameOf(h)}</span><small class="muted">from the art</small>
      </button>
    {/each}
    {#if opposite !== null}
      <button class="sw" class:on={hue === opposite} onclick={() => (hue = opposite)}>
        <span class="dot" style:background={swatch(opposite)}>{#if hue === opposite}<Check size={22} />{/if}</span>
        <span>{nameOf(opposite)}</span><small class="muted">opposite</small>
      </button>
    {/if}
  </div>

  <h3>Any colour</h3>
  <input
    class="slider"
    type="range"
    min="0"
    max="359"
    value={hue ?? computed ?? 280}
    oninput={(e) => (hue = Number((e.target as HTMLInputElement).value))}
    aria-label="Accent hue"
  />

  <h3>Preview</h3>
  <div class="preview">
    {#if art}<img src={cardImage(art, "art_crop")} alt="" />{/if}
    <div class="pv">
      <strong>{deck.name}</strong>
      <span class="chips"><span class="chip solid">{record}</span><span class="chip on">Cards</span><span class="chip">Stats</span></span>
      <span class="bar"><span></span></span>
    </div>
  </div>
  <p class="muted note">Bracket, win/loss and mana colours never change. Synced with your other devices.</p>
  {#if error}<p class="error">{error}</p>{/if}

  <div class="actions">
    <button class="big" disabled={busy || hue === null} onclick={() => (hue = null)}>Back to default</button>
    <button class="big primary" disabled={busy || hue === deck.accent} onclick={use}>Use {label}</button>
  </div>
</Sheet>

<style>
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  h2 {
    margin: 0;
    font-size: 24px;
    font-weight: 600;
  }
  .lead {
    margin: 6px 0 14px;
    font-size: 15px;
  }
  h3 {
    margin: 14px 0 8px;
    font-size: 13px;
    font-weight: 500;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .swatches {
    display: flex;
    justify-content: space-between;
    gap: 4px;
  }
  .sw {
    flex: 1;
    display: grid;
    justify-items: center;
    gap: 2px;
    padding: 0;
    background: none;
    border: none;
    font-size: 14px;
  }
  .sw small {
    font-size: 11px;
  }
  .dot {
    width: 52px;
    height: 52px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: #fff;
    margin-bottom: 4px;
  }
  .sw.on .dot {
    box-shadow:
      0 0 0 3px var(--bg),
      0 0 0 5px var(--text);
  }
  .slider {
    width: 100%;
    height: 30px;
    -webkit-appearance: none;
    appearance: none;
    border-radius: 15px;
    background: linear-gradient(90deg, hsl(0, 80%, 60%), hsl(60, 80%, 55%), hsl(120, 70%, 50%), hsl(180, 70%, 50%), hsl(240, 75%, 62%), hsl(300, 75%, 60%), hsl(360, 80%, 60%));
  }
  .slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 34px;
    height: 34px;
    border-radius: 50%;
    background: var(--a1);
    border: 3px solid #fff;
  }
  .slider::-moz-range-thumb {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    background: var(--a1);
    border: 3px solid #fff;
  }
  .preview {
    position: relative;
    height: 140px;
    border-radius: 18px;
    overflow: hidden;
    border: 1px solid var(--edge);
    background: var(--bg2);
  }
  .preview img {
    position: absolute;
    right: 0;
    top: 0;
    height: 100%;
    width: 65%;
    object-fit: cover;
    -webkit-mask-image: linear-gradient(90deg, transparent, #000 50%);
    mask-image: linear-gradient(90deg, transparent, #000 50%);
  }
  .pv {
    position: relative;
    display: grid;
    gap: 10px;
    padding: 14px;
  }
  .pv strong {
    font-size: 20px;
    font-weight: 600;
  }
  .chips {
    display: flex;
    gap: 6px;
  }
  .chip {
    padding: 3px 12px;
    border-radius: 999px;
    border: 1px solid var(--edge);
    font-size: 14px;
  }
  .chip.solid {
    background: linear-gradient(135deg, var(--a1), var(--a2));
    color: var(--on-accent);
    border: none;
  }
  .chip.on {
    border-color: var(--a1);
    color: var(--a1);
    background: color-mix(in srgb, var(--a1) 15%, transparent);
  }
  .bar {
    width: 120px;
    height: 6px;
    border-radius: 3px;
    background: var(--surface-2);
    overflow: hidden;
  }
  .bar span {
    display: block;
    width: 55%;
    height: 100%;
    background: var(--a1);
  }
  .note {
    font-size: 13px;
    margin: 10px 0;
  }
  .actions {
    display: flex;
    gap: 10px;
  }
  .big {
    flex: 1;
    padding: 14px;
    border-radius: 999px;
    font-size: 16px;
  }
  .error {
    color: var(--danger);
  }
</style>
