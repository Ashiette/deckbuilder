<script lang="ts">
  // Around one tab's screen in +page.svelte: tells the screens inside whether their tab is showing.
  import type { Snippet } from "svelte";
  import { provideTabActive } from "$lib/tabs";

  let { active, children }: { active: boolean; children: Snippet } = $props();
  provideTabActive(() => active);
</script>

{@render children()}
