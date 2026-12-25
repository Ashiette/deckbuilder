<script lang="ts">
  // Digits on drums: they roll from one number to the next.
  let { value }: { value: number } = $props();
  const digits = $derived(String(Math.abs(value)).split("").map(Number));
</script>

<span class="drums" role="img" aria-label={String(value)}>{#if value < 0}<span>−</span>{/if}{#each digits as d, i (digits.length - i)}<span class="drum" aria-hidden="true"><span style:transform="translateY({-d * 10}%)">{#each { length: 10 } as _, n (n)}<b>{n}</b>{/each}</span></span>{/each}</span>

<style>
  .drums {
    display: inline-flex;
    align-items: center;
    height: 1em;
  }
  .drum {
    display: block;
    height: 0.86em;
    width: 0.41em;
    overflow: hidden;
  }
  .drum > span {
    display: block;
    transition: transform 0.45s cubic-bezier(0.1, 0.8, 0.1, 1);
  }
  b {
    display: block;
    height: 0.86em;
    font-weight: 400;
    line-height: 0.96em;
    text-align: center;
  }
  @media (prefers-reduced-motion: reduce) {
    .drum > span {
      transition: none;
    }
  }
  :global(html.still) .drum > span {
    transition: none;
  }
</style>
