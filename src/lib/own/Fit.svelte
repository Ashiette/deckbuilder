<script lang="ts">
  // One line of text as wide as the room it has, up to a size; too long a name ends in "…" at the smallest.
  // `share`: the letters are drawn in outline and filled only that far (Construct), and arrive cut into strips that
  // slide into line from both sides.
  import { onMount, tick, untrack } from "svelte";
  import { stillMotion } from "$lib/prefs.svelte";
  import { animate } from "./tools";

  let { text, font, max, min = 22, lift = 0, share, once = "", dir = 1 }: { text: string; font: string; max: number; min?: number; /** Room above and below the letters, in em. */ lift?: number; share?: number; /** Changes when the letters should arrive again. */ once?: string; /** The side the strips come from first. */ dir?: number } = $props();
  let room = $state(0);
  let natural = $state(0);
  let ruler: HTMLElement | undefined = $state();
  let ready = $state(0);
  onMount(() => void document.fonts.load(`100px ${font}`).then(() => ready++));
  const size = $derived(natural ? Math.max(min, Math.min(max, (room / natural) * 100 * 0.985)) : max);
  let line: HTMLElement | undefined = $state();
  $effect(() => {
    if (!once || !line || !ready || getComputedStyle(line).visibility === "hidden") return;
    // Letters cut into strips that slide into line, or standing up from under it.
    if (share === undefined) animate(line, [{ transform: "translateY(105%)" }, {}], { duration: 520, easing: "cubic-bezier(.1,.8,.1,1)" });
    else untrack(() => strips(waiting ?? 0));
    waiting = null;
  });
  let fitEl: HTMLElement | undefined = $state();
  // The sheet draws itself again (construct/draw.ts).
  $effect(() => {
    const e = fitEl, on = (x: Event) => strips((x as CustomEvent<number>).detail);
    e?.addEventListener("strips", on);
    return () => e?.removeEventListener("strips", on);
  });
  let cutting: HTMLElement[] = [];
  /** Asked for before the font was there: the strips come with it. */
  let waiting: number | null = null;
  async function strips(delay: number) {
    if (!ready) return void (waiting = delay);
    if (!line || !ruler || !fitEl || stillMotion() || !line.offsetWidth) return;
    // Cut at the size of this name: the one kept is still the last name's until the page is laid out again.
    natural = ruler.offsetWidth;
    room = fitEl.clientWidth;
    await tick();
    if (!line) return;
    const real = line, n = 5;
    cutting.forEach((e) => e.remove());
    const mine = (cutting = Array.from({ length: n }, (_, i) => {
      const s = real.cloneNode(true) as HTMLElement;
      s.setAttribute("aria-hidden", "true");
      s.style.cssText += `;visibility:inherit;position:absolute;left:0;top:${real.offsetTop}px;clip-path:inset(${i * (100 / n) - 0.4}% -10% ${100 - (i + 1) * (100 / n) - 0.4}% -10%)`;
      return s;
    }));
    real.style.visibility = "hidden";
    real.after(...mine);
    const run = mine.map((s, i) => {
      const side = i % 2 ? 1 : -1;
      return s.animate([{ transform: `translateX(${side * dir * (130 + i * 24)}%) skewX(${-side * dir * 24}deg)` }, { offset: 0.8, transform: `skewX(${-side * dir * 14}deg)` }, { transform: "none" }], { duration: 480 + i * 30, delay: delay + i * 24, easing: "cubic-bezier(.75,0,.1,1)", fill: "backwards" }).finished;
    });
    const end = () => {
      mine.forEach((e) => e.remove());
      if (cutting === mine) ((cutting = []), (real.style.visibility = ""));
    };
    Promise.all(run).then(end, end);
  }
</script>

<span class="fit" data-fit={share === undefined ? undefined : ""} bind:this={fitEl} bind:clientWidth={room} style:font-family={font} style:height="{size * (1 - lift)}px">
  {#key ready}<span class="ruler" bind:this={ruler} bind:clientWidth={natural} aria-hidden="true">{text}</span>{/key}
  <span class="line" class:hollow={share !== undefined} bind:this={line} style:font-size="{size}px">
    {text}{#if share !== undefined}<span class="ink" aria-hidden="true" style:clip-path="inset(-10% {100 - 100 * Math.max(0, Math.min(1, share))}% -10% -2%)">{text}</span>{/if}
  </span>
</span>

<style>
  .fit {
    position: relative;
    display: flex;
    align-items: center;
    width: 100%;
    overflow: hidden;
    text-transform: uppercase;
    font-weight: 400;
    white-space: nowrap;
  }
  .ruler {
    position: absolute;
    visibility: hidden;
    font-size: 100px;
  }
  .line {
    position: relative;
    display: block;
    max-width: 100%;
    line-height: 1;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .hollow {
    color: transparent;
    -webkit-text-stroke: 1.3px var(--text);
  }
  .ink {
    position: absolute;
    left: 0;
    top: 0;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--text);
    -webkit-text-stroke: 0;
    transition: clip-path 0.7s cubic-bezier(0.75, 0, 0.1, 1);
  }
</style>
