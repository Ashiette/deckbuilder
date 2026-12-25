<script lang="ts">
  let { lines }: { lines: [label: string, value: string | number, kind?: string][] } = $props();
</script>

<span class="spec">{#each lines as [k, v, c] (k)}<span>{k}</span><b class={c}>{v}</b>{/each}</span>

<style>
  .spec {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 1px 10px;
    font-size: 13px;
    line-height: 18px;
    text-align: left;
  }
  span span {
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  b {
    text-align: right;
    font-weight: 600;
  }
</style>
