// How the Collection screen sorts cards: colour group, then card type, then rarity.

export type Section = { key: string; label: string; colors: string };

const NAMES: Record<string, string> = {
  W: "White", U: "Blue", B: "Black", R: "Red", G: "Green",
  WU: "Azorius", UB: "Dimir", BR: "Rakdos", RG: "Gruul", WG: "Selesnya",
  WB: "Orzhov", UR: "Izzet", BG: "Golgari", WR: "Boros", UG: "Simic",
  WUG: "Bant", WUB: "Esper", UBR: "Grixis", BRG: "Jund", WRG: "Naya",
  WBG: "Abzan", WUR: "Jeskai", UBG: "Sultai", WBR: "Mardu", URG: "Temur",
  WUBR: "Yore-Tiller", UBRG: "Glint-Eye", WBRG: "Dune-Brood", WURG: "Ink-Treader", WUBG: "Witch-Maw",
  WUBRG: "Five colours",
};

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
  if (key === "colorless") return "Colourless";
  if (key === "lands") return "Lands";
  return NAMES[key] ?? key;
}

export const TYPE_ORDER = ["Creature", "Planeswalker", "Instant", "Sorcery", "Artifact", "Enchantment", "Battle", "Other"];
export const RARITY_ORDER = ["mythic", "rare", "uncommon", "common"];

const frontType = (typeLine: string) => typeLine.split(" // ")[0];

/** The colour groups a card goes in: one, or one per colour when multicolour cards are split. */
export function colorGroups(colors: string, typeLine: string, split: boolean): string[] {
  if (/\bLand\b/.test(frontType(typeLine))) return ["lands"];
  if (colors === "") return ["colorless"];
  if (colors.length > 1 && split) return colors.split("");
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

export const plural = (type: string) =>
  type === "Sorcery" ? "Sorceries" : type === "Other" ? "Other" : `${type}s`;

export const capitalise = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
