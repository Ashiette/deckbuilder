<script lang="ts">
  // One panel per deck, with its table of figures. Tapped, it inverts, then opens.
  import Pips from "$lib/Pips.svelte";
  import { t } from "$lib/i18n";
  import { readiness } from "$lib/moon";
  import { press } from "$lib/press";
  import { stillMotion } from "$lib/prefs.svelte";
  import type { DecksProps } from "../own.svelte";
  import Fit from "../Fit.svelte";
  import { animate, entrance, recordText } from "../tools";
  import Bar from "./Bar.svelte";
  import { draw } from "./draw";
  import Spec from "./Spec.svelte";

  let { decks, open, hold }: DecksProps = $props();
  let going = $state<number | null>(null);
  let box: HTMLElement | undefined = $state();
  function pick(id: number) {
    if (going !== null) return;
    going = id;
    setTimeout(() => (open(id), setTimeout(() => (going = null), 700)), stillMotion() ? 0 : 240);
  }
  const arrive = () => {
    draw(box);
    [...(box?.children ?? [])].slice(0, 8).forEach((e, i) => animate(e, [{ transform: "translateX(-24px) skewX(-12deg)", opacity: 0 }, {}], { duration: 420, delay: 40 + i * 50, easing: "cubic-bezier(.75,0,.1,1)" }));
  };
</script>

<div class="own" bind:this={box} use:entrance={arrive}>
  {#each decks as d (d.id)}
    {@const share = Math.max(0, readiness(d))}
    <button class:sel={going === d.id} use:press={() => hold(d)} onclick={() => pick(d.id)}>
      <span class="pn">
        <span class="left"><small>{recordText(d.record)}</small><span class="nm"><Fit text={d.name} font={"'Gasoek One'"} max={44} min={19} {share} /></span><Pips identity={d.color_identity} /></span>
        <span class="right"><Spec lines={[[t.own.here, Math.round(share * 100)], [t.own.missing, d.missing, d.missing ? "miss" : ""], d.other_deck ? [t.own.inDecks, d.other_deck, "other"] : [t.own.inBoxes, d.in_box, d.in_box ? "box" : ""], [t.own.bracket, d.bracket]]} /></span>
      </span>
      <span class="measure"><Bar {share} tag={d.planned ? t.recon.planned : `${Math.round(share * 100)} %`} /></span>
      <i class="nd" style="left:0;top:0"></i><i class="nd" style="left:100%;top:0"></i><i class="nd" style="left:63%;top:0"></i>
    </button>
  {/each}
</div>

<style>
  .own {
    padding: 8px 24px 0;
  }
  :global(.wide) .own {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
    gap: 8px 24px;
    padding: 8px 4px 0;
  }
  button {
    position: relative;
    display: block;
    width: 100%;
    margin-bottom: 14px;
    text-align: left;
  }
  .pn {
    display: grid;
    grid-template-columns: 63% 37%;
    height: 104px;
    background: var(--glass);
    clip-path: polygon(0 0, 100% 0, 100% calc(100% - 16px), calc(100% - 16px) 100%, 0 100%);
    transition: background 0.25s;
  }
  .left {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    padding: 9px 10px 17px 14px;
    min-width: 0;
    border-right: 1px solid var(--line-strong);
  }
  .nm {
    display: block;
  }
  small {
    font-size: 13px;
    color: var(--muted);
  }
  .right {
    padding: 7px 12px;
  }
  .measure {
    display: block;
    margin-top: -11px;
  }
  .nd {
    position: absolute;
    width: 7px;
    height: 7px;
    margin: -3px;
    background: var(--text);
  }
  .sel .pn {
    background: var(--fill);
  }
  .sel {
    --text: var(--on-accent);
    --muted: var(--on-accent);
    color: var(--on-accent) !important;
  }
  .sel :global(:is(.miss, .box, .other)) {
    color: inherit;
  }
</style>
