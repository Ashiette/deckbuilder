// How the Collection screen sorts cards (round 38): groups by colour (or type, set, box), then light
// dividers by card type (by colour when grouped by type); inside, mythic → common, then by name.

export type Section = { key: string; label: string; colors: string };

/** The groups' names, in English here (the tests' language); the app puts the chosen language's in
 *  at startup (`setGroupLabels`, from src/lib/i18n). */
export const GROUP_LABELS = {
  colours: {
    W: "White", U: "Blue", B: "Black", R: "Red", G: "Green",
    WU: "Azorius", UB: "Dimir", BR: "Rakdos", RG: "Gruul", WG: "Selesnya",
    WB: "Orzhov", UR: "Izzet", BG: "Golgari", WR: "Boros", UG: "Simic",
    WUG: "Bant", WUB: "Esper", UBR: "Grixis", BRG: "Jund", WRG: "Naya",
    WBG: "Abzan", WUR: "Jeskai", UBG: "Sultai", WBR: "Mardu", URG: "Temur",
    WUBR: "Yore-Tiller", UBRG: "Glint-Eye", WBRG: "Dune-Brood", WURG: "Ink-Treader", WUBG: "Witch-Maw",
    WUBRG: "Five colours",
  } as Record<string, string>,
  colorless: "Colourless",
  lands: "Lands",
  /** A card type's group (plural). */
  types: {
    Creature: "Creatures", Planeswalker: "Planeswalkers", Instant: "Instants", Sorcery: "Sorceries", Artifact: "Artifacts",
    Enchantment: "Enchantments", Battle: "Battles", Land: "Lands", Other: "Other",
  } as Record<string, string>,
};
export type GroupLabels = typeof GROUP_LABELS;
export function setGroupLabels(l: GroupLabels) {
  Object.assign(GROUP_LABELS, l);
}

/** Colour groups in display order (spec: mono, guilds, shards, wedges, four colours, five, colourless, lands). */
export const COLOR_ORDER: string[] = [
  "W", "U", "B", "R", "G",
  "WU", "UB", "BR", "RG", "WG", "WB", "UR", "BG", "WR", "UG",
  "WUG", "WUB", "UBR", "BRG", "WRG",
  "WBG", "WUR", "UBG", "WBR", "URG",
  "WUBR", "UBRG", "WBRG", "WURG", "WUBG",
  "WUBRG", "colorless", "lands",
];

export function colorLabel(key: string): string {
  if (key === "colorless") return GROUP_LABELS.colorless;
  if (key === "lands") return GROUP_LABELS.lands;
  return GROUP_LABELS.colours[key] ?? key;
}

export const TYPE_ORDER = ["Creature", "Planeswalker", "Instant", "Sorcery", "Artifact", "Enchantment", "Battle", "Other"];
export const RARITY_ORDER = ["mythic", "rare", "uncommon", "common"];

const frontType = (typeLine: string) => typeLine.split(" // ")[0];

/** The colour groups a card goes in: its own; with `split`, a multicolour card also goes in each of
 *  its colours (Teysa Karlov: White, Black and Orzhov). */
export function colorGroups(colors: string, typeLine: string, split: boolean): string[] {
  if (/\bLand\b/.test(frontType(typeLine))) return ["lands"];
  if (colors === "") return ["colorless"];
  if (colors.length > 1 && split) return [...colors.split(""), colors];
  return [colors];
}

/** The first type, in TYPE_ORDER, that the card's front face has. */
export function typeGroup(typeLine: string): string {
  const t = frontType(typeLine);
  return TYPE_ORDER.find((k) => k !== "Other" && new RegExp(`\\b${k}\\b`).test(t)) ?? "Other";
}

export function rarityGroup(rarity: string): string {
  return RARITY_ORDER.includes(rarity) ? rarity : "mythic";
}

export const plural = (type: string) => GROUP_LABELS.types[type] ?? `${type}s`;

export const capitalise = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** A card's type for the dividers: like `typeGroup`, with lands on their own. */
export function typeKey(typeLine: string): string {
  const t = typeGroup(typeLine);
  return t === "Other" && /\bLand\b/.test(frontType(typeLine)) ? "Land" : t;
}
const TYPE_KEYS = [...TYPE_ORDER.slice(0, -1), "Land", "Other"];

// Mana colours of the collection bar (Home and Collection), fixed: never themed.
export const BAR: Record<string, string> = {
  W: "#f1e6b8",
  U: "#3d8fd6",
  B: "#6b5a75",
  R: "#d9534a",
  G: "#3f9e5e",
  M: "#d4ad3c",
  C: "#a3a6ad",
};
export const BAR_NAME: Record<string, string> = { W: "White", U: "Blue", B: "Black", R: "Red", G: "Green", M: "Multicolour", C: "Colourless" };
/** The bar's key of a card's colours: W U B R G, M for several, C for none. */
export const barKey = (colors: string) => (colors.length === 0 ? "C" : colors.length > 1 ? "M" : colors);

export type GroupBy = "colour" | "type" | "set" | "box";
/** What the grouping needs of a collection entry. */
export type Groupable = {
  name: string;
  colors: string;
  type_line: string;
  rarity: string;
  qty: number;
  price_eur: number | null;
  sets: [string, string, string?][];
  boxes: string[];
  in_decks: [string, number][];
};
export type Divider<E> = { key: string; label: string; cards: E[]; count: number };
export type Group<E> = {
  key: string;
  label: string;
  /** Colour groups: mana symbols (mana font names); "box" / "deck" for places. */
  symbols: string[];
  kind: "colour" | "type" | "set" | "box" | "deck";
  /** Sets: the release year. */
  detail?: string;
  dividers: Divider<E>[];
  count: number;
  value: number;
};

/** Mana-font symbols of a colour group. */
export const colorSymbols = (g: string) => (g === "lands" ? ["land"] : g === "colorless" ? ["c"] : g.toLowerCase().split(""));

const rank = (r: string) => RARITY_ORDER.indexOf(rarityGroup(r));
/** The name a card is shown and sorted by (French in French: set by cardnames, this file stays free
 *  of the app's modules for Node's tests). */
let shownName = (e: { name: string; oracle_id?: string }) => e.name;
export function setShownName(f: (e: { name: string; oracle_id?: string }) => string) {
  shownName = f;
}
const byRarityName = <E extends Groupable>(a: E, b: E) => rank(a.rarity) - rank(b.rarity) || shownName(a).localeCompare(shownName(b));

/** Cards by type, mythic → common then by name inside: the dividers of a colour group. */
export function byType<E extends Groupable>(entries: E[]): Divider<E>[] {
  const subs = new Map<string, E[]>();
  for (const e of entries) subs.set(typeKey(e.type_line), [...(subs.get(typeKey(e.type_line)) ?? []), e]);
  return TYPE_KEYS.flatMap((k) => {
    const cards = subs.get(k)?.sort(byRarityName);
    return cards ? [{ key: k, label: plural(k), cards, count: cards.reduce((n, c) => n + c.qty, 0) }] : [];
  });
}
/** The colour groups of a pile of the collection bar: "M" holds the guilds, shards, wedges…, "C" the lands too. */
export const inPile = (pile: string, group: string) =>
  pile === "M" ? /^[WUBRG]{2,}$/.test(group) : pile === "C" ? group === "colorless" || group === "lands" : group === pile;

/** The Collection's groups and dividers. A card can be in several groups (split multicolour, several
 *  sets or places); `count` adds the copies, `value` their price. */
export function buildGroups<E extends Groupable>(entries: E[], by: GroupBy, split: boolean): Group<E>[] {
  const groups = new Map<string, { label: string; kind: Group<E>["kind"]; subs: Map<string, E[]> }>();
  const dates = new Map<string, string>();
  const add = (g: string, label: string, kind: Group<E>["kind"], sub: string, e: E) => {
    const x = groups.get(g) ?? { label, kind, subs: new Map() };
    x.subs.set(sub, [...(x.subs.get(sub) ?? []), e]);
    groups.set(g, x);
  };
  for (const e of entries) {
    const t = typeKey(e.type_line);
    if (by === "colour") for (const g of colorGroups(e.colors, e.type_line, split)) add(g, colorLabel(g), "colour", t, e);
    else if (by === "type") add(t, plural(t), "type", colorGroups(e.colors, e.type_line, false)[0], e);
    else if (by === "set")
      for (const [code, name, date] of e.sets) {
        if (date) dates.set(code, date);
        add(code, name, "set", t, e);
      }
    else {
      for (const b of e.boxes) add(`box:${b}`, b, "box", t, e);
      for (const [d] of e.in_decks) add(`deck:${d}`, d, "deck", t, e);
    }
  }
  const order =
    by === "colour"
      ? (a: string, b: string) => COLOR_ORDER.indexOf(a) - COLOR_ORDER.indexOf(b)
      : by === "type"
        ? (a: string, b: string) => TYPE_KEYS.indexOf(a) - TYPE_KEYS.indexOf(b)
        : by === "set"
          ? // Newest set first; sets without a date at the end.
            (a: string, b: string) => (dates.get(b) ?? "").localeCompare(dates.get(a) ?? "") || groups.get(a)!.label.localeCompare(groups.get(b)!.label)
          : (a: string, b: string) =>
            (a.startsWith("deck:") ? 1 : 0) - (b.startsWith("deck:") ? 1 : 0) || groups.get(a)!.label.localeCompare(groups.get(b)!.label);
  const subOrder =
    by === "type"
      ? (a: string, b: string) => COLOR_ORDER.indexOf(a) - COLOR_ORDER.indexOf(b)
      : (a: string, b: string) => TYPE_KEYS.indexOf(a) - TYPE_KEYS.indexOf(b);
  const copies = (cards: E[]) => cards.reduce((n, c) => n + c.qty, 0);
  return [...groups.keys()].sort(order).map((key) => {
    const g = groups.get(key)!;
    const dividers = [...g.subs.keys()].sort(subOrder).map((k) => {
      const cards = g.subs.get(k)!.sort(byRarityName);
      return { key: k, label: by === "type" ? colorLabel(k) : plural(k), cards, count: copies(cards) };
    });
    const all = dividers.flatMap((d) => d.cards);
    return {
      key,
      label: g.label,
      symbols: g.kind === "colour" ? colorSymbols(key) : g.kind === "box" || g.kind === "deck" ? [g.kind] : [],
      kind: g.kind,
      detail: dates.get(key)?.slice(0, 4),
      dividers,
      count: copies(all),
      value: all.reduce((n, c) => n + (c.price_eur ?? 0) * c.qty, 0),
    };
  });
}
