<script lang="ts">
  // A measure with its tag.
  let { share, tag }: { share: number; tag: string } = $props();
  const f = $derived(Math.max(0, Math.min(1, share)));
</script>

<div class="bar"><i style:transform="scaleX({f})"></i><b style:left="{f * 100}%" style:transform="translateX({-f * 100}%)">{tag}</b></div>

<style>
  .bar {
    position: relative;
    height: 22px;
  }
  .bar::before {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    top: 11px;
    height: 1px;
    background: var(--line-strong);
  }
  i {
    position: absolute;
    left: 0;
    right: 0;
    top: 9px;
    height: 5px;
    background: var(--text);
    transform-origin: 0 50%;
    transition: transform 0.56s cubic-bezier(0.75, 0, 0.1, 1);
  }
  b {
    position: absolute;
    top: 0;
    height: 22px;
    padding: 0 9px;
    border: 1px solid var(--text);
    background: var(--bg);
    color: var(--text);
    font-size: 12px;
    font-weight: 600;
    line-height: 20px;
    white-space: nowrap;
    transition: left 0.56s cubic-bezier(0.75, 0, 0.1, 1), transform 0.56s cubic-bezier(0.75, 0, 0.1, 1);
  }
</style>
