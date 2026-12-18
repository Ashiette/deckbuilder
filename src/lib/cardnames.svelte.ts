// Card names in French (Warren's choice: the cards in French when the interface is). Display only:
// the English name stays what the app works with (EDHREC, Cardmarket, decklists, search keys…).
// The names come from Scryfall's French printings, asked by the Rust side (french.rs) for cards not
// known yet: at startup, when the app comes back to the front, and after an import.
import { invoke } from "@tauri-apps/api/core";
import { lang } from "$lib/i18n";
import { setShownName } from "$lib/grouping";
import type { CardDetail, Face } from "$lib/api";

const names = $state<{ byOracle: Record<string, string>; byName: Record<string, string> }>({ byOracle: {}, byName: {} });

/** The name to show: French when known (by oracle id, else by English name), else the English one. */
export function cn(name: string, oracleId?: string | null): string {
  if (lang !== "fr") return name;
  return (oracleId && names.byOracle[oracleId]) || names.byName[name] || frontFace(name) || name;
}

/** "Delver of Secrets // Insectile Aberration" known only as a whole, or a front face alone. */
function frontFace(name: string): string | null {
  const front = name.split(" // ")[0];
  return front !== name ? (names.byName[front] ?? null) : null;
}

async function load() {
  const list = await invoke<[string, string, string][]>("french_names");
  const byOracle: Record<string, string> = {};
  const byName: Record<string, string> = {};
  for (const [oracle, en, fr] of list) {
    byOracle[oracle] = fr;
    byName[en] = fr;
    // Double-faced cards: each face's English name finds the French front face too.
    if (en.includes(" // ")) byName[en.split(" // ")[0]] = fr.split(" // ")[0];
  }
  names.byOracle = byOracle;
  names.byName = byName;
  setShownName((e) => cn(e.name, e.oracle_id));
}

/** Settings › Data: whether the French names are being asked for right now. */
export const frenchWork = $state({ running: false, error: "" });

/** Asks Scryfall for the French of cards not known yet, 60 cards a call, showing the new names
 *  after each call (a failure halfway keeps what came). */
export async function refreshFrench() {
  if (lang !== "fr" || frenchWork.running) return;
  frenchWork.running = true;
  frenchWork.error = "";
  try {
    for (let left = 1, guard = 0; left > 0 && guard < 500; guard++) {
      left = await invoke<number>("french_refresh");
      await load();
    }
  } catch (e) {
    // Offline or Scryfall busy: the English names stay until the next try.
    frenchWork.error = String(e);
  } finally {
    frenchWork.running = false;
  }
}

/** A list of card names from the Rust side ("Sol Ring", "Sol Ring ×2", "Sol Ring: 2 listed…",
 *  "A + B" for a combo), each name shown in French. */
export function cnText(s: string): string {
  if (lang !== "fr") return s;
  if (s.includes(" + ")) return s.split(" + ").map(cnText).join(" + ");
  const m = /^(.*?)( ×\d+| ?: .*)?$/.exec(s);
  return m ? cn(m[1]) + (m[2] ?? "") : cn(s);
}

/** The flavour text to show: French in French when the card's French is known (none if the French
 *  printings have none, rather than English in a French page). */
export function flavourOf(d: { flavor_text: string | null; french: { flavor_text?: string | null } | null } | null | undefined): string | null {
  if (!d) return null;
  if (lang === "fr" && d.french) return d.french.flavor_text ?? null;
  return d.flavor_text;
}

/** At startup (French only): the names known, then the missing ones in the background. */
export function startFrench() {
  if (lang !== "fr") return;
  load()
    .catch(() => {})
    .then(() => setTimeout(refreshFrench, 4000));
  document.addEventListener("visibilitychange", () => document.visibilityState === "visible" && void refreshFrench());
}

/** A card's faces (or the card itself) for its text, in French where known. */
export function textFaces(d: CardDetail): Face[] {
  const list: Face[] = d.faces.length ? d.faces : [d];
  const fr = lang === "fr" ? d.french : null;
  if (!fr) return list;
  const frFaces = d.faces.length ? fr.faces : [fr];
  return list.map((f, i) => ({
    ...f,
    name: frFaces[i]?.name ?? f.name,
    type_line: frFaces[i]?.type_line ?? f.type_line,
    oracle_text: frFaces[i]?.oracle_text ?? f.oracle_text,
  }));
}

/** The type line to show: the French one once the card's details are loaded and have it. */
export function typeLine(english: string, d?: { french: { type_line?: string | null } | null } | null): string {
  return (lang === "fr" && d?.french?.type_line) || english;
}

/** Lower case without accents, to compare what was typed with a name. */
export const foldText = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** A search typed in a list finds a card by its English or its French name, accents ignored. */
export function nameHas(name: string, oracleId: string | null | undefined, typed: string): boolean {
  const q = foldText(typed.trim());
  return foldText(name).includes(q) || (lang === "fr" && foldText(cn(name, oracleId)).includes(q));
}
