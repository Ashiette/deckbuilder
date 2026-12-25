<script lang="ts">
  // A ring of a hundred marks, one per card: turned, it goes from deck to deck. The inner ring is the deck's own
  // games from the latest: thick for a win, thin for a loss, the streak going on the brightest.
  import { untrack } from "svelte";
  import Play from "@lucide/svelte/icons/play";
  import ScanLine from "@lucide/svelte/icons/scan-line";
  import Swords from "@lucide/svelte/icons/swords";
  import { cardImage } from "$lib/api";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import { t } from "$lib/i18n";
  import { readiness } from "$lib/moon";
  import type { HomeProps } from "../own.svelte";
  import Stage from "../Stage.svelte";
  import { animate, artOf, entrance, finger, need, recordText, streakOf, streakText, TAU, tween, wrap, type Spot } from "../tools";
  import { arc, click, tick, turner } from "./turner";

  let { decks, sel, select, open, hold, play, live, scan, log, history, results }: HomeProps = $props();
  const CX = 206, CY = 206, N = $derived(decks.length);
  // One turn passes six decks at most, so that a deck is never a hair's breadth.
  const PER = $derived(TAU / Math.max(1, Math.min(6, N)));
  const at = $derived(Math.max(0, decks.findIndex((d) => d.id === sel)));
  // svelte-ignore state_referenced_locally
  let pos = $state(at);
  let born = $state(1);
  let going: { stop: () => void } | null = null, touching = false;
  const mod = (x: number) => ((x % N) + N) % N;
  $effect(() => {
    const i = at;
    untrack(() => {
      if (!touching && mod(Math.round(pos)) !== i) pos = i;
    });
  });
  const deck = $derived(decks[at]);
  const said = $derived(need(deck));
  const games = $derived(results(deck.id).slice(0, 24));
  const run = $derived(streakOf(games));
  // Which of the hundred marks are not here: the same ones each time for a deck.
  const marks = $derived.by(() => {
    const out = Array.from({ length: 100 }, () => "here");
    let x = deck.id * 97 + 5;
    const next = () => ((x = (x * 1103515245 + 12345) % 2147483648), x / 2147483648);
    const off = [["miss", deck.missing], ...(deck.planned ? [] : [["box", deck.in_box], ["other", deck.other_deck]])] as [string, number][];
    for (const [k, n] of off)
      for (let left = Math.min(n, out.filter((m) => m === "here").length); left > 0; ) {
        const j = Math.floor(next() * 100);
        if (out[j] === "here") ((out[j] = k), left--);
      }
    return out;
  });
  let picEl: HTMLElement | undefined = $state();
  function show(i: number) {
    if (decks[i].id === sel) return;
    click();
    select(decks[i].id);
    tween(520, (k) => (born = k));
    animate(picEl, [{ clipPath: "circle(6% at 50% 50%)", transform: "rotate(-20deg) scale(1.2)" }, { clipPath: "circle(72% at 50% 50%)", transform: "none" }], { duration: 620 });
  }
  let from = 0;
  const settle = (to: number) => {
    const a = pos;
    going = tween(520, (k) => ((pos = a + (to - a) * k), show(mod(Math.round(pos)))));
    touching = false;
  };
  const inside = (p: Spot) => Math.hypot(p.x - CX, p.y - CY) < 122;
  const touch = turner(CX, CY, {
    start: () => ((touching = true), going?.stop(), (from = pos)),
    turn: (s) => ((pos = from - s / PER), show(mod(Math.round(pos)))),
    end: (s, more) => settle(Math.round(from - (s + more) / PER)),
    tap: (p) => {
      touching = false;
      if (inside(p)) return open(deck.id);
      const k = Math.round(wrap(Math.atan2(p.x - CX, CY - p.y)) / PER);
      settle(Math.round(pos) + k);
    },
    hold: () => ((touching = false), hold(deck)),
  });
  const beads = $derived(Array.from({ length: Math.min(6, N) }, (_, k) => k));
</script>

<div class="own" use:entrance={() => void tween(900, (k) => (born = k))}>
  <Stage height={646} cut={414} beside={414}>
    <div class="ring" use:finger={touch} data-noswipe>
      <svg width="412" height="412" fill="none" aria-hidden="true">
        <g style:transform="rotate({-pos * PER}rad)" style:transform-origin="{CX}px {CY}px">
          {#each marks as m, i (i)}{#if i < 100 * born}<line {...tick(CX, CY, (i / 100) * TAU, 158, m === "here" ? 173 : 182)} class={m} stroke="currentColor" stroke-width={m === "here" ? 1.7 : 3.4} />{/if}{/each}
          {#each beads as k (k)}<circle cx={CX + Math.sin(k * PER) * 190} cy={CY - Math.cos(k * PER) * 190} r={mod(Math.round(pos)) % beads.length === k ? 5 : 3.6} fill={mod(Math.round(pos)) % beads.length === k ? "var(--fill)" : "var(--text)"} />{/each}
        </g>
        <circle cx={CX} cy={CY} r="190" stroke="var(--line-strong)" />
        {#if !games.length}<circle cx={CX} cy={CY} r="140" stroke="var(--line-strong)" />{/if}
        {#each games as g, i (i)}
          {@const u = TAU / games.length}
          {#if i / games.length <= born}<path d={arc(CX, CY, 140, i * u + 0.035, (i + 1) * u - 0.035)} stroke={i < run ? (g === "loss" ? "var(--fill)" : "var(--text)") : "var(--muted)"} opacity={i < run ? 1 : 0.62} stroke-width={g === "win" ? (i < run ? 13 : 7) : i < run ? 5 : 1.8} />{/if}
        {/each}
        <path d="M{CX} 19L{CX - 8} 4H{CX + 8}Z" fill="var(--fill)" />
      </svg>
      <button class="pic" aria-label={deck.name} onkeydown={(e) => (e.key === "Enter" ? open(deck.id) : e.key === "ArrowRight" ? settle(Math.round(pos) + 1) : e.key === "ArrowLeft" && settle(Math.round(pos) - 1))}>{#if artOf(deck)}<img bind:this={picEl} src={cardImage(artOf(deck)!, "art_crop")} alt="" draggable="false" />{/if}</button>
    </div>
    {#snippet below()}
    <div class="what">
      <h2 style:font-size="{deck.name.length > 22 ? 25 : deck.name.length > 12 ? 32 : 42}px">{deck.name}</h2>
      <div class="row"><Pips identity={deck.color_identity} /><span>{recordText(deck.record)}</span><Hex n={deck.bracket} size={27} /></div>
      <p><b>{t.own.ofHere(Math.round(Math.max(0, readiness(deck)) * 100))}</b>{#if said.kind !== "here"} · <b class={said.kind}>{said.text}</b>{/if}</p>
    </div>
    <div class="acts"><button class="main" onclick={play}><Play size={18} /> {live ? t.home.continueGame : t.home.playGame}</button><button class="rd" onclick={scan} aria-label={t.scan.title}><ScanLine size={19} /></button><button class="rd" onclick={log} aria-label={t.home.logGame}><Swords size={19} /></button></div>
    <button class="streak" onclick={history}><b class:miss={games[0] === "loss"}>{streakText(games)}</b>{#if games.length}<small>{t.own.innerRing}</small>{/if}</button>
    {/snippet}
  </Stage>
</div>

<style>
  .ring {
    position: absolute;
    left: 0;
    top: 0;
    width: 412px;
    height: 412px;
    touch-action: pan-y;
  }
  svg {
    position: absolute;
    inset: 0;
  }
  svg .here {
    color: var(--text);
  }
  .pic {
    position: absolute;
    left: 86px;
    top: 86px;
    width: 240px;
    height: 240px;
    border-radius: 50% !important;
    overflow: hidden;
  }
  .pic img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .what {
    position: absolute;
    left: 20px;
    right: 20px;
    top: 414px;
    text-align: center;
  }
  h2 {
    font-weight: 600;
    letter-spacing: -0.02em;
    line-height: 1.08;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .row,
  .acts {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
  }
  .row {
    margin: 8px 0 5px;
  }
  .acts {
    position: absolute;
    left: 20px;
    right: 20px;
    top: 538px;
  }
  .main {
    height: 52px;
    padding: 0 24px !important;
    border-radius: 26px !important;
    display: flex;
    align-items: center;
    gap: 9px;
    background: var(--fill) !important;
    color: var(--on-accent) !important;
    font-weight: 700 !important;
  }
  .rd {
    width: 50px;
    height: 50px;
    border-radius: 50% !important;
    border: 1px solid var(--line-strong) !important;
    display: grid;
    place-items: center;
  }
  .streak {
    position: absolute;
    left: 20px;
    right: 20px;
    top: 598px;
    text-align: center;
  }
  .streak small {
    display: block;
    color: var(--muted);
    font-size: 13px;
  }
</style>
