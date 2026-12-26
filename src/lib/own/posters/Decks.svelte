<script lang="ts">
  // Names in very large letters; the picture behind is the deck's under the finger, or in the middle while the
  // list scrolls. Letting go opens it.
  import { onMount } from "svelte";
  import { cardImage } from "$lib/api";
  import Hex from "$lib/Hex.svelte";
  import { press } from "$lib/press";
  import { screen } from "$lib/size.svelte";
  import { scrollBox, tabActive } from "$lib/tabs";
  import { showCommander } from "$lib/theme.svelte";
  import type { DecksProps } from "../own.svelte";
  import Art from "../Art.svelte";
  import Fit from "../Fit.svelte";
  import { animate, artOf, entrance, need, recordText } from "../tools";

  let { decks, open, hold, named }: DecksProps = $props();
  const active = tabActive();
  let at = $state(0);
  /** Many decks: smaller names, more of them at once. */
  const many = $derived(decks.length > 12);
  const deck = $derived(decks[Math.min(at, decks.length - 1)]);
  let list: HTMLElement | undefined = $state();
  let img: HTMLElement | undefined = $state();
  $effect(() => {
    void deck?.id;
    animate(img, [{ clipPath: "inset(0 0 0 100%)", transform: "translateX(40px)" }, { clipPath: "inset(0)" }], { duration: 420 });
  });
  $effect(() => {
    if (!active() || !deck) return;
    showCommander(artOf(deck), deck.accent);
    return () => showCommander(null);
  });
  const under = (y: number) => [...(list?.children ?? [])].findIndex((e) => e.getBoundingClientRect().bottom > y);
  onMount(() => {
    const box = scrollBox(list), target: EventTarget = box === document.documentElement ? window : box;
    let raf = 0;
    const on = () => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() => {
        const i = under(window.innerHeight * 0.45);
        if (i >= 0) at = i;
      });
    };
    target.addEventListener("scroll", on, { passive: true });
    return () => (cancelAnimationFrame(raf), target.removeEventListener("scroll", on));
  });
  const slide = (e: PointerEvent) => {
    const i = under(e.clientY);
    if (i >= 0) at = i;
  };
  const arrive = () => [...(list?.children ?? [])].slice(0, 9).forEach((e, i) => animate(e, [{ opacity: 0, transform: "translateY(60%)" }, {}], { duration: 520, delay: i * 45, easing: "cubic-bezier(.1,.8,.1,1)" }));
</script>

<div class="own" use:entrance={arrive}>
  <div class="behind" aria-hidden="true"><div>{#if deck}<Art of={deck.commanders} bind:el={img} />{/if}</div></div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="names" class:many bind:this={list} onpointerdown={slide} onpointermove={(e) => e.pointerType !== "mouse" && slide(e)}>
    {#each decks as d, i (d.id)}
      {@const n = need(d)}
      <button class:on={i === at} onpointerenter={(e) => e.pointerType === "mouse" && (at = i)} use:press={() => hold(d)} onclick={() => open(d.id)}>
        <span class="nm" style:view-transition-name={named === d.id ? "deck-name" : undefined}><Fit text={d.name} font={"'Bebas Neue'"} max={screen.wide ? (many ? 84 : 116) : many ? 54 : 78} min={many ? 28 : 34} lift={0.14} /></span>
        <small>{recordText(d.record)} <b class={n.kind}>{n.text}</b></small>
        <span class="hex"><Hex n={d.bracket} size={32} /></span>
      </button>
    {/each}
  </div>
</div>

<style>
  .own {
    position: relative;
  }
  .behind {
    position: sticky;
    top: 0;
    height: 0;
  }
  .behind div {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: 74vh;
    -webkit-mask: linear-gradient(transparent, #000 12%, #000 80%, transparent);
    mask: linear-gradient(transparent, #000 12%, #000 80%, transparent);
  }
  .behind div::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, var(--bg) 14%, color-mix(in srgb, var(--bg) 82%, transparent) 62%, color-mix(in srgb, var(--bg) 40%, transparent));
  }
  .behind :global(:is(img, art-pair)) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .names {
    position: relative;
  }
  /* Tablet and PC: the names on the left, the picture clear on the right; pointing at a name brings its picture. */
  :global(.wide) .behind div {
    left: 47%;
    height: calc(100dvh - var(--top-h, 0px) - 90px);
    -webkit-mask: linear-gradient(90deg, transparent, #000 30%);
    mask: linear-gradient(90deg, transparent, #000 30%);
  }
  :global(.wide) .behind div::after {
    background: linear-gradient(90deg, var(--bg), transparent 50%);
  }
  :global(.wide) .names {
    width: 46%;
  }
  :global(.wide) .names button {
    height: 138px;
  }
  button {
    position: relative;
    display: block;
    width: 100%;
    height: 98px;
    padding: 0 66px 0 20px !important;
    text-align: left;
  }
  .names.many button {
    height: 76px;
  }
  :global(.wide) .names.many button {
    height: 104px;
  }
  .many .hex {
    top: 14px;
  }
  .nm {
    display: block;
    transition: transform 0.35s cubic-bezier(0.1, 0.8, 0.1, 1), color 0.2s;
  }
  .on .nm {
    color: var(--a1);
    transform: translateX(8px);
  }
  small {
    font-size: 14px;
    color: var(--text);
  }
  small b {
    margin-left: 8px;
  }
  .hex {
    position: absolute;
    right: 18px;
    top: 24px;
  }
</style>
