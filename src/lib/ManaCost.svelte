<script lang="ts">
  // Shows a mana cost such as "{2}{R}{R}" or "{2}{R} // {1}{U}" with the Mana font's symbols.
  import { symbolClass } from "$lib/mana";
  let { cost }: { cost: string | null } = $props();

  const parts = $derived(
    (cost ?? "").split(" // ").map((face) =>
      [...face.matchAll(/\{([^}]+)\}/g)].map((m) => symbolClass(m[1])),
    ),
  );
</script>

<span class="cost">
  {#each parts as face, i}
    {#if i > 0}<span class="sep">//</span>{/if}
    {#each face as s}<i class="ms ms-{s} ms-cost ms-shadow"></i>{/each}
  {/each}
</span>

<style>
  .cost {
    display: inline-flex;
    gap: 1px;
    align-items: center;
    white-space: nowrap;
  }
  .sep {
    margin: 0 0.2rem;
    color: var(--muted);
  }
  i {
    font-size: 0.85em;
  }
</style>
