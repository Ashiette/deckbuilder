<script lang="ts">
  // The deck's moon with the kinds of card in orbit; the cards follow the rim of a circle. The moon turns over
  // to show its dark side: what is not here.
  import { onMount, tick } from "svelte";
  import { cardImage, type SlotView } from "$lib/api";
  import { cn } from "$lib/cardnames.svelte";
  import { t } from "$lib/i18n";
  import ManaCost from "$lib/ManaCost.svelte";
  import { readiness } from "$lib/moon";
  import { scrollBox } from "$lib/tabs";
  import { screen } from "$lib/size.svelte";
  import { own, type DeckProps } from "../own.svelte";
  import Stage from "../Stage.svelte";
  import { animate, away, byKind, isHere, out, statusKind, tween, whereIs } from "../tools";
  import Moon from "./Moon.svelte";

  let { deck, counts, record, pullable, open, gather, history, tools }: DeckProps = $props();
  const CX = 206, CY = 164, RO = 146;
  const kinds = $derived(byKind(deck.slots));
  const off = $derived(away(deck.slots));
  let kind = $state("");
  let dark = $state(false);
  const shown = $derived(kinds.find((k) => k.key === kind) ?? kinds[0] ?? null);
  const list = $derived(dark ? off : (shown?.slots.filter(isHere) ?? []));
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
  const sats = $derived([...kinds.map((k) => ({ key: k.key, name: k.name, n: k.slots.filter(isHere).reduce((n, s) => n + s.qty, 0) })), { key: "off", name: t.own.notHere, n: offN }]);
  let spin = $state(0);
  onMount(() => void tween(900, (k) => (spin = -1.1 * (1 - k)), out));

  let moonEl: HTMLElement | undefined = $state();
  let listEl: HTMLElement | undefined = $state();
  function arrive() {
    tick().then(() => {
      bend();
      [...(listEl?.children ?? [])].slice(0, 8).forEach((e, i) => animate(e, [{ opacity: 0, transformOrigin: "-352px 50%", transform: "rotate(16deg)" }, { opacity: 1, transformOrigin: "-352px 50%", transform: "none" }], { duration: 620, delay: i * 46 }));
    });
  }
  async function side(to: boolean) {
    if (to !== dark) {
      await animate(moonEl, [{ transform: "scaleX(1)" }, { transform: "scaleX(.02)" }], { duration: 240, easing: "ease-in" })?.finished;
      dark = to;
      animate(moonEl, [{ transform: "scaleX(.02)" }, { transform: "none" }], { duration: 420 });
    }
    arrive();
  }
  const pick = (k: string) => (k === "off" ? side(true) : ((kind = k), side(false)));

  // The rows follow the rim of a circle as the page scrolls.
  function bend() {
    if (!listEl) return;
    // In a pane the rows are as wide as they can be: no curve to eat their room.
    if (screen.panes) {
      for (const e of listEl.children as HTMLCollectionOf<HTMLElement>) e.style.paddingLeft = "16px";
      return;
    }
    const h = window.innerHeight;
    for (const e of listEl.children as HTMLCollectionOf<HTMLElement>) {
      const b = e.getBoundingClientRect(), y = ((b.top + b.height / 2 - h * 0.62) / h) * 892;
      e.style.paddingLeft = `${Math.max(16, -342 + Math.sqrt(Math.max(0, 160000 - y * y)) - 24)}px`;
    }
  }
  onMount(() => {
    const box = scrollBox(listEl), target: EventTarget = box === document.documentElement ? window : box;
    let raf = 0;
    const on = () => (cancelAnimationFrame(raf), (raf = requestAnimationFrame(bend)));
    target.addEventListener("scroll", on, { passive: true });
    on();
    return () => (cancelAnimationFrame(raf), target.removeEventListener("scroll", on));
  });
  $effect(() => {
    void list;
    tick().then(bend);
  });
  const rowName = (s: SlotView) => `${s.qty > 1 ? `${s.qty} ` : ""}${cn(s.name, s.oracle_id)}`;
</script>

<div class="own">
  <Stage height={386} max={1}>
    <svg width="412" height="386" fill="none" aria-hidden="true"><circle cx={CX} cy={CY} r={RO} stroke="var(--line-strong)" stroke-width="1.5" /></svg>
    <button class="big" bind:this={moonEl} style:view-transition-name={screen.panes ? undefined : "deck-art"} onclick={() => side(!dark)} aria-label={t.own.turnMoon} aria-pressed={dark}><Moon size={196} share={dark ? 1 - lit : lit} art={deck.commanders[0]?.scryfall_id ?? null} back={dark} dots={4.6} /></button>
    {#each sats as s, i (s.key)}
      {@const a = ((-14 + (i * 208) / Math.max(1, sats.length - 1)) * Math.PI) / 180 + spin}
      {@const on = dark ? s.key === "off" : s.key === shown?.key}
      <button class="sat" class:on class:off={s.key === "off"} aria-pressed={on} style:left="{CX + Math.cos(Math.PI - a) * RO - 24}px" style:top="{CY + Math.sin(a) * RO - 24}px" onclick={() => pick(s.key)}>{s.n}<span>{s.name}</span></button>
    {/each}
  </Stage>
  <div class="tools">{@render tools()}</div>
  <div class="title">
    <h2>{dark ? t.own.notHere : (shown?.name ?? "")}</h2>
    {#if dark && pullable}<button class="gather" onclick={gather}>{t.deck.gather(pullable)}</button>
    {:else}<button class="rec" onclick={history}>{record.games ? t.own.record(record.wins, record.losses) : t.decks.noGame}</button>{/if}
  </div>
  <div class="list" bind:this={listEl}>
    {#each list as s (s.slot_id)}
      <button data-slot={s.slot_id} class:sel={own.slot === s.slot_id} onclick={() => open(s)}>
        <img src={cardImage(s.scryfall_id, "art_crop")} alt="" loading="lazy" />
        <span class="cut">{rowName(s)}</span>
        <ManaCost cost={s.mana_cost} />
        {#if !isHere(s)}<b class={statusKind(s)}>{whereIs(s)}</b>{/if}
      </button>
    {:else}
      <p>{dark ? t.own.full : t.own.noneHere}</p>
    {/each}
  </div>
</div>

<style>
  .sel {
    background: linear-gradient(90deg, transparent, var(--glass-strong) 12%) !important;
  }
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
  .list button {
    display: flex;
    align-items: center;
    gap: 13px;
    width: 100%;
    min-height: 62px;
    padding-right: 20px !important;
    text-align: left;
  }
  .list img {
    width: 48px;
    height: 48px;
    border-radius: 50%;
    object-fit: cover;
    flex: none;
  }
  .list .cut {
    flex: 1;
    min-width: 0;
  }
  .list b {
    width: 74px;
    text-align: right;
    font-size: 13.5px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .list p {
    padding: 20px 60px;
    color: var(--muted);
  }
</style>
