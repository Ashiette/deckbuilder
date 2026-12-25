<script lang="ts">
  // A colour's cards as the app's own list sorts them: by guild or shard when there are several, by type, then from
  // mythic to common. Further down, a small bar brings the colours, the types and the way back up.
  import { tick, untrack } from "svelte";
  import ArrowUp from "@lucide/svelte/icons/arrow-up";
  import { cardImage, type CollectionEntry } from "$lib/api";
  import { cn } from "$lib/cardnames.svelte";
  import { rarityGroup, RARITY_ORDER } from "$lib/grouping";
  import { t } from "$lib/i18n";
  import { stillMotion } from "$lib/prefs.svelte";
  import { press } from "$lib/press";
  import { screen } from "$lib/size.svelte";
  import { scrollBox, tabActive } from "$lib/tabs";
  import Chips from "./Chips.svelte";
  import { own, type ColourPile, type Part } from "./own.svelte";
  import { animate } from "./tools";

  let {
    parts,
    piles,
    on,
    pick,
    cols = 3,
    gap = 12,
    enter,
    step = 40,
    open,
    hold,
  }: {
    parts: Part[];
    /** Every colour, for the bar; `on`: those shown. */
    piles: ColourPile[];
    on: string[];
    pick: (key: string) => void;
    cols?: number;
    gap?: number;
    enter: Keyframe;
    step?: number;
    open: (oracle: string, list: string[]) => void;
    hold: (e: CollectionEntry) => void;
  } = $props();

  const active = tabActive();
  // One row of cards per section: "WB|Creature".
  const rows = $derived.by(() => {
    let i = 0;
    return parts.flatMap((p) => p.dividers.map((d, j) => ({ key: `${p.key}|${d.key}`, part: j ? null : p, d, at: (i += d.cards.length) - d.cards.length })));
  });
  const several = $derived(parts.length > 1);
  const chips = $derived(several ? parts.map((p) => ({ key: p.key, label: p.label, n: p.count, symbols: p.symbols })) : (parts[0]?.dividers ?? []).map((d) => ({ key: `${parts[0].key}|${d.key}`, label: d.label, n: d.count })));
  const order = $derived(parts.flatMap((p) => p.dividers.flatMap((d) => d.cards.map((c) => c.oracle_id))));
  const rarities = (cards: CollectionEntry[]) => RARITY_ORDER.map((r) => [r, cards.reduce((n, c) => n + (rarityGroup(c.rarity) === r ? c.qty : 0), 0)] as const).filter(([, n]) => n);

  // A colour can have hundreds of cards: more are drawn as the end comes near.
  let shown = $state(30);
  let box: HTMLElement | undefined = $state();
  let end: HTMLElement | undefined = $state();
  const what = $derived(on.join() + "/" + parts.map((p) => p.key).join());
  $effect(() => {
    void what;
    untrack(() => {
      shown = 30;
      here = chips[0]?.key ?? "";
      tick().then(() => [...(box?.querySelectorAll(".card") ?? [])].slice(0, 12).forEach((e, i) => animate(e, [enter, {}], { duration: 520, delay: i * step })));
    });
  });
  $effect(() => {
    if (!end) return;
    const near = new IntersectionObserver((x) => x[0].isIntersecting && shown < order.length && (shown += 30), { rootMargin: "900px" });
    near.observe(end);
    return () => near.disconnect();
  });

  let here = $state("");
  let away = $state(false);
  let top = $state(0);
  /** The bar starts higher than the list it belongs to, by this much. */
  let lift = $state(0);
  const barH = 104;
  /** The room taken at the top by the app's own bar. */
  const roof = () => (screen.size === "phone" ? (box?.closest(".page")?.querySelector<HTMLElement>(".top")?.offsetHeight ?? 0) : 0);
  $effect(() => {
    if (!box) return;
    const sc = scrollBox(box), target: EventTarget = sc === document.documentElement ? window : sc;
    let raf = 0;
    const look = () => {
      raf = 0;
      if (!box || !active()) return;
      const base = sc === document.documentElement ? 0 : sc.getBoundingClientRect().top;
      top = roof();
      const line = base + top;
      // The bar takes over just as the words under the drawing reach its own.
      const gap = box.getBoundingClientRect().top - line;
      away = gap < 46;
      lift = Math.max(0, Math.min(46, gap));
      let k = chips[0]?.key ?? "";
      for (const h of box.querySelectorAll<HTMLElement>("[data-jump]")) {
        if (h.getBoundingClientRect().top > line + barH + 40) break;
        k = h.dataset.jump!;
      }
      here = several ? k.split("|")[0] : k;
    };
    const on = () => (raf ||= requestAnimationFrame(look));
    target.addEventListener("scroll", on, { passive: true });
    return () => (cancelAnimationFrame(raf), target.removeEventListener("scroll", on));
  });
  async function jump(key: string) {
    shown = order.length;
    await tick();
    const h = [...(box?.querySelectorAll<HTMLElement>("[data-jump]") ?? [])].find((e) => e.dataset.jump === key || (several && e.dataset.jump!.startsWith(key + "|")));
    const sc = scrollBox(box);
    if (h) sc.scrollTo({ top: sc.scrollTop + h.getBoundingClientRect().top - (sc === document.documentElement ? 0 : sc.getBoundingClientRect().top) - roof() - barH - 4, behavior: stillMotion() ? "auto" : "smooth" });
  }
  const up = () => scrollBox(box).scrollTo({ top: 0, behavior: stillMotion() ? "auto" : "smooth" });
  // Another colour from the bar: its first card, not the middle of its list.
  async function other(key: string) {
    const sc = scrollBox(box);
    pick(key);
    await tick();
    if (box?.isConnected) sc.scrollTo({ top: sc.scrollTop + box.getBoundingClientRect().top - (sc === document.documentElement ? 0 : sc.getBoundingClientRect().top) - roof() - 44 });
  }
  // The details were swiped to another card: the list follows.
  $effect(() => {
    const o = own.card;
    if (!o || screen.panes) return;
    untrack(async () => {
      if (order.indexOf(o) >= shown) shown = order.length;
      await tick();
      box?.querySelector(`[data-o="${CSS.escape(o)}"]`)?.scrollIntoView({ block: "center" });
    });
  });
</script>

<div class="sections" bind:this={box}>
  <div class="float" style:top="{top}px">
    <div class="dock" class:away style:top="{-lift}px" inert={!away}>
      <div class="cols">
        <button class="up" onclick={up} aria-label={t.own.toTop}><ArrowUp size={20} /></button>
        {#each piles as p (p.key)}<button class="dot" aria-label={p.name} aria-pressed={on.includes(p.key)} onclick={() => other(p.key)}><i style:background={p.colour}></i></button>{/each}
      </div>
      <Chips items={chips} on={here} go={jump} />
    </div>
  </div>
  {#if chips.length > 1}<div class="jumps"><Chips items={chips} on={here} go={jump} /></div>{/if}
  {#each rows as r (r.key)}
    {#if r.at < shown}
      {#if r.part && several}<h3 data-jump={r.key}>{#each r.part.symbols as s (s)}<i class="ms ms-{s} ms-cost"></i>{/each}{r.part.label} <small>{r.part.count}</small></h3>{/if}
      <h4 data-jump={r.part && several ? undefined : r.key}>
        {r.d.label} <small>{r.d.count}</small>
        <span>{#each rarities(r.d.cards) as [k, n] (k)}<b title={t.own.rarity[k]}><i class="gem {k}"></i>{n}</b>{/each}</span>
      </h4>
      <div class="grid" style:grid-template-columns={screen.panes ? "repeat(auto-fill, minmax(132px, 1fr))" : `repeat(${cols}, minmax(0, 1fr))`} style:gap="{gap}px">
        {#each r.d.cards.slice(0, shown - r.at) as c, i (c.oracle_id)}
          <button class="card r-{rarityGroup(c.rarity)}" data-i={r.at + i} data-o={c.oracle_id} class:sel={own.card === c.oracle_id} use:press={() => hold(c)} onclick={() => open(c.oracle_id, order)}>
            <img src={cardImage(c.scryfall_id)} alt={cn(c.name, c.oracle_id)} loading="lazy" />
            {#if c.qty > 1}<b>×{c.qty}</b>{/if}
          </button>
        {/each}
      </div>
    {/if}
  {:else}
    <p>{t.own.empty}</p>
  {/each}
</div>
{#key shown}<i class="end" bind:this={end}></i>{/key}

<style>
  .sections {
    --x: var(--sec-x, 20px);
    --chips-x: var(--x);
    padding-bottom: 8px;
  }
  .float {
    position: sticky;
    z-index: 12;
    height: 0;
  }
  .dock {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: 104px;
    padding-top: 4px;
    background: var(--bg);
    border-bottom: 1px solid var(--line-strong);
    opacity: 0;
    translate: 0 -12px;
    pointer-events: none;
    transition: opacity 0.2s, translate 0.25s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .dock.away {
    opacity: 1;
    translate: 0 0;
    pointer-events: auto;
  }
  .cols {
    display: flex;
    justify-content: space-between;
    max-width: 520px;
    padding: 0 calc(var(--x) - 8px);
  }
  .cols button {
    flex: 0 1 44px;
    height: 44px;
    display: grid;
    place-items: center;
  }
  .dot i {
    width: 24px;
    height: 24px;
    border-radius: var(--own-dot, 50%);
    border: 1px solid var(--line-strong);
  }
  .dot[aria-pressed="true"] i {
    box-shadow: 0 0 0 3px var(--bg), 0 0 0 5px var(--fill);
  }
  .jumps {
    padding-top: 6px;
  }
  .sections h3,
  .sections h4 {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    padding: 0 var(--x);
  }
  h3 {
    padding-top: 22px !important;
    font-size: 21px;
  }
  h3 .ms {
    font-size: 15px;
  }
  h4 {
    min-height: 44px;
    font-size: 16px;
    font-weight: 600;
  }
  small {
    color: var(--muted);
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }
  h4 span {
    margin-left: auto;
    display: flex;
    gap: 10px;
    font-size: 13px;
    font-weight: 500;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  h4 span b {
    display: flex;
    align-items: center;
    gap: 4px;
    font-weight: 500;
  }
  .gem {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #6d6d6d;
  }
  .gem.mythic {
    background: #f06a2c;
  }
  .gem.rare {
    background: #e0b64a;
  }
  .gem.uncommon {
    background: var(--uncommon, #b9c6d4);
  }
  :global([data-theme="light"]) .sections {
    --uncommon: #7d8a99;
  }
  .grid {
    display: grid;
    padding: 0 var(--x);
  }
  .card {
    position: relative;
    min-width: 0;
    aspect-ratio: 63 / 88;
  }
  .card.sel {
    outline: 3px solid var(--fill);
    outline-offset: 3px;
    border-radius: 5% / 3.6%;
  }
  .card img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
    border-radius: 5% / 3.6%;
  }
  /* Settings › Look and feel: the rarity's glow, as in the app's own list. */
  :global(.glow) .r-mythic:not(.sel) img {
    box-shadow: 0 0 0 1.5px #f06a2c, 0 0 14px 2px rgba(240, 106, 44, 0.7);
  }
  :global(.glow) .r-rare:not(.sel) img {
    box-shadow: 0 0 0 1.5px #e0b64a, 0 0 14px 2px rgba(224, 182, 74, 0.6);
  }
  :global(.glow) .r-uncommon:not(.sel) img {
    box-shadow: 0 0 0 1.5px var(--uncommon, #b9c6d4);
  }
  .card b {
    position: absolute;
    right: 4px;
    bottom: 4px;
    padding: 2px 8px;
    border-radius: 10px;
    font-size: 13px;
    background: var(--bg);
    color: var(--text);
  }
  p {
    padding: 20px var(--x) !important;
    color: var(--muted);
  }
  .end {
    display: block;
    height: 1px;
  }
</style>
