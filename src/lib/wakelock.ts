// Keeps the screen on while a game screen is open (Play a game, the Playmat), when Settings › Play a
// game › Keep the screen on is set. Taken again when the app comes back (Android drops it when hidden).
// Use in a component: onMount(keepScreenOn), or $effect(keepScreenOn).
import { prefs } from "$lib/prefs.svelte";

type Lock = { release: () => Promise<void> };

export function keepScreenOn(): () => void {
  if (!prefs.keepAwake) return () => {};
  const nav = navigator as Navigator & { wakeLock?: { request: (t: "screen") => Promise<Lock> } };
  let lock: Lock | null = null;
  const take = () => nav.wakeLock?.request("screen").then((l) => (lock = l)).catch(() => {});
  take();
  const again = () => document.visibilityState === "visible" && take();
  document.addEventListener("visibilitychange", again);
  return () => {
    document.removeEventListener("visibilitychange", again);
    lock?.release().catch(() => {});
  };
}
