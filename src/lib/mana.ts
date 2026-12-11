// Scryfall's symbols ("{2/W}", "{T}", "{W/U/P}") as class names of the Mana font ("ms-2w", "ms-tap",
// "ms-wup"). A name the font lacks draws an empty grey square, so the special ones are mapped.

/** "{T}" or "T" → "tap". */
export function symbolClass(sym: string): string {
  const s = sym.replace(/^\{|\}$/g, "").toLowerCase().replaceAll("/", "");
  switch (s) {
    case "t":
      return "tap";
    case "q":
      return "untap";
    case "½":
      return "1-2";
    case "∞":
      return "infinity";
    default:
      return s;
  }
}
