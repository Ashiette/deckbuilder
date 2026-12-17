import { locale } from "$lib/i18n";

/** "1,234.50 €" in English, "1 234,50 €" in French; empty for no price. */
export function euros(n: number | null | undefined): string {
  if (n == null) return "";
  return n.toLocaleString(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + " €";
}
