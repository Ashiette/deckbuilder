<script lang="ts">
  // One ring of forty marks for every forty life: a new one is born outside, the others move in. The finger turns it.
  import { density } from "$lib/size.svelte";
  import { cardImage } from "$lib/api";
  import type { LifeProps } from "../own.svelte";
  import { clamp, onLife, TAU, tween } from "../tools";
  let { life, start, art, active }: LifeProps = $props();
  let w = $state(0);
  let h = $state(0);
  const size = $derived(Math.min(w * 0.98, h * 0.48, 420));
  const per = $derived(Math.max(1, start));
  let v = $state(0); // the life drawn, on its way to the real one
  let rings = $state(1);
  $effect(() => {
    const to = Math.max(0, life), need = Math.max(1, Math.ceil(to / per - 0.0005));
    let a = -1, b = 1;
    const run = tween(v ? 320 : 900, (k) => {
      if (a < 0) ((a = v), (b = rings));
      v = a + (to - a) * k;
      rings = b + (need - b) * k;
    });
    return () => run.stop();
  });
  let canvas: HTMLCanvasElement | undefined = $state();
  let picture = $state(1);
  $effect(() => {
    const x = canvas?.getContext("2d");
    if (!x || !canvas || size <= 0) return;
    const px = Math.min(3, density()), W = Math.round(size * px);
    if (canvas.width !== W) canvas.width = canvas.height = W;
    x.setTransform(W / 200, 0, 0, W / 200, W / 2, W / 2);
    x.clearRect(-100, -100, 200, 200);
    const need = Math.max(1, Math.ceil(life / per - 0.0005)), M = Math.min(6, Math.max(1, Math.ceil(rings - 0.02))), thick = rings <= 1 ? 20 : Math.min(16, Math.max(7.4, 36 / rings + 1.5));
    let edge = 90;
    for (let r = M; r >= 1; r--) {
      const wide = thick * clamp(rings - r + 1, 0, 1), lap = r - 1 + Math.max(0, need - 6), outer = r === M;
      if (wide >= 3)
        for (let k = 0; k < 40; k++) {
          const a = (k / 40) * TAU, lit = (lap + k / 40) * per < v - 0.02, y0 = edge - Math.max(1, (wide - 3.2) * (lit || !outer ? 1 : 0.5));
          x.strokeStyle = lit ? (life <= per / 4 ? "#ff5c6c" : outer ? "#fff" : "#ffffffa6") : "#ffffff40";
          x.lineWidth = lit ? 3 : 1.3;
          x.beginPath();
          x.moveTo(Math.sin(a) * y0, -Math.cos(a) * y0);
          x.lineTo(Math.sin(a) * edge, -Math.cos(a) * edge);
          x.stroke();
        }
      edge -= wide;
    }
    picture = clamp((edge - 6) / 100, 0.36, 0.62);
    const a = (v / per) * TAU;
    x.fillStyle = "#fff";
    x.beginPath();
    x.arc(Math.sin(a) * 90, -Math.cos(a) * 90, 6, 0, TAU);
    x.fill();
  });
</script>

<div class="lifeart" use:onLife={{ r: size / 2, life, em: 0.95, max: 64 }} bind:clientWidth={w} bind:clientHeight={h}>
  {#if size > 0}
    <span style:width="{size}px" style:height="{size}px">
      {#if art}<img src={cardImage(art, "art_crop")} alt="" style:width="{picture * 100}%" style:height="{picture * 100}%" />{/if}
      <canvas bind:this={canvas}></canvas>
      {#if active}<svg viewBox="-100 -100 200 200" fill="none"><circle r="98" stroke="#ff4a5c" stroke-width="2.6" pathLength="100" stroke-dasharray="80 20" /></svg>{/if}
    </span>
  {/if}
</div>

<style>
  span {
    position: absolute;
    left: 50%;
    top: var(--y, 50%);
    transform: translate(-50%, -50%);
    display: grid;
    place-items: center;
  }
  span > * {
    grid-area: 1 / 1;
  }
  img {
    border-radius: 50%;
    object-fit: cover;
    filter: brightness(0.45);
  }
  canvas,
  svg {
    width: 100%;
    height: 100%;
  }
  svg {
    animation: sweep 0.9s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes sweep {
    from {
      rotate: -540deg;
    }
  }
  :global(html.still) svg {
    animation: none;
  }
  @media (prefers-reduced-motion: reduce) {
    svg {
      animation: none;
    }
  }
  :global(.layer[data-own="orbit"] .panel > :is(.art, .shade)) {
    display: none;
  }
  :global(.layer[data-own="orbit"] .panel.panel) {
    background: #0b0a0b;
    border: 1px solid #ffffff1f;
    box-shadow: none;
  }
  :global(.layer[data-own="orbit"] .panel .life) {
    font-size: var(--fs, 44px);
    text-shadow: 0 0 10px #000;
    letter-spacing: -0.03em;
    padding: 0;
  }
  :global(.layer[data-own="orbit"] .panel .half) {
    color: #fff;
  }
  :global(.layer[data-own="orbit"] .panel .life::before),
  :global(.layer[data-own="orbit"] .panel .life::after),
  :global(.layer[data-own="orbit"] .panel::before) {
    display: none !important;
  }
</style>
