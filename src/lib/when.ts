// Dates for people: "Today", "Yesterday", "3 days ago", "Last week", "12 Nov"…

const DAY = 86_400;

function startOfDay(t: number) {
  const d = new Date(t * 1000);
  d.setHours(0, 0, 0, 0);
  return d.getTime() / 1000;
}

/** How long ago a Unix time (seconds) was, in days. */
export function relativeDay(t: number, now = Date.now() / 1000): string {
  const days = Math.round((startOfDay(now) - startOfDay(t)) / DAY);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  if (days < 7) return `${days} days ago`;
  if (days < 14) return "Last week";
  const d = new Date(t * 1000);
  const sameYear = d.getFullYear() === new Date(now * 1000).getFullYear();
  return d.toLocaleDateString(undefined, { day: "numeric", month: "short", ...(sameYear ? {} : { year: "numeric" }) });
}

/** "Today · Fri 11 Dec · 21:40" */
export function longWhen(t: number): string {
  const d = new Date(t * 1000);
  const day = d.toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" });
  const time = d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  const rel = relativeDay(t);
  return rel === "Today" || rel === "Yesterday" ? `${rel} · ${day} · ${time}` : `${day} · ${time}`;
}

/** Value for <input type="datetime-local"> from a Unix time, and back. */
export function toLocalInput(t: number): string {
  const d = new Date(t * 1000);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}`;
}
export function fromLocalInput(v: string): number {
  return Math.round(new Date(v).getTime() / 1000);
}

export const RESULT_LABEL = { win: "Win", loss: "Loss", draw: "Draw" } as const;
