<script lang="ts">
  // One line of text as wide as the room it has, up to a size; too long a name ends in "…" at the smallest.
  // `share` below 1: the letters are drawn in outline and filled only that far (Construct).
  import { onMount } from "svelte";
  import { animate } from "./tools";

  let { text, font, max, min = 22, lift = 0, share, once = "" }: { text: string; font: string; max: number; min?: number; /** Room above and below the letters, in em. */ lift?: number; share?: number; /** Changes when the letters should arrive again. */ once?: string } = $props();
  let room = $state(0);
  let natural = $state(0);
  let ready = $state(0);
  onMount(() => void document.fonts.load(`100px ${font}`).then(() => ready++));
  const size = $derived(natural ? Math.max(min, Math.min(max, (room / natural) * 100 * 0.985)) : max);
  let line: HTMLElement | undefined = $state();
  $effect(() => {
    if (!once || !line) return;
    // Letters cut into strips that slide into line, or standing up from under it.
    if (share === undefined) animate(line, [{ transform: "translateY(105%)" }, {}], { duration: 520, easing: "cubic-bezier(.1,.8,.1,1)" });
    else animate(line, [{ clipPath: "inset(-10% 100% -10% 0)", transform: "translateX(-26px) skewX(-18deg)" }, { clipPath: "inset(-10% 0 -10% 0)" }], { duration: 560, easing: "cubic-bezier(.75,0,.1,1)" });
  });
</script>

<span class="fit" bind:clientWidth={room} style:font-family={font} style:height="{size * (1 - lift)}px">
  {#key ready}<span class="ruler" bind:clientWidth={natural} aria-hidden="true">{text}</span>{/key}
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
