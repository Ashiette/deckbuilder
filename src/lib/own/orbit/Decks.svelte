<script lang="ts">
  // The decks sit on a large wheel whose centre is off the screen: turned with the thumb.
  import { cardImage } from "$lib/api";
  import Hex from "$lib/Hex.svelte";
  import Pips from "$lib/Pips.svelte";
  import { keep, remember } from "$lib/api";
  import { showCommander } from "$lib/theme.svelte";
  import { tabActive } from "$lib/tabs";
  import type { DecksProps } from "../own.svelte";
  import Art from "../Art.svelte";
  import DeckRows from "../DeckRows.svelte";
  import Stage from "../Stage.svelte";
  import { screen } from "$lib/size.svelte";
  import { artOf, clamp, entrance, finger, need, tween, type Spot } from "../tools";
  import { click, tick, turner } from "./turner";

  let { decks, open, hold, named }: DecksProps = $props();
  const active = tabActive();
  /** The deck pointed at in the names beside. */
  let lit = $state<number | null>(null);
  const CX = -150, CY = 290, R = 300, ST = 0.42;
  const N = $derived(decks.length);
  const round = $derived(N > 5); // the wheel closes on itself
  // svelte-ignore state_referenced_locally
  let pos = $state(Math.max(0, decks.findIndex((d) => d.id === remember("own.deck", 0))));
  const mod = (x: number) => (round ? ((x % N) + N) % N : clamp(x, 0, N - 1));
  const at = $derived(mod(Math.round(pos)));
  $effect(() => {
    const d = decks[at];
    if (!active() || !d) return;
    keep("own.deck", d.id);
    showCommander(artOf(d), d.accent);
    return () => showCommander(null);
  });
  const far = (i: number) => {
    const k = i - pos;
    return round ? ((((k + N / 2) % N) + N) % N) - N / 2 : k;
  };
  let going: { stop: () => void } | null = null, from = 0;
  const settle = (to: number, ms = 520) => {
    const a = pos, b = round ? to : clamp(to, 0, N - 1);
    going?.stop();
    going = tween(ms, (k) => (pos = a + (b - a) * k));
  };
  const near = (p: Spot) => decks.findIndex((_, i) => {
    const a = far(i) * ST;
    return Math.abs(far(i)) < 2.6 && Math.abs(p.y - CY - Math.sin(a) * R) < 50 && p.x > CX + Math.cos(a) * R - 54;
  });
  const touch = turner(CX, CY, {
    start: () => (going?.stop(), (from = pos)),
    turn: (s) => {
      const was = at;
      pos = from - s / ST;
      if (at !== was) click();
    },
    end: (s, more) => settle(Math.round(from - (s + more) / ST)),
    tap: (p) => {
      const i = near(p);
      if (i < 0) settle(Math.round(pos));
      else if (i === at) open(decks[i].id);
      else settle(Math.round(pos + far(i)));
    },
    hold: (p) => {
      const i = near(p);
      if (i >= 0) hold(decks[i]);
    },
  });
  const arrive = () => {
    const a = pos;
    going = tween(800, (k) => (pos = a - 1.4 * (1 - k)));
  };
</script>

<div class="own duo" use:entrance={arrive}>
  <div class="draw"><Stage fit height={580}>
    <div class="wheel" use:finger={touch} data-noswipe>
      <svg width="412" height="580" fill="none" aria-hidden="true">
        <circle cx={CX} cy={CY} r={R + 62} stroke="var(--line-strong)" />
        <g style:transform="rotate({-(pos % 1) * ST}rad)" style:transform-origin="{CX}px {CY}px">{#each { length: 49 } as _, i (i)}<line {...tick(CX, CY, Math.PI / 2 + ((i - 24) * ST) / 8, R - 66, R - (i % 2 ? 60 : 56))} stroke="var(--muted)" stroke-width="1.2" />{/each}</g>
        <path d="M{CX + R - 70} {CY}l-14 -8v16Z" fill="var(--fill)" />
      </svg>
      {#each decks as d, i (d.id)}
        {@const k = far(i)}
        {#if Math.abs(k) < 2.7}
          {@const n = need(d)}
          <button style:left="{CX + Math.cos(k * ST) * R}px" style:top="{CY + Math.sin(k * ST) * R}px" style:opacity={1 - Math.max(0, Math.abs(k) - 1.6)} style:z-index={10 - Math.round(Math.abs(k) * 2)} style:transform="scale({1.24 - Math.min(0.5, Math.abs(k) * 0.3)})" onkeydown={(e) => (e.key === "Enter" ? (i === at ? open(d.id) : settle(Math.round(pos + k))) : e.key.startsWith("Arrow") && (e.preventDefault(), settle(Math.round(pos) + (e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 1))))}>
            <Art of={d.commanders} class={Math.abs(k) < 0.5 ? "on" : lit === d.id ? "lit" : ""} name={named === d.id ? "deck-art" : undefined} />
            <span><strong>{d.name}</strong><span class="row"><Pips identity={d.color_identity} /><Hex n={d.bracket} size={24} /></span><small class={n.kind}>{n.text}</small></span>
          </button>
        {/if}
      {/each}
    </div>
  </Stage></div>
  {#if screen.wide}<DeckRows {decks} {open} {hold} bind:lit on={decks[at]?.id} />{/if}
</div>

<style>
  .wheel {
    position: absolute;
    inset: 0;
    overflow: hidden;
    touch-action: none;
  }
  svg {
    position: absolute;
  }
  button {
    position: absolute;
    width: 96px;
    height: 96px;
    margin: -48px;
  }
  button > :global(:is(img, art-pair)) {
    width: 96px;
    height: 96px;
    border-radius: 50%;
    object-fit: cover;
  }
  button > :global(.lit) {
    box-shadow: 0 0 0 3px var(--bg), 0 0 0 5px var(--text);
  }
  button > :global(.on) {
    box-shadow: 0 0 0 3px var(--bg), 0 0 0 5px var(--fill);
  }
  button > span {
    position: absolute;
    left: 110px;
    top: 0;
    width: 122px;
    height: 96px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 4px;
    text-align: left;
  }
  strong {
    font-size: 17px;
    font-weight: 600;
    line-height: 1.1;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  small {
    font-size: 13px;
    font-weight: 600;
  }
</style>
