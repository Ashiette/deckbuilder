<script module lang="ts">
  import { t as msg } from "$lib/i18n";
  import type { EdhrecFilter, Suggestions } from "$lib/api";

  const BRACKETS: [number, string, string][] = [
    [1, "Exhibition", "#3fa766"],
    [2, "Battlecruiser", "#3b8de0"],
    [3, "Clash", "#c9a03a"],
    [4, "High-Power", "#d9783a"],
    [5, "Unlimited", "#d24a5a"],
  ];
  /** The theme chosen, by its name ("Any theme" without one). */
  export const themeNameOf = (sug: Suggestions | null, f: EdhrecFilter) =>
    f.theme ? (sug?.themes.find((t) => t.slug === f.theme)?.name ?? f.theme.replace(/-/g, " ")) : msg.build.anyTheme;
</script>

<script lang="ts">
  // Which of the commander's EDHREC decks the picks come from: theme, bracket, budget. One line, opened
  // by a tap. Build tab and a deck's build screen.
  import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import { locale } from "$lib/i18n";
  import { openUrl } from "$lib/api";

  const tb = msg.build;
  let {
    sug,
    filter,
    busy,
    onfilter,
    note = "",
  }: {
    sug: Suggestions | null;
    filter: EdhrecFilter;
    busy: boolean;
    onfilter: (f: Partial<EdhrecFilter>) => void;
    /** A line under the choices. */
    note?: string;
  } = $props();

  let open = $state(false);
  let all = $state(false);
  const n = (x: number) => x.toLocaleString(locale);
</script>

{#if open && sug}
  <div class="lpanel efilters">
    <button class="lhead" onclick={() => (open = false)}>
      <SlidersHorizontal size={16} />
      <span class="ltt"><b>EDHREC</b></span>
      <small class="muted">{busy ? "…" : tb.decksMatch(n(sug.num_decks))}</small>
      <span class="chev up"><ChevronDown size={18} /></span>
    </button>
    <h4>{tb.theme}</h4>
    <div class="chips">
      <button class="pill" class:soft={!filter.theme} onclick={() => onfilter({ theme: null })}>{tb.any}</button>
      {#each sug.themes.slice(0, all ? 40 : 7) as t (t.slug)}
        <button class="pill" class:soft={filter.theme === t.slug} onclick={() => onfilter({ theme: t.slug })}>
          {t.name} <small class="muted">{n(t.count)}</small>
        </button>
      {/each}
      {#if sug.themes.length > 7 && !all}<button class="pill" onclick={() => (all = true)}>{tb.moreThemes}</button>{/if}
    </div>
    <h4>{tb.bracket} <small class="muted">{tb.aimFor}</small></h4>
    <div class="hexes">
      {#each BRACKETS as [b, label, colour] (b)}
        <button class="hex" class:on={filter.bracket === b} onclick={() => onfilter({ bracket: filter.bracket === b ? null : b })}>
          <i style:background={colour}>{b}</i>{label}<small>{n(sug.brackets[String(b)] ?? 0)}</small>
        </button>
      {/each}
    </div>
    <div class="budget">
      <h4>{tb.budget}</h4>
      <div class="seg">
        {#each [[null, tb.budgets.any], ["budget", tb.budgets.budget], ["expensive", tb.budgets.expensive]] as [k, l] (l)}
          <button class:soft={filter.budget === k} onclick={() => onfilter({ budget: k })}>{l}</button>
        {/each}
      </div>
    </div>
    <p class="muted small">{note} {tb.fromDecks(n(sug.num_decks))} <button class="link" onclick={() => openUrl(sug!.url)}>{tb.openEdhrec}</button></p>
  </div>
{:else}
  <button class="lpanel eline" onclick={() => (open = true)} disabled={!sug}>
    <SlidersHorizontal size={16} />
    <span>{themeNameOf(sug, filter)} · {filter.bracket ? tb.bracketN(filter.bracket) : tb.anyBracket} · {filter.budget ? tb.budgets[filter.budget] : tb.anyBudget}</span>
    <small class="muted">{busy ? "…" : sug ? n(sug.num_decks) : ""}</small>
    <ChevronDown size={18} color="var(--muted)" />
  </button>
{/if}

<style>
  .lpanel {
    margin-top: 0;
  }
  .small {
    font-size: 12.5px;
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--a1);
    cursor: pointer;
    font: inherit;
  }
  .chips {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .chips .pill {
    flex: none;
    cursor: pointer;
  }
  .chev {
    display: flex;
    color: var(--muted);
    transform: rotate(180deg);
  }
  h4 {
    margin: 10px 0 4px;
    font-size: 13px;
    font-weight: 500;
    color: var(--muted);
  }
  .lhead {
    width: 100%;
    background: none;
    border: none;
    padding: 0;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .ltt b {
    font-size: 16px;
  }
  .eline {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px 10px 14px;
    width: 100%;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .eline span {
    flex: 1;
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .hexes {
    display: flex;
    gap: 5px;
  }
  .hex {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 8px 2px;
    border-radius: calc(14px * var(--rp));
    border: 1px solid var(--edge);
    background: none;
    color: var(--text);
    font: inherit;
    font-size: 11.5px;
    cursor: pointer;
    min-width: 0;
  }
  .hex i {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
    font-style: normal;
    font-weight: 700;
    font-size: 13px;
    color: #fff;
  }
  .hex small {
    color: var(--muted);
    font-size: 10.5px;
  }
  .hex.on {
    background: color-mix(in srgb, var(--a1) 18%, transparent);
    border-color: color-mix(in srgb, var(--a1) 55%, transparent);
  }
  .budget {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 10px;
  }
  .budget h4 {
    margin: 0;
  }
  .budget .seg {
    flex: 1;
  }
</style>
