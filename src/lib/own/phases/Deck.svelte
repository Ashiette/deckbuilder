<script lang="ts">
  // The deck's moon with the kinds of card in orbit: a tap goes to them in the list. The moon turns over to show its
  // dark side: only what is not here.
  import { onMount, tick } from "svelte";
  import { t } from "$lib/i18n";
  import { readiness } from "$lib/moon";
  import { screen } from "$lib/size.svelte";
  import type { DeckProps } from "../own.svelte";
  import Stage from "../Stage.svelte";
  import { animate, byKind, out, toSection, tween } from "../tools";
  import Moon from "./Moon.svelte";

  let { deck, counts, record, pullable, gather, history, tools, cards, onlyAway: dark, setAway }: DeckProps = $props();
  const CX = 206, CY = 164, RO = 146;
  const kinds = $derived(byKind(deck.slots));
  let kind = $state("");
  const share = $derived(readiness({ ...counts, planned: false }));
  const offN = $derived(counts.missing + counts.in_box + counts.other_deck);
  // The moon fills by itself when cards are gathered.
  let lit = $state(0);
  $effect(() => {
    const to = Math.max(0, share);
    let from = 0;
    const run = tween(700, (k) => ((from ||= lit), (lit = from + (to - from) * k)));
    return () => run.stop();
  });
  const sats = $derived([...kinds.map((k) => ({ key: k.key, name: k.name, n: k.n })), ...(offN || dark ? [{ key: "off", name: t.own.notHere, n: offN }] : [])]);
  let spin = $state(0);
  onMount(() => void tween(900, (k) => (spin = -1.1 * (1 - k)), out));

  let moonEl: HTMLElement | undefined = $state();
  async function side(to: boolean) {
    if (to === dark) return;
    await animate(moonEl, [{ transform: "scaleX(1)" }, { transform: "scaleX(.02)" }], { duration: 240, easing: "ease-in" })?.finished;
    setAway(to);
    await tick();
    animate(moonEl, [{ transform: "scaleX(.02)" }, { transform: "none" }], { duration: 420 });
  }
  async function pick(k: string) {
    if (k === "off") return side(!dark);
    kind = k;
    await side(false);
    await tick();
    toSection(moonEl, k);
  }
</script>

<div class="own">
  <Stage height={386} max={1}>
    <svg width="412" height="386" fill="none" aria-hidden="true"><circle cx={CX} cy={CY} r={RO} stroke="var(--line-strong)" stroke-width="1.5" /></svg>
    <button class="big" bind:this={moonEl} style:view-transition-name={screen.panes ? undefined : "deck-art"} onclick={() => side(!dark)} aria-label={t.own.turnMoon} aria-pressed={dark}><Moon size={196} share={dark ? 1 - lit : lit} art={deck.commanders.map((c) => c.scryfall_id)} back={dark} dots={4.6} /></button>
    {#each sats as s, i (s.key)}
      {@const a = ((-14 + (i * 208) / Math.max(1, sats.length - 1)) * Math.PI) / 180 + spin}
      {@const on = dark ? s.key === "off" : s.key === kind}
      <button class="sat" class:on class:off={s.key === "off"} aria-pressed={on} style:left="{CX + Math.cos(Math.PI - a) * RO - 24}px" style:top="{CY + Math.sin(a) * RO - 24}px" onclick={() => pick(s.key)}>{s.n}<span>{s.name}</span></button>
    {/each}
  </Stage>
  <div class="tools">{@render tools()}</div>
  {#if (dark && pullable) || !screen.panes}<div class="title">
    {#if dark && pullable}<h2>{t.own.notHere}</h2><button class="gather" onclick={gather}>{t.deck.gather(pullable)}</button>
    {:else}<button class="rec" onclick={history}>{record.games ? t.own.record(record.wins, record.losses) : t.decks.noGame} ›</button>{/if}
  </div>{/if}
</div>
{@render cards(null)}

<style>
  svg {
    position: absolute;
    inset: 0;
  }
  .big {
    position: absolute;
    left: 108px;
    top: 66px;
    width: 196px;
    height: 196px;
    border-radius: 50% !important;
  }
  .sat {
    position: absolute;
    width: 48px;
    height: 48px;
    border-radius: 50% !important;
    text-align: center;
    font-weight: 700 !important;
    font-size: 16px !important;
    font-variant-numeric: tabular-nums;
    background: var(--glass-strong) !important;
    border: 1.5px solid var(--line-strong) !important;
  }
  .sat span {
    position: absolute;
    left: 50%;
    top: 49px;
    transform: translateX(-50%);
    font-size: 12px;
    font-weight: 500;
    color: var(--muted);
    white-space: nowrap;
    /* The orbit passes behind the word. */
    text-shadow: 0 0 3px var(--bg), 0 0 3px var(--bg), 0 0 5px var(--bg), 0 0 5px var(--bg);
  }
  .sat.off {
    background: var(--bg) !important;
    border: 1.5px dashed var(--danger) !important;
    color: var(--danger) !important;
  }
  .sat.on {
    background: var(--fill) !important;
    border: none !important;
    color: var(--on-accent) !important;
  }
  .sat.on span {
    color: var(--text);
    font-weight: 700;
  }
  .tools {
    padding: 0 16px;
  }
  .title {
    display: flex;
    align-items: center;
    min-height: 48px;
    padding: 0 20px 0 24px;
  }
  h2 {
    flex: 1;
    margin: 0;
    font-size: 21px;
    font-weight: 600;
  }
  .gather {
    height: 46px;
    padding: 0 20px !important;
    border-radius: 23px !important;
    background: var(--fill) !important;
    color: var(--on-accent) !important;
    font-weight: 700 !important;
  }
  .rec {
    color: var(--muted) !important;
  }
</style>
