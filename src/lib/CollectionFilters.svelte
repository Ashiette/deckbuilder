<script lang="ts" module>
  export type Filters = {
    text: boolean; // search the rules text too
    colors: string[]; // W U B R G C
    colorMode: "any" | "all" | "within";
    type: string;
    cmcMin: number | null;
    cmcMax: number | null;
    rarities: string[];
    set: string;
    place: string; // "" | "box:<name>" | "deck:<name>"
    foil: boolean;
    proxies: boolean;
  };
  export const NO_FILTERS: Filters = {
    text: false,
    colors: [],
    colorMode: "any",
    type: "",
    cmcMin: null,
    cmcMax: null,
    rarities: [],
    set: "",
    place: "",
    foil: false,
    proxies: false,
  };
  export const TYPES = ["Creature", "Instant", "Sorcery", "Artifact", "Enchantment", "Planeswalker", "Land", "Battle", "Legendary"];
  /** "Mana value 2–4", "Mana value 7+"… or null when not filtered. */
  export function manaLabel(f: Filters): string | null {
    if (f.cmcMin == null && f.cmcMax == null) return null;
    const lo = f.cmcMin ?? 0;
    if (f.cmcMax == null) return `Mana value ${lo}+`;
    return lo === f.cmcMax ? `Mana value ${lo}` : `Mana value ${lo}–${f.cmcMax}`;
  }
</script>

<script lang="ts">
  // Collection filters (round 38): colour buttons, chips for type, rarity and places, a strip for the
  // mana value, as a sheet on the phone and tablet and as a panel under the Filters button on the PC.
  // The grid behind updates as soon as something is chosen.
  import Package from "@lucide/svelte/icons/package";
  import Layers from "@lucide/svelte/icons/layers";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import Printer from "@lucide/svelte/icons/printer";
  import BookOpen from "@lucide/svelte/icons/book-open";
  import { RARITY_ORDER, capitalise } from "$lib/grouping";

  let {
    f = $bindable(),
    sets,
    boxes,
    decks,
    panel = false,
  }: {
    f: Filters;
    sets: [string, string][];
    boxes: string[];
    decks: string[];
    /** PC: two columns. */
    panel?: boolean;
  } = $props();

  const toggleIn = (list: string[], v: string) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);
  const MV = [0, 1, 2, 3, 4, 5, 6, 7];
  const mvOn = (v: number) =>
    (f.cmcMin != null || f.cmcMax != null) && v >= (f.cmcMin ?? 0) && (f.cmcMax == null || v <= f.cmcMax);
  // Tap a value: just that one; tap another: the range between; tap the only one again: none.
  function mv(v: number) {
    const max = v === 7 ? null : v;
    if (f.cmcMin == null && f.cmcMax == null) return ((f.cmcMin = v), (f.cmcMax = max));
    if (f.cmcMin === v && f.cmcMax === max) return ((f.cmcMin = null), (f.cmcMax = null));
    const lo = Math.min(f.cmcMin ?? 0, v);
    const hi = f.cmcMax == null || v === 7 ? null : Math.max(f.cmcMax, v);
    f.cmcMin = lo;
    f.cmcMax = hi;
  }
</script>

<div class="filters" class:panel>
  <section>
    <h4>Colour</h4>
    <div class="pips">
      {#each ["W", "U", "B", "R", "G", "C"] as c (c)}
        <button class="pip" class:on={f.colors.includes(c)} onclick={() => (f.colors = toggleIn(f.colors, c))} aria-label={c} aria-pressed={f.colors.includes(c)}>
          <i class="ms ms-{c.toLowerCase()} ms-cost ms-shadow"></i>
        </button>
      {/each}
    </div>
    <div class="seg">
      {#each [["any", "Any of these"], ["all", "All of these"], ["within", "Fits the deck"]] as [m, label] (m)}
        <button class:on={f.colorMode === m} onclick={() => (f.colorMode = m as Filters["colorMode"])}>{label}</button>
      {/each}
    </div>
  </section>
  <section>
    <h4>Type</h4>
    <div class="chips">
      {#each TYPES as t (t)}
        <button class="chip" class:on={f.type === t} onclick={() => (f.type = f.type === t ? "" : t)}>{t}</button>
      {/each}
    </div>
  </section>
  <section>
    <h4>Mana value</h4>
    <div class="seg mv">
      {#each MV as v (v)}
        <button class:on={mvOn(v)} onclick={() => mv(v)}>{v === 7 ? "7+" : v}</button>
      {/each}
    </div>
  </section>
  <section>
    <h4>Rarity</h4>
    <div class="chips">
      {#each RARITY_ORDER as r (r)}
        <button class="chip" class:on={f.rarities.includes(r)} onclick={() => (f.rarities = toggleIn(f.rarities, r))}>
          <span class="gem {r}"></span>{capitalise(r)}
        </button>
      {/each}
    </div>
  </section>
  <section>
    <h4>Where</h4>
    <div class="chips">
      {#each boxes as b (b)}
        {@const k = `box:${b}`}
        <button class="chip" class:on={f.place === k} onclick={() => (f.place = f.place === k ? "" : k)}><Package size={14} /> {b}</button>
      {/each}
      {#each decks as d (d)}
        {@const k = `deck:${d}`}
        <button class="chip" class:on={f.place === k} onclick={() => (f.place = f.place === k ? "" : k)}><Layers size={14} /> {d}</button>
      {/each}
      <select class="chip" class:on={!!f.set} bind:value={f.set} aria-label="Set">
        <option value="">Set: any</option>
        {#each sets as [code, name] (code)}<option value={code}>{name} ({code.toUpperCase()})</option>{/each}
      </select>
    </div>
    {#if !decks.length}<p class="hint">Choose “Boxes + decks” to filter by deck.</p>{/if}
  </section>
  <section>
    <h4>Also</h4>
    <div class="chips">
      <button class="chip" class:on={f.foil} onclick={() => (f.foil = !f.foil)}><Sparkles size={14} /> Foil only</button>
      <button class="chip" class:on={f.proxies} onclick={() => (f.proxies = !f.proxies)}><Printer size={14} /> With proxies</button>
      <button class="chip" class:on={f.text} onclick={() => (f.text = !f.text)}><BookOpen size={14} /> Rules text too</button>
    </div>
  </section>
</div>

<style>
  .filters.panel {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0 26px;
  }
  section {
    margin-top: 14px;
  }
  h4 {
    margin: 0 0 8px;
    font-size: 13px;
    font-weight: 400;
    color: var(--muted);
  }
  .pips {
    display: flex;
    gap: 8px;
    margin-bottom: 10px;
  }
  .pip {
    width: 44px;
    height: 44px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    padding: 0;
    font-size: 22px;
    background: var(--glass-strong);
    border: 1px solid var(--edge);
  }
  .panel .pip {
    width: 38px;
    height: 38px;
    font-size: 19px;
  }
  .pip.on {
    border: 2px solid var(--a1);
    box-shadow: 0 0 14px var(--glow);
  }
  .seg {
    display: flex;
    padding: 3px;
    border-radius: 999px;
    border: 1px solid var(--edge);
    background: var(--glass-strong);
  }
  .seg button {
    flex: 1;
    padding: 6px 8px;
    border-radius: 999px;
    border: none;
    background: none;
    color: var(--muted);
    font-size: 13px;
    white-space: nowrap;
  }
  .seg button.on {
    background: color-mix(in srgb, var(--a1) 22%, transparent);
    color: var(--soft-text, var(--a1));
    font-weight: 600;
  }
  .mv button {
    padding: 6px 0;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 13px;
    border-radius: 999px;
    border: 1px solid var(--edge);
    background: var(--glass-strong);
    color: var(--text);
    font: inherit;
    font-size: 13px;
  }
  .chip.on {
    background: color-mix(in srgb, var(--a1) 20%, transparent);
    border-color: color-mix(in srgb, var(--a1) 55%, transparent);
    color: var(--soft-text, var(--a1));
  }
  select.chip {
    appearance: none;
    padding-right: 13px;
  }
  .gem {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    border: 1.5px solid rgba(0, 0, 0, 0.45);
  }
  .gem.mythic {
    background: #f06a2c;
  }
  .gem.rare {
    background: #e0b64a;
  }
  .gem.uncommon {
    background: #b9c6d4;
  }
  .gem.common {
    background: #2a2a2a;
  }
  .hint {
    margin: 8px 0 0;
    font-size: 12px;
    color: var(--muted);
  }
</style>
