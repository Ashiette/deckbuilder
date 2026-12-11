/** "1,234.50 €" (the device's number format); empty for no price. */
export function euros(n: number | null | undefined): string {
  if (n == null) return "";
  return n.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + " €";
}
