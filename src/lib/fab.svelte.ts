// Material's floating button: each page says what its main action is (several open a small menu above the
// button). Only the "material" design draws it (+page.svelte); the pages keep their own buttons for the others.
import type { Component } from "svelte";

export type FabItem = { label: string; icon: Component<{ size?: number }>; run: () => void };
export type Fab = { label: string; icon: Component<{ size?: number }>; items: FabItem[] };

export const fabs = $state<Record<string, Fab | null>>({});
