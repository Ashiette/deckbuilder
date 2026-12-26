<script lang="ts">
  // The card types of the list showing (`.blist.on`), as pills: a tap jumps to a type, and the pill lit
  // follows the one on screen. Build tab and a deck's build screen.
  import Arrows from "$lib/own/Arrows.svelte";
  import { t } from "$lib/i18n";
  import { scrollBox } from "$lib/tabs";
  import { stillMotion } from "$lib/prefs.svelte";
  const tb = t.build;

  let {
    types,
    root,
    bar,
  }: {
    types: string[];
    /** The screen holding the lists. */
    root: HTMLElement | undefined;
    /** The part that stays at the top while the list scrolls (this bar is in it). */
    bar: HTMLElement | undefined;
  } = $props();

  let current = $state("");
  let nav: HTMLElement | undefined = $state();
  const heading = (t: string) =>
    [...(root?.querySelectorAll<HTMLElement>(".blist.on [data-section]") ?? [])].find((h) => h.dataset.section === t);
  // While a jump scrolls, the pill chosen stays lit and the bar is left alone: scrolling the bar with
  // scrollIntoView mid-jump also scrolled the page and, in Android's WebView, stopped the jump on the
  // next section (always the second pill).
  let jumping: ReturnType<typeof setTimeout> | undefined;
  function jump(t: string) {
    const h = heading(t);
    if (!h || !bar || !root) return;
    const box = scrollBox(root);
    // Where the bar's bottom will be once it sticks (before the first scroll it sits lower down).
    const boxTop = box === document.scrollingElement ? 0 : box.getBoundingClientRect().top;
    const stuck = Math.min(bar.getBoundingClientRect().bottom, boxTop + (parseFloat(getComputedStyle(bar).top) || 0) + bar.offsetHeight);
    const top = h.getBoundingClientRect().top + box.scrollTop - stuck - 6;
    current = t;
    centerPill(t);
    clearTimeout(jumping);
    const target = box === document.scrollingElement ? window : box;
    const done = () => (clearTimeout(jumping), (jumping = undefined), target.removeEventListener("scrollend", done));
    target.addEventListener("scrollend", done);
    jumping = setTimeout(done, 1200);
    box.scrollTo({ top, behavior: stillMotion() ? "auto" : "smooth" });
  }
  // Scrolls only the bar of pills (never the page) so the lit pill is in its middle.
  function centerPill(t: string) {
    const b = nav?.querySelector<HTMLElement>(`[data-type="${CSS.escape(t)}"]`);
    if (!nav || !b) return;
    const left = nav.scrollLeft + b.getBoundingClientRect().left - nav.getBoundingClientRect().left - (nav.clientWidth - b.offsetWidth) / 2;
    nav.scrollTo({ left, behavior: stillMotion() ? "auto" : "smooth" });
  }
  $effect(() => {
    if (!root) return;
    const box = scrollBox(root);
    const target = box === document.scrollingElement ? window : box;
    target.addEventListener("scroll", follow, { passive: true });
    return () => target.removeEventListener("scroll", follow);
  });
  function follow() {
    if (!bar || jumping) return;
    const line = bar.getBoundingClientRect().bottom + 20;
    let on = types[0] ?? "";
    for (const t of types) if ((heading(t)?.getBoundingClientRect().top ?? Infinity) < line) on = t;
    if (on !== current) {
      current = on;
      centerPill(on);
    }
  }
</script>

{#if types.length > 1}
  <div class="strip">
  <nav aria-label={tb.cardTypes} bind:this={nav}>
    {#each types as ty (ty)}
      <button class="pill" class:soft={current === ty} data-type={ty} onclick={() => jump(ty)}>{tb.sections[ty] ?? ty}</button>
    {/each}
  </nav>
  <Arrows el={nav} />
  </div>
{/if}

<style>
  .strip {
    position: relative;
    min-width: 0;
  }
  nav {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .pill {
    flex: none;
    cursor: pointer;
  }
</style>
