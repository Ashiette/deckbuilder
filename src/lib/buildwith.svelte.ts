// "Build a deck" on a card that can lead one (Collection's card pane and card details): the Build tab
// opens and starts a deck with that card as commander (+page.svelte switches tab, BuildView starts it).
export const buildWith = $state<{ oracle: string | null }>({ oracle: null });
export const buildDeckWith = (oracleId: string) => void (buildWith.oracle = oracleId);
