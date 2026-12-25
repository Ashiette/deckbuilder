<script lang="ts">
  // A card's rules text: one paragraph per line, mana symbols as icons, reminder text (in parentheses)
  // in italics.
  import { symbolClass } from "$lib/mana";

  let { text }: { text: string | null } = $props();

  type Piece = { t?: string; s?: string; i: boolean };
  function pieces(line: string): Piece[] {
    const out: Piece[] = [];
    let depth = 0;
    for (const p of line.split(/(\{[^}]+\}|\(|\))/)) {
      if (!p) continue;
      if (p === "(") depth++;
      if (/^\{[^}]+\}$/.test(p)) out.push({ s: symbolClass(p), i: depth > 0 });
      else out.push({ t: p, i: depth > 0 });
      if (p === ")") depth = Math.max(0, depth - 1);
    }
    return out;
  }
  const lines = $derived((text ?? "").split("\n").filter((l) => l.trim()));
</script>

{#each lines as line, li (li)}
  <p class="oracle">{#each pieces(line) as p, k (k)}{#if p.s}<i class="ms ms-{p.s} ms-cost"></i>{:else if p.i}<em>{p.t}</em>{:else}{p.t}{/if}{/each}</p>
{/each}

<style>
  p {
    margin: 8px 0;
    font-size: 15px;
    line-height: 1.45;
  }
  em {
    color: var(--muted);
  }
  .ms {
    font-size: 0.85em;
    margin: 0 1px;
  }
</style>
