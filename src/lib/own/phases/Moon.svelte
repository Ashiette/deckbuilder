<script lang="ts">
  // The moon: lit from the left as far as `share`, then dissolving into dots. In it, a picture or a colour.
  import { cardImage } from "$lib/api";
  import { density } from "$lib/size.svelte";
  import { theme } from "$lib/theme.svelte";
  import { clamp, TAU } from "../tools";

  let { size, share, art = null, fill = null, back = false, dots, shade = 0.42 }: { size: number; share: number; /** Two for partners: a half each. */ art?: string | string[] | null; /** A colour, or "moon": the design's light. */ fill?: string | null; /** Seen from behind: the picture turned over. */ back?: boolean; dots?: number; shade?: number } = $props();
  let canvas: HTMLCanvasElement | undefined = $state();
  let imgs = $state.raw<HTMLImageElement[]>([]);
  const ids = $derived([art ?? []].flat().slice(0, 2).join("|"));
  $effect(() => {
    if (!ids) return void (imgs = []);
    let on = true;
    const all = ids.split("|").map((id) => {
      const i = new Image();
      i.onload = () => on && all.every((x) => x.complete && x.naturalWidth) && (imgs = all);
      i.src = cardImage(id, "art_crop");
      return i;
    });
    return () => (on = false);
  });
  $effect(() => {
    const x = canvas?.getContext("2d");
    if (!canvas || !x) return;
    void theme.dark;
    const s = size, R = s / 2, f = clamp(share, 0, 1), px = Math.min(3, density());
    const W = Math.round(s * px);
    if (canvas.width !== W) canvas.width = canvas.height = W;
    x.setTransform(W / s, 0, 0, W / s, 0, 0);
    x.clearRect(0, 0, s, s);
    x.beginPath();
    x.arc(R, R, R - 0.5, 0, TAU);
    x.fillStyle = theme.dark ? `hsla(${theme.palette.tint}, 44%, 10%, 0.62)` : `hsla(${theme.palette.tint}, 40%, 55%, 0.26)`;
    x.fill();
    if (f <= 0.004 || (!fill && !imgs.length)) return;
    x.save();
    x.beginPath();
    const edge = 2 * f - 1;
    for (let i = 0; i <= 60; i++) { const a = Math.PI / 2 + (Math.PI * i) / 60; x.lineTo(R + Math.cos(a) * R, R + Math.sin(a) * R); }
    for (let i = 0; i <= 60; i++) { const a = -Math.PI / 2 + (Math.PI * i) / 60; x.lineTo(R + edge * Math.cos(a) * R, R + Math.sin(a) * R); }
    x.closePath();
    if (f < 0.995) {
      const g = dots ?? Math.max(4, s / 48), band = 0.3 * R;
      for (let y = g / 2, j = 0; y < s; y += g * 0.87, j++)
        for (let u = j % 2 ? g : g / 2; u < s; u += g) {
          const v = (y - R) / R, half = Math.sqrt(Math.max(0, 1 - v * v)) * R, q = (u - R - edge * half) / band;
          if (q < 0 || q > 1 || u > R + half - 1) continue;
          const r = g * 0.54 * (1 - q);
          if (r > 0.3) (x.moveTo(u + r, y), x.arc(u, y, r, 0, TAU));
        }
    }
    x.clip();
    if (fill) ((x.fillStyle = fill === "moon" ? getComputedStyle(canvas).getPropertyValue("--fill") : fill), x.fillRect(0, 0, s, s));
    else {
      if (back) (x.translate(s, 0), x.scale(-1, 1));
      const room = s / imgs.length;
      imgs.forEach((img, i) => {
        const k = Math.max(room / img.width, s / img.height), w = room / k, h = s / k;
        x.drawImage(img, (img.width - w) / 2, (img.height - h) / 2, w, h, i * room, 0, room, s);
      });
    }
    x.restore();
    const l = x.createRadialGradient(R * 0.7, R * 0.6, R * 0.2, R, R, R);
    l.addColorStop(0, "rgba(0,0,0,0)");
    l.addColorStop(1, `hsla(232, 50%, 8%, ${shade})`);
    x.fillStyle = l;
    x.beginPath();
    x.arc(R, R, R, 0, TAU);
    x.fill();
  });
</script>

<canvas bind:this={canvas} style:width="{size}px" style:height="{size}px" aria-hidden="true"></canvas>

<style>
  canvas {
    display: block;
    border-radius: 50%;
  }
</style>
