<script lang="ts">
  // One moon in the middle, the other decks in orbit round it. With many decks ten are lit at a time: turned, the
  // others rise at the bottom as these set there, and the small outer moons show where one is among them all. A tap brings one in on a spiral, and the one
  // that was there goes out to its place. Round "Play a game", one bead per game.
  import { onMount, untrack } from "svelte";
  import Play from "@lucide/svelte/icons/play";
  import ScanLine from "@lucide/svelte/icons/scan-line";
  import Swords from "@lucide/svelte/icons/swords";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import { t } from "$lib/i18n";
  import { readiness } from "$lib/moon";
  import { tabActive } from "$lib/tabs";
  import type { HomeProps } from "../own.svelte";
  import Stage from "../Stage.svelte";
  import { animate, artOf, clamp, finger, inOut, inUse, loop, need, out, recordText, streakText, TAU, tween, wrap, type Spot } from "../tools";
  import Moon from "./Moon.svelte";

  let { decks, sel, select, open, hold, play, live, scan, log, history, results }: HomeProps = $props();
  const active = tabActive();
  const CX = 206, CY = 196, RO = 170, BIG = 196;
  const shown = $derived(decks);
  /** The decks in orbit, each in its place; the one in the middle left one free. */
  let orbit = $state<number[]>([]);
  const LIT = 10;
  const M = $derived(Math.max(1, orbit.length)), many = $derived(M > LIT);
  const ST = $derived(TAU / Math.min(M, LIT));
  const small = $derived(Math.min(60, (TAU * RO * 0.78) / Math.min(M, LIT)));
  let mid = $state(0);
  $effect(() => {
    void [shown, sel];
    untrack(sync);
  });
  /** The moons follow the decks and the one chosen, also from the names below. */
  function sync() {
    if (busy) return; // done again once the two have changed places
    const ids = shown.map((d) => d.id), want = ids.includes(sel) ? sel : (ids[0] ?? 0);
    const fly = mid !== want && ids.includes(mid) && active();
    if (!fly) mid = want;
    const kept = orbit.filter((i) => ids.includes(i) && i !== mid);
    orbit = [...kept, ...ids.filter((i) => i !== mid && !kept.includes(i))];
    if (fly) swap(orbit.indexOf(want));
  }
  let busy = false;
  let turn = $state(0);
  /** While two change places: where each of them is. */
  let flight = $state.raw<Record<number, { x: number; y: number; s: number; z: number }>>({});
  const place = (j: number) => {
    let k = j + 0.5 + turn / ST;
    // More than a full circle: only the ones round the top are up, and those at the bottom rise or set.
    if (many) k = ((((k + M / 2) % M) + M) % M) - M / 2;
    const a = -Math.PI / 2 + k * ST, up = many ? clamp((LIT / 2 - Math.abs(k)) / 0.8, 0, 1) : 1;
    return { a, k, up, x: CX + Math.cos(a) * RO, y: CY + Math.sin(a) * RO };
  };
  const deck = $derived(decks.find((d) => d.id === mid) ?? null);
  const said = $derived(deck ? need(deck) : null);
  const beads = $derived(deck ? results(deck.id).slice(0, 14) : []);
  let nameEl: SVGTextElement | undefined = $state();
  let whatEl: HTMLElement | undefined = $state();
  let beadsEl: SVGElement | undefined = $state();
  let resting = true;
  // It drifts for a while after a tap, then rests: moving for ever would keep the processor busy for nothing.
  onMount(() => loop((dt) => resting && !busy && (turn += dt * (many ? 0.02 : 0.035)), () => active() && inUse()).stop);

  async function swap(j: number) {
    if (busy) return select(orbit[j]); // it comes next
    busy = true;
    const was = mid, now = orbit[j], a0 = place(j).a;
    select(now);
    mid = now;
    animate(nameEl, [{ opacity: 0 }, {}], { duration: 500 });
    animate(whatEl, [{ opacity: 0 }, {}], { duration: 460 });
    animate(beadsEl, [{ transform: "rotate(-70deg)", opacity: 0 }, {}], { duration: 760 });
    await tween(980, (k) => {
      const w = a0 - (1 - k) * Math.PI * 1.1 + Math.PI * 1.1, r = RO * (1 - k), q = Math.min(1, k * 1.05), u = a0 - Math.PI * 1.1 * (1 - q);
      flight = {
        [now]: { x: CX + Math.cos(w - Math.PI * 1.1 * k) * r, y: CY + Math.sin(w - Math.PI * 1.1 * k) * r, s: small + (BIG - small) * k, z: k > 0.5 ? 1 : 2 },
        [was]: { x: CX + Math.cos(u) * RO * q, y: CY + Math.sin(u) * RO * q, s: BIG + (small - BIG) * q, z: k > 0.5 ? 2 : 1 },
      };
    }, inOut).done;
    orbit[j] = was;
    flight = {};
    busy = false;
    sync();
  }
  const at = (id: number) => {
    if (flight[id]) return flight[id];
    if (id === mid) return { x: CX, y: CY, s: BIG, z: 1 };
    const j = orbit.indexOf(id);
    return j < 0 ? { x: CX, y: CY, s: 0, z: 0 } : ((p) => ({ ...p, s: small * p.up, z: 2 }))(place(j));
  };

  // The finger turns the orbit, which goes on for a while.
  let last = 0, speed = 0, going: { stop: () => void } | null = null;
  const angle = (p: Spot) => Math.atan2(p.y - CY, p.x - CX);
  const near = (p: Spot) => orbit.findIndex((_, j) => place(j).up > 0.4 && Math.hypot(p.x - place(j).x, p.y - place(j).y) < Math.max(26, small * 0.62));
  const inMiddle = (p: Spot) => Math.hypot(p.x - CX, p.y - CY) < BIG / 2;
  const touch = {
    start: (p: Spot) => (going?.stop(), (resting = false), (last = angle(p)), (speed = 0)),
    move: (p: Spot) => {
      speed = wrap(angle(p) - last);
      last = angle(p);
      turn += speed;
    },
    end: () => {
      const from = turn, more = Math.max(-1.6, Math.min(1.6, speed * 9));
      going = tween(900, (k) => (turn = from + more * k), out);
      resting = true;
    },
    tap: (p: Spot) => {
      resting = true;
      const j = near(p);
      if (j >= 0) swap(j);
      else if (inMiddle(p)) open(mid);
    },
    hold: (p: Spot) => {
      resting = true;
      const j = near(p), d = decks.find((x) => x.id === (j >= 0 ? orbit[j] : inMiddle(p) ? mid : -1));
      if (d) hold(d);
    },
  };
</script>

<div class="own">
  <Stage height={676} cut={398} beside={400}>
    <svg class="lines" width="412" height="400" fill="none">
      <circle cx={CX} cy={CY} r={RO} stroke="var(--line-strong)" stroke-width="1.5" />
      {#if many}{#each orbit as id, j (id)}{@const a = -Math.PI / 2 + ((j + 0.5 + turn / ST) / M) * TAU}{@const lit = Math.abs(place(j).k) < LIT / 2}<circle cx={CX + Math.cos(a) * 203} cy={CY + Math.sin(a) * 203 + 2} r={lit ? 2.6 : 1.5} fill={lit ? "var(--fill)" : "var(--muted)"} />{/each}{/if}
      <path id="ph-name" d="M{CX - 133} {CY}A133 133 0 0 0 {CX + 133} {CY}" />
      <text bind:this={nameEl} font-weight="600" font-size={(deck?.name.length ?? 0) > 22 ? 19 : 27} letter-spacing="-.4" text-anchor="middle" fill="var(--text)"><textPath href="#ph-name" startOffset="50%">{deck?.name ?? ""}</textPath></text>
    </svg>
    <div class="wheel" use:finger={touch} data-noswipe>
      {#each shown as d (d.id)}
        {@const p = at(d.id)}
        {#if p.s > 5}<button
          class="moon"
          style:transform="translate({p.x - BIG / 2}px, {p.y - BIG / 2}px) scale({p.s / BIG})"
          style:z-index={p.z}
          aria-label={d.id === mid ? d.name : t.home.show(d.name)}
          onkeydown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), d.id === mid ? open(d.id) : swap(orbit.indexOf(d.id)))}
        ><Moon size={BIG} share={readiness(d)} art={d.commanders.map((c) => c.scryfall_id)} dots={5} /></button>{/if}
      {/each}
    </div>
    {#snippet below()}
    {#if deck && said}
      <div class="what" bind:this={whatEl}>
        <div class="row"><Pips identity={deck.color_identity} /><span>{recordText(deck.record)}</span><Hex n={deck.bracket} size={26} /></div>
        <strong class={said.kind}>{said.text}</strong>
      </div>
    {/if}
    <svg class="beads" bind:this={beadsEl} width="180" height="180" viewBox="-90 -90 180 180" aria-hidden="true">
      {#each { length: 14 } as _, i (i)}
        {@const a = ((i + 0.5) / 14) * TAU - Math.PI / 2}
        <circle cx={Math.cos(a) * 78} cy={Math.sin(a) * 78} r={beads[i] === "win" ? 6.5 : beads[i] ? 5.8 : 1.6} fill={beads[i] === "win" ? "var(--fill)" : beads[i] ? "none" : "var(--faint)"} stroke={beads[i] && beads[i] !== "win" ? "var(--muted)" : "none"} stroke-width="1.5" stroke-dasharray={beads[i] === "draw" ? "3 3" : undefined} />
      {/each}
    </svg>
    <button class="play" onclick={play}><Play size={24} />{live ? t.home.continueGame : t.home.playGame}</button>
    <button class="ring" style="left:40px" onclick={scan} aria-label={t.scan.title}><ScanLine size={20} /></button>
    <button class="ring" style="right:40px" onclick={log} aria-label={t.home.logGame}><Swords size={20} /></button>
    <button class="streak" onclick={history}>{deck?.record.games ? streakText(results(deck.id)) : ""}</button>
    {/snippet}
  </Stage>
</div>

<style>
  .lines,
  .wheel {
    position: absolute;
    inset: 0;
  }
  .lines {
    font-family: var(--font);
    pointer-events: none;
  }
  .wheel {
    height: 392px;
    touch-action: pan-y;
  }
  .moon {
    position: absolute;
    left: 0;
    top: 0;
    width: 196px;
    height: 196px;
    border-radius: 50% !important;
  }
  .what {
    position: absolute;
    left: 24px;
    right: 24px;
    top: 402px;
    text-align: center;
  }
  .row {
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 10px;
    color: var(--muted);
    margin-bottom: 5px;
  }
  .beads {
    position: absolute;
    left: 116px;
    top: 466px;
  }
  .play {
    position: absolute;
    left: 144px;
    top: 494px;
    width: 124px;
    height: 124px;
    border-radius: 50% !important;
    background: var(--fill) !important;
    color: var(--on-accent) !important;
    font-weight: 700 !important;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 5px;
    line-height: 1.15 !important;
    text-align: center;
    padding: 0 18px !important;
  }
  .ring {
    position: absolute;
    top: 530px;
    width: 52px;
    height: 52px;
    display: grid;
    place-items: center;
    border: 1.5px solid var(--line-strong) !important;
    border-radius: 50% !important;
  }
  .streak {
    position: absolute;
    left: 60px;
    right: 60px;
    top: 646px;
    text-align: center;
    font-weight: 600 !important;
  }
</style>
