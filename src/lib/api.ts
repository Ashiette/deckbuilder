// Typed wrappers around the Rust commands, and the card image helper.
import { convertFileSrc } from "@tauri-apps/api/core";
import { call } from "./call";
import { UNDOABLE, noteCommand, offerUndo } from "./undo.svelte";
import { t } from "./i18n";

/** Calls a Rust command, in order (call.ts); after an undoable one, offers "Undo". */
async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const r = await call<T>(cmd, args);
  if (UNDOABLE.has(cmd)) void offerUndo();
  noteCommand(cmd);
  return r;
}

export type AppInfo = { version: string; platform: string; ratadrabik: boolean };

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

/** The AppImage in the applications menu (Linux); null when the app does not run from one. */
export const menuEntry = () => invoke<boolean | null>("menu_entry");
export const setMenuEntry = (on: boolean) => invoke<void>("set_menu_entry", { on });
/** Linux: the web engine's page about how it draws (which chip, or the processor), in its own window. */
export const graphicsReport = () => invoke<void>("graphics_report");
export const appInfo = () => invoke<AppInfo>("app_info");
export const lookupCards = (lines: string[]) => invoke<LookupResult>("lookup_cards", { lines });
export const libraryStats = () => invoke<LibraryStats>("library_stats");
/** Settings › Data and storage. `lists_at`: seconds; null when a card list was never downloaded. */
export type StorageInfo = {
  cards: number;
  printings: number;
  image_files: number;
  image_megabytes: number;
  web_entries: number;
  web_megabytes: number;
  lists_at: number | null;
};
export const storageInfo = () => invoke<StorageInfo>("storage_info");
/** French card names: known, without French on Scryfall, still to ask. */
export const frenchStatus = () => invoke<{ french: number; none: number; waiting: number }>("french_status");
/** Empties the downloaded pictures ("images") or the EDHREC / Spellbook answers ("web"). */
export const clearCache = (what: "images" | "web") => invoke<number>("clear_cache", { what });

/** Theme colours of an art crop, as HSL hues (phase 13; computed once in Rust, then kept). */
export type Palette = { tint: number; accent: number; light: boolean };
export const artPalette = (scryfallId: string) => invoke<Palette>("art_palette", { scryfallId });
/** The main vivid colours of an art crop (up to three hues), offered in a deck's colours sheet. */
export const artColours = (scryfallId: string) => invoke<number[]>("art_colours", { scryfallId });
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
  /** Tokens, emblems and art cards in the file: left out, the collection holds no tokens. */
  tokens: string[];
};

export type DeckPreview = {
  name: string;
  /** The name the list itself gives (MTG Arena's "Name …"). */
  list_name: string | null;
  exists: boolean;
  total_cards: number;
  commanders: string[];
  lines: PreviewLine[];
  unmatched: string[];
  not_found: NotFound[];
  errors: string[];
  missing_price: number;
};
export type PreviewLine = {
  line: number;
  qty: number;
  name: string;
  oracle_id: string;
  scryfall_id: string;
  type_line: string;
  board: "commander" | "main" | "maybe";
  can_lead: boolean;
  /** Real copies in boxes, in other decks, and in the deck imported into. */
  in_boxes: number;
  in_decks: number;
  here: number;
  /** The box (or else deck) holding the card. */
  place: string | null;
  price_eur: number | null;
  /** The name as written, when Khonsu corrected it to this card. */
  corrected_from: string | null;
};
export type NotFound = { line: number; text: string; name: string };
export type LinkedDeck = { source: string; name: string; text: string; cards: number; maybe: number };
export type Owned = { in_boxes: number; in_decks: number; here: number; place: string | null };
export type DeckChange = { oracle_id: string; name: string; scryfall_id: string; qty: number; board: string; owned: Owned };
export type DeckDiff = { added: DeckChange[]; removed: DeckChange[]; unchanged: number };
export type UpdatePreview = { preview: DeckPreview; diff: DeckDiff };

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
/** `commanders`: the crowned line numbers (null = as marked in the text). */
export const previewDeckImport = (name: string, text: string, commanders: number[] | null = null) =>
  invoke<DeckPreview>("preview_deck_import", { name, text, commanders });
/** `physical`: the cards are in the deck (ManaBox list); false = a plan, only the list is recorded. */
export const applyDeckImport = (name: string, text: string, commanders: number[] | null = null, physical = true, wishMissing = false) =>
  invoke<LocationSummary[]>("apply_deck_import", { name, text, commanders, physical, wishMissing });
/** A deck from an Archidekt, Moxfield or EDHREC link, as a list to check. */
export const readDeckLink = (url: string) => invoke<LinkedDeck>("read_deck_link", { url });
/** A new version of one of your decks' lists: the check and what changes. */
export const previewDeckUpdate = (deckId: number, text: string, commanders: number[] | null = null) =>
  invoke<UpdatePreview>("preview_deck_update", { deckId, text, commanders });
/** `removed`: for each card taken out, the box its real copies go to (null: they stay in the deck). */
export const applyDeckUpdate = (deckId: number, text: string, commanders: number[] | null, removed: { oracle_id: string; to_box: number | null }[], wishMissing = false) =>
  invoke<void>("apply_deck_update", { deckId, text, commanders, removed, wishMissing });
/** True when the two printings' cards can lead a deck together (Partner, Background...). */
export const canPair = (a: string, b: string) => invoke<boolean>("can_pair", { a, b });
export const sharedCards = () => invoke<SharedCard[]>("shared_cards");
export const resolveSharedCard = (oracleId: string, decisions: { deck_id: number; holding: Holding }[]) =>
  invoke<void>("resolve_shared_card", { oracleId, decisions });

/** "Red.csv" -> "Red" */
export function nameFromFile(file: string): string {
  const base = file.split(/[\\/]/).pop() ?? file;
  const dot = base.lastIndexOf(".");
  return (dot > 0 ? base.slice(0, dot) : base).trim();
}

// ---------- Collection (phase 4) ----------

export type CollectionEntry = {
  oracle_id: string;
  name: string;
  mana_cost: string | null;
  cmc: number;
  type_line: string;
  colors: string;
  rarity: string;
  scryfall_id: string;
  qty: number;
  foil: number;
  proxies: number;
  in_decks: [string, number][];
  price_eur: number | null;
  oracle_text: string;
  /** (code, name, release date "YYYY-MM-DD" or ""). */
  sets: [string, string, string][];
  boxes: string[];
};

export type OwnedCopy = {
  copy_id: number;
  location_id: number;
  scryfall_id: string;
  set_code: string;
  set_name: string;
  collector_number: string;
  rarity: string;
  lang: string | null;
  finish: string;
  qty: number;
  is_proxy: boolean;
  location_kind: "box" | "deck";
  location_name: string;
  price_eur: number | null;
  has_back: boolean;
};

export type Face = {
  name: string;
  mana_cost: string | null;
  type_line: string | null;
  oracle_text: string | null;
  power: string | null;
  toughness: string | null;
  loyalty: string | null;
};

export type WantedBy = { deck_id: number; name: string; qty: number };

export type CardDetail = {
  oracle_id: string;
  name: string;
  mana_cost: string | null;
  type_line: string;
  oracle_text: string | null;
  power: string | null;
  toughness: string | null;
  loyalty: string | null;
  faces: Face[];
  game_changer: boolean;
  commander_legality: string | null;
  /** Colour identity, e.g. "WB" ("" = colourless). */
  color_identity: string;
  copies: OwnedCopy[];
  wanted_by: WantedBy[];
  flavor_text: string | null;
  defense: string | null;
  /** Every known printing with its Cardmarket prices (via Scryfall), cheapest first. */
  prices: PrintingPrice[];
  /** It can lead a Commander deck. */
  can_lead: boolean;
  /** French name, type line and rules text (interface in French, when Scryfall has them). */
  french: CardFrench | null;
};
export type FrenchFace = { name: string | null; type_line: string | null; oracle_text: string | null };
export type CardFrench = FrenchFace & { oracle_id: string; flavor_text: string | null; faces: FrenchFace[] };
export type PrintingPrice = {
  scryfall_id: string;
  set_code: string;
  set_name: string;
  eur: number | null;
  eur_foil: number | null;
  cardmarket_url: string;
};

export const collectionEntries = (includeDecks: boolean) =>
  invoke<CollectionEntry[]>("collection_entries", { includeDecks });
export const cardDetail = (oracleId: string) => invoke<CardDetail>("card_detail", { oracleId });
/** Fetches a card the database doesn't have yet (an opponent's commander) from Scryfall, by one of its printings when known. */
export const ensureCard = (oracleId: string, scryfallId: string | null) => invoke<void>("ensure_card", { oracleId, scryfallId });

// ---------- Decks (phase 5) ----------

export type Commander = { oracle_id: string; name: string; scryfall_id: string; artist: string | null };

export type DeckTile = {
  id: number;
  name: string;
  commanders: Commander[];
  color_identity: string;
  cards: number;
  in_box: number;
  other_deck: number;
  missing: number;
  /** Proxies standing in for cards of the list. */
  proxies: number;
  failed_rules: string[];
  /** Accent hue chosen by hand (0-359); null = from the commander art. */
  accent: number | null;
  /** The hexagon's number: the bracket aimed for, or a higher one when its cards need it. */
  bracket: number;
  /** A list only: no physical card in it yet. */
  planned: boolean;
};

export type SlotStatus = "here" | "proxy" | "in_box" | "other_deck" | "missing";
export type Source = { location_id: number; name: string; kind: "box" | "deck"; qty: number };

export type SlotView = {
  slot_id: number;
  oracle_id: string;
  name: string;
  mana_cost: string | null;
  cmc: number;
  type_line: string;
  colors: string;
  board: "commander" | "main" | "maybe";
  qty: number;
  scryfall_id: string;
  set_code: string;
  collector_number: string;
  artist: string | null;
  here: number;
  proxies: number;
  status: SlotStatus;
  elsewhere: Source[];
};

export type DeckView = {
  id: number;
  name: string;
  commanders: Commander[];
  color_identity: string;
  slots: SlotView[];
  accent: number | null;
  /** The hexagon's number: the bracket aimed for, or a higher one when its cards need it. */
  bracket: number;
  /** The bracket aimed for (Info), or null. */
  target: number | null;
  /** The kind of deck aimed for: an EDHREC theme slug of its commander (Info), or null. */
  theme: string | null;
};

export type Place = { id: number; name: string; kind: "box" | "deck" };
export type MoveResult = { proxies_removed: number; added_to_list: boolean };

export const deckTiles = () => invoke<DeckTile[]>("deck_tiles");
/** Moves a card to another board; as commander it replaces the commander unless `partner`. */
export const setSlotBoard = (deckId: number, slotId: number, board: "main" | "maybe" | "commander", partner = false) =>
  invoke<void>("set_slot_board", { deckId, slotId, board, partner });
/** The printing the deck shows (and proxies) for a card; null = automatic. */
export const setSlotPrinting = (deckId: number, slotId: number, scryfallId: string | null) =>
  invoke<void>("set_slot_printing", { deckId, slotId, scryfallId });
/** The Decks tab: every deck with its game record. */
export const deckList = () => invoke<HomeDeck[]>("deck_list");
export type ShopCard = {
  oracle_id: string;
  name: string;
  qty: number;
  scryfall_id: string | null;
  price: number | null;
  cardmarket_url: string;
  decks: string[];
  deck_ids: number[];
  wished: boolean;
};
export type ShoppingList = { cards: ShopCard[]; total_eur: number; unpriced: number };
/** What the decks need that the collection lacks; `oneEach`: a card several decks use is bought once. */
export const shoppingList = (decks: number[], oneEach: boolean) => invoke<ShoppingList>("shopping_list", { decks, oneEach });
/** `skip`: oracle ids left out of the list (swiped away), not added. */
export const shoppingToWishlist = (decks: number[], oneEach: boolean, skip: string[] = []) =>
  invoke<number>("shopping_to_wishlist", { decks, oneEach, skip });
export const deckView = (deckId: number) => invoke<DeckView>("deck_view", { deckId });
export const places = () => invoke<Place[]>("places");
/** "I bought it": real copies of a printing arrive in a deck or box (replacing proxies in a deck), and the
 *  wishlist asks for that many fewer (`wishId` first). */
export const bought = (scryfallId: string, qty: number, foil: boolean, to: number, wishId: number | null) =>
  invoke<MoveResult>("bought", { scryfallId, qty, foil, to, wishId });
export type Ruling = { source: string; published_at: string; comment: string };
/** Scryfall's rulings for a card (kept 30 days). */
export const cardRulings = (oracleId: string) => invoke<Ruling[]>("card_rulings", { oracleId });
/** `outOracle` leaves the deck (into the box `inOracle` comes from), `inOracle` comes in. */
export const swapCards = (deckId: number, outOracle: string, inOracle: string) =>
  invoke<void>("swap_cards", { deckId, outOracle, inOracle });
export const moveCopy = (copyId: number, to: number) => invoke<MoveResult>("move_copy", { copyId, to });
export const bringHere = (deckId: number, oracleId: string, from: number) =>
  invoke<MoveResult>("bring_here", { deckId, oracleId, from });
export const addProxy = (deckId: number, oracleId: string) => invoke<void>("add_proxy", { deckId, oracleId });
export type RemoveResult = { moved: number; discarded: number };
export const removeFromDeck = (deckId: number, oracleId: string, toBox: number | null) =>
  invoke<RemoveResult>("remove_from_deck", { deckId, oracleId, toBox });
export const removeManyFromDeck = (deckId: number, oracleIds: string[], toBox: number | null) =>
  invoke<RemoveResult>("remove_many_from_deck", { deckId, oracleIds, toBox });
/** New real copies, proxies turned real, and cards left alone (a real copy is elsewhere, or a basic land). */
export type OwnedResult = { added: number; made_real: number; skipped: string[] };
export const markOwned = (deckId: number, oracleIds: string[]) => invoke<OwnedResult>("mark_owned", { deckId, oracleIds });
/** The chosen cards of a deck: "here" (from the boxes), "proxy", or "box" (real copies go to `toBox`). */
export const setCardsPlace = (deckId: number, oracleIds: string[], place: "here" | "proxy" | "box", toBox: number | null) =>
  invoke<{ changed: number; skipped: string[] }>("set_cards_place", { deckId, oracleIds, place, toBox });
export const setSlotsBoard = (deckId: number, slotIds: number[], board: "main" | "maybe") =>
  invoke<void>("set_slots_board", { deckId, slotIds, board });
/** "+ Add card": [oracle ID, copies] added to the main deck; those in `here` get real copies in it. */
export const addCardsToDeck = (deckId: number, items: [string, number][], here: string[]) =>
  invoke<OwnedResult>("add_cards_to_deck", { deckId, items, here });
/** The − button: one copy fewer wanted (a proxy is dropped first, else a real copy goes to `toBox`). */
export const oneLessInDeck = (deckId: number, slotId: number, toBox: number | null) =>
  invoke<RemoveResult>("one_less_in_deck", { deckId, slotId, toBox });
/** Deletes decks; their real cards go to `toBox`, or are deleted with them when null. Returns the copies moved. */
export const deleteDecks = (ids: number[], toBox: number | null) => invoke<number>("delete_decks", { ids, toBox });
export const setProxy = (copyId: number, isProxy: boolean) => invoke<void>("set_proxy", { copyId, isProxy });
/** The deck's card sheet: one copy of the card already in the deck becomes a proxy (or real again). */
export const setProxyInDeck = (deckId: number, oracleId: string, isProxy: boolean) =>
  invoke<void>("set_proxy_in_deck", { deckId, oracleId, isProxy });

// ---------- Stats and checks (phase 6) ----------

export type CurveBar = { mv: number; by_colour: Record<string, number> };
export type Count = { name: string; count: number };
export type ColourRow = {
  colour: "W" | "U" | "B" | "R" | "G";
  pips: number;
  pip_share: number;
  land_sources: number;
  other_sources: number;
  source_share: number;
  basics: number;
  suggested_basics: number;
};
export type TokenMade = { name: string; type_line: string | null; scryfall_id: string; made_by: string[] };
export type RuleCheck = { key: string; rule: string; ok: boolean | null; detail: string; cards: string[] };
export type Bracket = {
  minimum: number;
  reasons: string[];
  game_changers: string[];
  /** The Game Changers among them that are fast mana (none in bracket 3, three in bracket 4). */
  fast_mana: string[];
  mass_land_denial: string[];
  extra_turns: string[];
  lists_known: boolean;
  two_card_combos: string[];
  combos_known: boolean;
  target: number | null;
};
export type DeckStats = {
  curve: CurveBar[];
  avg_mv: number;
  avg_mv_with_lands: number;
  mana: { weight: number; colours: ColourRow[]; advice: string };
  types: Count[];
  subtypes: Count[];
  tokens: TokenMade[];
  value: {
    total_eur: number;
    top: { name: string; qty: number; price_eur: number }[];
    unpriced: string[];
    /** Cards of the deck owned nowhere (or too few), basics left out, at the cheapest printing. */
    to_buy_eur: number;
    to_buy: { name: string; qty: number; price_eur: number }[];
    to_buy_unpriced: string[];
  };
  rules: RuleCheck[];
  bracket: Bracket;
};

export const deckStats = (deckId: number, weight: number) => invoke<DeckStats>("deck_stats", { deckId, weight });
/** What Recon calculates with: a card's symbols, the deck colours a land makes, its roles… */
/** What a card gives, as the engine reads it (mana.rs). */
export type Gives = { kind: "source" | "once" | "ritual" | "lands"; n: number; mana: string; extra: number; wait: boolean; hand: number };
export type CardFacts = { oracle_id: string; pips: number[]; land_mana: string; gives: Gives | null; roles: string[]; game_changer: boolean; price_eur: number | null };
export const cardFacts = (deckId: number, oracles: string[]) => invoke<CardFacts[]>("card_facts", { deckId, oracles });
/** Keeps a change tried in Recon: [card, copies] taken out and put in; real copies taken out go to `toBox`. */
export const keepTrial = (deckId: number, outs: [string, number][], ins: [string, number][], toBox: number | null) =>
  invoke<void>("keep_trial", { deckId, outs, ins, toBox });
export const setTargetBracket = (deckId: number, bracket: number | null) =>
  invoke<void>("set_target_bracket", { deckId, bracket });
/** Info › Kind of deck: the commander's EDHREC themes (for the bracket aimed for), and the one chosen. */
export const deckThemes = (deckId: number) => invoke<{ themes: Theme[]; theme: string | null }>("deck_themes", { deckId });
export const setDeckTheme = (deckId: number, theme: string | null) => invoke<void>("set_deck_theme", { deckId, theme });
export const refreshCardLists = (force: boolean) => invoke<{ refreshed: string[] }>("refresh_card_lists", { force });

/** Chart colours per Magic colour (validated against the dark background; see DeckStatsView). */
export const MANA_COLOURS: Record<string, string> = {
  W: "#ece0a8",
  U: "#2f9be6",
  B: "#7d6f8f",
  R: "#ef8a6a",
  G: "#24804a",
  M: "#c99a26",
  C: "#8e959c",
};
/** Mana colours' names, in the language shown. */
export const MANA_NAMES: Record<string, string> = t.colours;

/** Small settings kept between sessions on this device. Storage can be unavailable: then defaults are used. */
export function remember<T>(key: string, fallback: T): T {
  try {
    const v = localStorage.getItem(`deckbuilder.${key}`);
    return v === null ? fallback : (JSON.parse(v) as T);
  } catch {
    return fallback;
  }
}
export function keep(key: string, value: unknown) {
  try {
    localStorage.setItem(`deckbuilder.${key}`, JSON.stringify(value));
  } catch {
    /* not kept: fine */
  }
}

// ---------- Backup, decklists and sync (phase 7) ----------

import { save } from "@tauri-apps/plugin-dialog";

/** Asks where to save (system dialog: any folder, Downloads included on Android). Null = cancelled. */
export const chooseSavePath = (fileName: string, name: string, extension: string) =>
  // A deck's name can hold characters no file name can have (on Windows, the dialog would not even open).
  save({ defaultPath: fileName.replace(/[\\/:*?"<>|\x00-\x1f]+/g, "-"), filters: [{ name, extensions: [extension] }] });
export const saveText = (path: string, text: string) => invoke<void>("save_text", { path, text });
export const backupJson = () => invoke<string>("backup_json");
export const importBackup = (text: string) => invoke<{ records: number; skipped: string[] }>("import_backup", { text });
export const deckTxt = (deckId: number) => invoke<{ name: string; text: string }>("deck_txt", { deckId });

// ---------- Proxy list (phase 8) ----------

export type ProxyKind = "card" | "token" | "zombie_copy" | "copy_token";
export type ProxyEntry = {
  id: number;
  kind: ProxyKind;
  scryfall_id: string;
  name: string;
  set_code: string;
  collector_number: string;
  qty: number;
  lang: string;
  deck_id: number | null;
  deck_name: string | null;
  selected: boolean;
  faces: number;
};
export type Sheet = { cards: number; pages: number; entry_ids: number[]; fallback_english: string[] };
export const proxyList = () => invoke<ProxyEntry[]>("proxy_list");
export const addToProxies = (kind: ProxyKind, scryfallId: string, qty: number, deckId: number | null, lang: string) =>
  invoke<void>("add_to_proxies", { kind, scryfallId, qty, deckId, lang });
export const addTokenToProxies = (scryfallId: string, qty: number, deckId: number | null) =>
  invoke<void>("add_token_to_proxies", { scryfallId, qty, deckId });
export const updateProxy = (id: number, change: { qty?: number; selected?: boolean; lang?: string }) =>
  invoke<void>("update_proxy", { id, qty: change.qty ?? null, selected: change.selected ?? null, lang: change.lang ?? null });
export const removeProxies = (ids: number[]) => invoke<void>("remove_proxies", { ids });
export const selectAllProxies = (selected: boolean) => invoke<void>("select_all_proxies", { selected });
export const addMissingToProxies = (deckId: number, lang: string) => invoke<number>("add_missing_to_proxies", { deckId, lang });
export const isRatadrabikDeck = (deckId: number) => invoke<boolean>("is_ratadrabik_deck", { deckId });
export const addZombieCopies = (deckId: number) => invoke<number>("add_zombie_copies", { deckId });
export const prepareProxies = () => invoke<Sheet>("prepare_proxies");
export const savePreparedProxies = (path: string) => invoke<void>("save_prepared_proxies", { path });
export const tokenCardData = (kind: ProxyKind, scryfallId: string) =>
  invoke<import("$lib/tokenCard").TokenCard>("token_card", { kind, scryfallId });
/** Keeps a drawn copy token for the PDF (sent as base64 text: works the same on every platform). */
export async function saveTokenImage(kind: ProxyKind, scryfallId: string, png: Blob) {
  const pngBase64 = await new Promise<string>((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(String(r.result).replace(/^data:[^,]*,/, ""));
    r.onerror = () => reject(r.error);
    r.readAsDataURL(png);
  });
  return invoke<void>("save_token_image", { kind, scryfallId, pngBase64 });
}
/** Languages Scryfall prints cards in. */
export const PROXY_LANGS = ["en", "fr", "de", "it", "es", "pt", "ja", "ko", "ru", "zhs", "zht"];
/** Settings › Proxies (prefs.proxyLang), read where proxies are added. */
export const proxyLang = () => remember("proxyLang", "en");

// Sync with the owner's own server (Settings › Sync).
export type SyncState = {
  device: string;
  device_name: string;
  tracking: boolean;
  last_pull: number;
  url: string | null;
  has_token: boolean;
  last_sync_at: number | null;
  /** Local changes not sent yet. */
  pending: number;
  conflicts: number;
};
export type SyncOutcome =
  | { result: "needs_choice"; server_records: number }
  | { result: "done"; sent: number; received: number; conflicts: number; skipped: string[] }
  | { result: "busy" };
export type FirstSync = "replace" | "merge";
export type SyncConflict = { id: number; at: number; summary: string; seen: boolean };

export const syncSettings = () => invoke<SyncState>("sync_settings");
export const setSyncSettings = (url: string, token: string | null, deviceName: string) =>
  invoke<SyncState>("set_sync_settings", { url, token, deviceName });
export const checkSyncServer = () =>
  invoke<{ protocol: number; seq: number; records: number }>("check_sync_server");
export const syncNow = (first: FirstSync | null = null) => invoke<SyncOutcome>("sync_now", { first });
export const syncConflicts = () => invoke<SyncConflict[]>("sync_conflicts");
export const markSyncConflictsSeen = () => invoke<void>("mark_sync_conflicts_seen");

// ---------- Wishlist, notes, whole-deck pull (phase 9) ----------

export type WishEntry = {
  id: number;
  oracle_id: string;
  name: string;
  type_line: string;
  scryfall_id: string;
  pinned: boolean;
  set_code: string;
  collector_number: string;
  qty: number;
  deck_id: number | null;
  deck_name: string | null;
  price: number | null;
  cardmarket_url: string;
  owned: number;
  buy_first: boolean;
};
export const wishlist = () => invoke<WishEntry[]>("wishlist");
/** `scryfallId`: pin that printing (null = any printing will do). */
export const addToWishlist = (oracleId: string, qty = 1, deckId: number | null = null, scryfallId: string | null = null) =>
  invoke<void>("add_to_wishlist", { oracleId, qty, deckId, scryfallId });
export const updateWish = (id: number, qty: number, scryfallId: string | null) =>
  invoke<void>("update_wish", { id, qty, scryfallId });
export type PrintingChoice = {
  scryfall_id: string;
  set_code: string;
  set_name: string;
  collector_number: string;
  price_eur: number | null;
  owned: number;
};
/** Every paper printing of a card (from Scryfall; the known ones when offline), newest first. */
export const cardPrintings = (oracleId: string) => invoke<PrintingChoice[]>("card_printings", { oracleId });
/** Collection's "+ Add cards": cards the app knows (`online` false) or every card on Scryfall, basics left out. */
export const findCards = (query: string, online: boolean) => invoke<Suggestion[]>("find_cards", { query, online });
/** Records [printing, copies, foil] in a box, or in a new one named `newBox`. Returns [box id, copies added]. */
export const addToBox = (boxId: number | null, newBox: string | null, items: [string, number, boolean][]) =>
  invoke<[number, number]>("add_to_box", { boxId, newBox, items });
// ---------- Scanning cards (src-tauri/src/scan.rs) ----------

/** A printing the scanned card can be. */
export type ScanPrinting = {
  scryfall_id: string;
  name: string;
  set: string;
  set_name: string;
  number: string;
  year: number;
  back: boolean;
  token: boolean;
  has_normal: boolean;
  has_foil: boolean;
};
export type Scanned = {
  /** Likeliest first. */
  printings: ScanPrinting[];
  /** The first one is the exact printing (its number was read, or no other looks like it). */
  exact: boolean;
  /** Read on the card ("fr"), or null. */
  lang: string | null;
  /** null: cannot be told (older cards, small print not readable). */
  foil: boolean | null;
  /** The card's corners in the picture, 0 to 1. */
  corners: [number, number][];
  difference: number;
  read: string[];
};
/** Loads the scanner; the day its card list is from, and how many printings it knows. */
export const scanReady = () => invoke<{ date: string; printings: number }>("scan_ready");
/** A card seen in a picture, also partly under another or outside it: its corners (0 to 1, the card's own top left
 *  first), how much of it shows, and which card it is when that is known. */
export type SeenCard = { corners: [number, number][]; sure: number; shows: number; found: Scanned | null };
/** Every card in a camera picture (JPEG, base64). `known`: the cards already counted, only located. */
export const scanCards = (jpeg: string, known: string[]) => invoke<SeenCard[]>("scan_cards", { jpeg, known });
/** The same for a photo: everything that can be read is read. */
export const scanPhoto = (jpeg: string) => invoke<SeenCard[]>("scan_photo", { jpeg });
export const scanUpdate = () => invoke<number>("scan_update");
export const scanClose = () => invoke<void>("scan_close");
/** Records scanned cards in a box, or in a new one. Returns [box id, copies added]. */
export const addScanned = (boxId: number | null, newBox: string | null, items: { scryfall_id: string; qty: number; foil: boolean; lang: string | null }[]) =>
  invoke<[number, number]>("add_scanned", { boxId, newBox, items });
export const removeWishes = (ids: number[]) => invoke<void>("remove_wishes", { ids });
export const addMissingToWishlist = (deckId: number) => invoke<number>("add_missing_to_wishlist", { deckId });
export const setWishBuyFirst = (ids: number[], on: boolean) => invoke<void>("set_wish_buy_first", { ids, on });
/** Which deck a wished card is for (null = no deck). */
export const setWishDeck = (id: number, deckId: number | null) => invoke<void>("set_wish_deck", { id, deckId });
export const wishlistText = (ids: number[] | null = null) => invoke<string>("wishlist_text", { ids });
/** "Gather from boxes": [card, box, copies] ticked come into the deck (never more than it needs). */
export const gatherFromBoxes = (deckId: number, items: [string, number, number][]) =>
  invoke<{ moved: number; proxies_removed: number }>("gather_from_boxes", { deckId, items });
export const pullFromBoxes = (deckId: number) =>
  invoke<{ moved: number; proxies_removed: number }>("pull_from_boxes", { deckId });
export const deckNotes = (deckId: number) => invoke<string>("deck_notes", { deckId });
export const setDeckNotes = (deckId: number, notes: string) => invoke<void>("set_deck_notes", { deckId, notes });

/** Opens a web page in the system browser (Cardmarket, EDHREC...). */
export async function openUrl(url: string) {
  if (await invoke<boolean>("open_link", { url }).catch(() => false)) return;
  const { openUrl: open } = await import("@tauri-apps/plugin-opener");
  await open(url);
}

// ---------- Playmat (phase 10) ----------

export type PlayDeck = {
  cards: import("$lib/playmat").DeckCard[];
  /** Tokens the deck makes: [scryfall_id, name, type line]. */
  tokens: [string, string, string | null][];
};
export const playDeck = (deckId: number) => invoke<PlayDeck>("play_deck", { deckId });

// ---------- Deck-building help: EDHREC and Commander Spellbook (phase 11) ----------

export type Suggestion = {
  name: string;
  oracle_id: string | null;
  scryfall_id: string | null;
  type_line: string;
  cmc: number;
  section: string;
  inclusion: number;
  synergy: number;
  top: boolean;
  in_deck: boolean;
  owned: number;
  in_boxes: number;
  in_decks: string[];
  roles: string[];
  /** Cheapest known printing, in euros (Cardmarket's price via Scryfall). */
  price_eur: number | null;
};
export type Tally = { cards: number; lands: number; ramp: number; draw: number; removal: number; board_wipe: number };
export type Suggestions = {
  commanders: string[];
  num_decks: number;
  url: string;
  cards: Suggestion[];
  roles_known: boolean;
  tally: Tally | null;
  /** The commander's EDHREC themes (most played first), and decks per bracket ("1"…"5") and budget. */
  themes: Theme[];
  brackets: Record<string, number>;
  budgets: Record<string, number>;
  /** The EDHREC page used (for a deck: its bracket and theme, or a broader page when EDHREC has none). */
  filter: EdhrecFilter;
};
export type Theme = { slug: string; name: string; count: number };
/** Which EDHREC page: a theme's slug, a bracket 1–5, a budget ("budget" or "expensive"). */
export type EdhrecFilter = { theme: string | null; bracket: number | null; budget: string | null };
/** A whole decklist checked against the collection (Build › + Decklist). */
export type Decklist = { cards: Suggestion[]; basics: [string, number][]; unknown: string[] };
export type CommanderPreview = { num_decks: number; themes: Theme[]; average_owned: number; average_total: number };
export type Combo = {
  id: string;
  cards: string[];
  missing: string[];
  produces: string[];
  prerequisites: string;
  steps: string;
  popularity: number;
  bracket_tag: string | null;
  url: string;
};
export type DeckCombos = {
  included: Combo[];
  almost: Combo[];
  missing: { name: string; oracle_id: string | null; owned: number; in_boxes: number }[];
  /** A printing to show for each card of the combos. */
  pictures: Record<string, string>;
};
export const deckSuggestions = (deckId: number) => invoke<Suggestions>("deck_suggestions", { deckId });
export const deckCombos = (deckId: number) => invoke<DeckCombos>("deck_combos", { deckId });
export const addToDeckList = (deckId: number, oracleId: string, board: "main" | "maybe" = "main") =>
  invoke<void>("add_to_deck_list", { deckId, oracleId, board });

/** A pasted list or a file (TXT decklist or ManaBox CSV) checked against one deck. */
export type AddPreview = {
  lines: {
    name: string;
    scryfall_id: string;
    oracle_id: string;
    qty: number;
    board: "main" | "maybe";
    in_deck: number;
    in_boxes: number;
    in_other_decks: number;
  }[];
  new_cards: number;
  unmatched: string[];
  errors: string[];
};
export const previewAddToDeck = (deckId: number, text: string) =>
  invoke<AddPreview>("preview_add_to_deck", { deckId, text });
/** Adds the list to the deck's list; returns the number of cards added (nothing moves). */
export const applyAddToDeck = (deckId: number, text: string) => invoke<number>("apply_add_to_deck", { deckId, text });

/** Usual Commander skeleton the tallies are compared with. */
export const SKELETON: { key: keyof Tally; label: string; target: string; min: number }[] = [
  { key: "lands", label: "Lands", target: "≈ 36", min: 35 },
  { key: "ramp", label: "Ramp", target: "≈ 10", min: 9 },
  { key: "draw", label: "Card draw", target: "≈ 10", min: 9 },
  { key: "removal", label: "Removal", target: "8–10", min: 8 },
  { key: "board_wipe", label: "Board wipes", target: "2–3", min: 2 },
];
export const ROLE_NAMES: Record<string, string> = t.advice.roles;

// ---------- Build tab (phase 12) ----------

export type Candidate = {
  oracle_id: string;
  name: string;
  scryfall_id: string;
  color_identity: string;
  type_line: string;
  leads: string[];
  in_boxes: number;
  /** Scryfall's EDHREC popularity rank (1 = most played). */
  edhrec_rank: number | null;
  /** Newest copy's id: higher = added more recently. */
  added_at: number;
  /** Only in Build › All commanders, before the card is fetched. */
  not_owned?: boolean;
};
export const commanderCandidates = () => invoke<Candidate[]>("commander_candidates");
/** A commander from the list of every commander, its card fetched from Scryfall if not stored yet. */
/** Build › + Partner: every card that can lead together with this one, owned first (Scryfall search). */
export const partnerOptions = (oracleId: string) => invoke<Candidate[]>("partner_options", { oracleId });
export const onlineCommander = (oracleId: string, scryfallId: string) => invoke<Candidate>("online_commander", { oracleId, scryfallId });
export const buildSuggestions = (commanders: string[], filter: EdhrecFilter | null = null) =>
  invoke<Suggestions>("build_suggestions", { commanders, filter });
export const averageDecklist = (commanders: string[], filter: EdhrecFilter | null) => invoke<Decklist>("average_decklist", { commanders, filter });
export const checkDecklist = (text: string) => invoke<Decklist>("check_decklist", { text });
export const commanderPreview = (commanders: string[]) => invoke<CommanderPreview>("commander_preview", { commanders });
export const ownedInIdentity = (identity: string) => invoke<Suggestion[]>("owned_in_identity", { identity });
/** Cards matching a search (Scryfall syntax or words of the name) within a colour identity. */
export const searchCards = (query: string, identity: string) => invoke<Suggestion[]>("search_cards", { query, identity });
export const createPlannedDeck = (name: string, commanders: string[], cards: string[], basics: [string, number][]) =>
  invoke<number>("create_planned_deck", { name, commanders, cards, basics });

// ---------- Phase 13: profiles, game log, game in progress, commanders, deck accent ----------

export type Profile = {
  id: number;
  uid: string;
  name: string;
  is_me: boolean;
  /** Games logged with this opponent at the table, and how they went for you. */
  games: number;
  wins: number;
  losses: number;
  /** Games this opponent won against you (not the team wins you shared). */
  their_wins: number;
  /** Their commanders: saved by hand first, then those played in logged games. */
  commanders: { commanders: CommanderRef[]; saved: boolean; games: number }[];
  /** Commanders from logged games hidden by hand. */
  hidden_commanders: string[][];
};
/** One opponent of a game as saved: a profile (its uid) or a plain "Player N". */
export type Opponent = { profile: string | null; name: string; commanders: string[]; winner: boolean };
export type CommanderRef = { oracle_id: string; name: string; scryfall_id: string | null; color_identity: string };
export type GameResult = "win" | "loss" | "draw";
export type Game = {
  id: number;
  deck_id: number | null;
  deck_name: string;
  commanders: CommanderRef[];
  result: GameResult;
  players: number;
  opponents: { profile: string | null; name: string; commanders: CommanderRef[]; winner: boolean }[];
  /** Unix time (seconds). */
  played_at: number;
  turns: number | null;
  note: string;
};
export type GameInput = {
  id: number | null;
  deck_id: number | null;
  result: GameResult;
  players: number;
  opponents: Opponent[];
  played_at: number;
  turns: number | null;
  note: string;
};
export type CommanderOption = {
  oracle_id: string;
  name: string;
  color_identity: string;
  scryfall_id: string;
  art_url: string | null;
};

export const profiles = () => invoke<Profile[]>("profiles");
/** An opponent's usual commanders (oracle ids, one list per deck, two for partners). */
export const setProfileCommanders = (id: number, commanders: string[][], hidden: string[][]) =>
  invoke<void>("set_profile_commanders", { id, commanders, hidden });
export const saveProfile = (id: number | null, name: string, isMe: boolean) => invoke<number>("save_profile", { id, name, isMe });
export const deleteProfile = (id: number) => invoke<void>("delete_profile", { id });
export const games = () => invoke<Game[]>("games");
export const saveGame = (game: GameInput) => invoke<number>("save_game", { game });
export const deleteGame = (id: number) => invoke<void>("delete_game", { id });
/** Deck and table size of the last logged game (4 players when none). */
export const gameDefaults = () => invoke<{ deck_id: number | null; players: number }>("game_defaults");
/** [deck id, games logged], most played first. */
export const mostPlayedDecks = () => invoke<[number, number][]>("most_played_decks");
/** The game in progress (JSON written by the Play screen), saved after every change. */
export const liveGame = () => invoke<{ state: string; updated_at: number } | null>("live_game");
export const saveLiveGame = (game: string) => invoke<void>("save_live_game", { game });
export const clearLiveGame = () => invoke<void>("clear_live_game");
/** Any card that can be a commander, by name (offline list, refreshed weekly). */
export const findCommanders = (query: string) => invoke<CommanderOption[]>("find_commanders", { query });
export const setDeckAccent = (deckId: number, hue: number | null) => invoke<void>("set_deck_accent", { deckId, hue });

export type DeckRecord = {
  games: number;
  wins: number;
  losses: number;
  draws: number;
  last_played: number | null;
  last_players: number | null;
  last_result: GameResult | null;
};
export type HomeDeck = DeckTile & { record: DeckRecord };
export type SearchResults = {
  cards: { oracle_id: string; name: string; type_line: string; scryfall_id: string | null; owned: number }[];
  decks: { id: number; name: string; commander: string | null; scryfall_id: string | null; cards: number }[];
  boxes: { id: number; name: string; commander: null; scryfall_id: null; cards: number }[];
  profiles: { id: number; name: string; is_me: boolean }[];
};
/** Owned copies and cheapest price of each card, as of now. */
export const cardMarket = (oracleIds: string[]) =>
  invoke<{ oracle_id: string; owned: number; price_eur: number | null }[]>("card_market", { oracleIds });
export const searchAll = (query: string) => invoke<SearchResults>("search_all", { query });
export type PriceDrop = { oracle_id: string; name: string; scryfall_id: string; price: number; average: number; percent: number; cardmarket_url: string };
/** Refreshes the wishlist's prices (once a day unless forced) and records them; returns the printings checked. */
export const refreshWishPrices = (force = false) => invoke<number>("refresh_wish_prices", { force });
export type HomeData = {
  collection: { cards: number; value: number; colors: [string, number][] };
  decks: HomeDeck[];
  most_played: number[];
  recently_played: number[];
  games: { games: number; wins: number; this_month: number; decks: number; last: GameResult[]; streak: [GameResult, number] | null };
  owned_commanders: number;
  missing_cards: number;
  missing_decks: number;
  wishlist_cards: number;
  wishlist_value: number;
  missing_preview: string[];
  wishlist_preview: string[];
  proxies_to_print: number;
  shared_to_sort: number;
  nemesis: { name: string; their_wins: number; games: number } | null;
  /** Wished cards now 30 % or more below their 30-day average. */
  price_drops: PriceDrop[];
};
export const home = () => invoke<HomeData>("home");
