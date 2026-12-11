<script lang="ts">
  // A colour identity as mana symbols (mana-font); colourless when empty.
  let { identity, size = 14 }: { identity: string; size?: number } = $props();
  const list = $derived(identity ? identity.toLowerCase().split("") : ["c"]);
</script>

<span class="pips" style:font-size="{size}px">
  {#each list as p, i (i)}<i class="ms ms-{p} ms-cost ms-shadow"></i>{/each}
</span>

<style>
  .pips {
    display: inline-flex;
    gap: 2px;
    vertical-align: middle;
  }
</style>
