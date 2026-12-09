// Typed wrappers around the Rust commands, and the card image helper.
import { invoke, convertFileSrc } from "@tauri-apps/api/core";

export type AppInfo = { version: string; sync_enabled: boolean; platform: string };

export type PrintingSummary = {
  scryfall_id: string;
  name: string;
  set_code: string;
  collector_number: string;
  rarity: string;
  mana_cost: string | null;
  type_line: string;
  colors: string;
  has_back: boolean;
  price_eur: number | null;
};

export type LookupResult = { found: PrintingSummary[]; not_found: string[]; missing_images: number };
export type LibraryStats = { cards: number; printings: number; image_files: number; image_megabytes: number };
export type RefreshResult = { checked: number; updated: number; not_found: number };

export const appInfo = () => invoke<AppInfo>("app_info");
export const lookupCards = (lines: string[]) => invoke<LookupResult>("lookup_cards", { lines });
export const libraryStats = () => invoke<LibraryStats>("library_stats");
export const refreshCardData = (maxAgeDays: number) =>
  invoke<RefreshResult>("refresh_card_data", { maxAgeDays });

export type ImageSize = "small" | "normal" | "large" | "png" | "art_crop";

/** URL of a cached card image; the Rust side downloads it from Scryfall the first time. */
export function cardImage(scryfallId: string, size: ImageSize = "small", back = false): string {
  return convertFileSrc(`${size}/${scryfallId}${back ? "/back" : ""}`, "img");
}

// ---------- Import (phase 3) ----------

export type LocationSummary = {
  id: number;
  name: string;
  kind: "box" | "deck";
  cards: number;
  entries: number;
  proxies: number;
  commanders: string[];
};

export type DiffLine = {
  name: string;
  set_code: string;
  collector_number: string;
  finish: string;
  before: number;
  after: number;
};

export type BoxPreview = {
  name: string;
  exists: boolean;
  total_cards: number;
  rows: number;
  diff: { added: DiffLine[]; removed: DiffLine[]; changed: DiffLine[] };
  unknown: string[];
  errors: string[];
};

export type DeckPreview = {
  name: string;
  exists: boolean;
  total_cards: number;
  commanders: string[];
  unmatched: string[];
  errors: string[];
};

export type Holding = "real" | "proxy" | "absent";
export type DeckHolding = { deck_id: number; deck_name: string; real: number; proxies: number };
export type SharedCard = {
  oracle_id: string;
  name: string;
  scryfall_id: string;
  in_boxes: number;
  decks: DeckHolding[];
};

export const listLocations = () => invoke<LocationSummary[]>("list_locations");
export const deleteLocation = (id: number) => invoke<LocationSummary[]>("delete_location", { id });
export const previewBoxImport = (name: string, text: string) =>
  invoke<BoxPreview>("preview_box_import", { name, text });
export const applyBoxImport = (name: string, text: string) =>
  invoke<LocationSummary[]>("apply_box_import", { name, text });
export const previewDeckImport = (name: string, text: string) =>
  invoke<DeckPreview>("preview_deck_import", { name, text });
export const applyDeckImport = (name: string, text: string) =>
  invoke<LocationSummary[]>("apply_deck_import", { name, text });
export const sharedCards = () => invoke<SharedCard[]>("shared_cards");
export const resolveSharedCard = (oracleId: string, decisions: { deck_id: number; holding: Holding }[]) =>
  invoke<void>("resolve_shared_card", { oracleId, decisions });

/** "Red.csv" -> "Red" */
export function nameFromFile(file: string): string {
  const base = file.split(/[\\/]/).pop() ?? file;
  const dot = base.lastIndexOf(".");
  return (dot > 0 ? base.slice(0, dot) : base).trim();
}
