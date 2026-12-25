<script lang="ts">
  // Two colours tapped flow together: both, starting with the cards that are both.
  import { locale, t } from "$lib/i18n";
  import type { CollectionProps } from "../own.svelte";
  import CardGrid from "../CardGrid.svelte";
  import Stage from "../Stage.svelte";
  import { tween } from "../tools";
  import Goo from "./Goo.svelte";

  let { piles, open, hold }: CollectionProps = $props();
  let sel = $state<string[]>([]);
  const on = $derived.by(() => {
    const kept = sel.filter((k) => piles.some((p) => p.key === k));
    return kept.length ? kept : piles.slice(0, 1).map((p) => p.key);
  });
  const mix = (k: string) => (sel = on.includes(k) ? (on.length > 1 ? on.filter((x) => x !== k) : on) : [...on, k].slice(-2));
  type Spot3 = { x: number; y: number; s: number };
  const goal = $derived.by(() => {
    const rest = piles.filter((p) => !on.includes(p.key));
    return Object.fromEntries(
      piles.map((p): [string, Spot3] => {
        const k = on.indexOf(p.key);
        return [p.key, k >= 0 ? { x: on.length === 1 ? 206 : 206 + (k ? 48 : -48), y: 66, s: 116 } : { x: 206 + (rest.indexOf(p) - (rest.length - 1) / 2) * (rest.length > 5 ? 62 : 70), y: 166, s: 48 }];
      }),
    );
  });
  let at = $state.raw<Record<string, Spot3>>({});
  $effect(() => {
    const to = goal;
    let from: Record<string, Spot3> | null = null;
    const run = tween(720, (k) => {
      from ??= Object.fromEntries(Object.entries(to).map(([key, v]) => [key, at[key] ?? v]));
      at = Object.fromEntries(Object.entries(to).map(([key, v]) => [key, { x: from![key].x + (v.x - from![key].x) * k, y: from![key].y + (v.y - from![key].y) * k, s: from![key].s + (v.s - from![key].s) * k }]));
    });
    return () => run.stop();
  });
  const chosen = $derived(on.map((k) => piles.find((p) => p.key === k)!));
  const WUBRG = "WUBRG";
  const cards = $derived.by(() => {
    if (chosen.length < 2) return chosen[0]?.cards ?? [];
    const [a, b] = chosen;
    const both = WUBRG.includes(a.key) && WUBRG.includes(b.key) ? (piles.find((p) => p.key === "M")?.cards ?? []).filter((c) => c.colors.includes(a.key) && c.colors.includes(b.key)) : [];
    const turns = Array.from({ length: Math.max(a.cards.length, b.cards.length) }, (_, i) => [a.cards[i], b.cards[i]]).flat().filter(Boolean);
    return [...both, ...turns];
  });
  const n = $derived(cards.reduce((x, c) => x + c.qty, 0));
</script>

<div class="own">
  <Stage height={206}>
    <Goo>{#each piles as p (p.key)}{@const o = at[p.key] ?? goal[p.key]}<i style="left:{o.x - o.s / 2}px;top:{o.y - o.s / 2}px;width:{o.s}px;height:{o.s}px;background:{p.colour}"></i>{/each}</Goo>
    {#each piles as p (p.key)}
      {@const o = at[p.key] ?? goal[p.key]}
      <button aria-pressed={on.includes(p.key)} aria-label="{p.name}: {p.n}" style="left:{o.x - o.s / 2}px;top:{o.y - o.s / 2}px;width:{o.s}px;height:{o.s}px;color:{p.on} !important" onclick={() => mix(p.key)}><b style:font-size="{on.includes(p.key) ? 23 : 13}px">{p.n.toLocaleString(locale)}</b>{#if on.includes(p.key)}<span>{p.name}</span>{/if}</button>
    {/each}
  </Stage>
  <header><h2>{chosen.length > 1 ? t.own.both(chosen[0].name, chosen[1].name) : (chosen[0]?.name ?? "")}</h2><small>{t.common.cards(n)}</small></header>
  {#if chosen.length < 2 && piles.length > 1}<p>{t.own.mix}</p>{/if}
  <div class="grid"><CardGrid {cards} {open} {hold} enter={{ opacity: 0, transform: "scale(.6)", borderRadius: "50%" }} /></div>
</div>

<style>
  button {
    position: absolute;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    line-height: 1.1 !important;
    border-radius: 50% !important;
  }
  button span {
    font-size: 13px;
    font-weight: 700;
  }
  header {
    display: flex;
    align-items: baseline;
    padding: 0 24px;
  }
  h2 {
    flex: 1;
    font-size: 21px;
  }
  small,
  p {
    color: var(--muted);
  }
  p {
    padding: 2px 24px 0;
    font-size: 14px;
  }
  .grid {
    padding: 12px 20px 0;
  }
</style>
