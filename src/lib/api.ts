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
