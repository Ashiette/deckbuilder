// Dates for people: "Today", "Yesterday", "3 days ago", "Last week", "12 Nov"…
import { locale, t } from "$lib/i18n";

const DAY = 86_400;

function startOfDay(t: number) {
  const d = new Date(t * 1000);
  d.setHours(0, 0, 0, 0);
  return d.getTime() / 1000;
}

/** How long ago a Unix time (seconds) was, in days. */
export function relativeDay(at: number, now = Date.now() / 1000): string {
  const days = Math.round((startOfDay(now) - startOfDay(at)) / DAY);
  if (days <= 0) return t.when.today;
  if (days === 1) return t.when.yesterday;
  if (days < 7) return t.when.daysAgo(days);
  if (days < 14) return t.when.lastWeek;
  const d = new Date(at * 1000);
  const sameYear = d.getFullYear() === new Date(now * 1000).getFullYear();
  return d.toLocaleDateString(locale, { day: "numeric", month: "short", ...(sameYear ? {} : { year: "numeric" }) });
}

/** "Today · Fri 11 Dec · 21:40" */
export function longWhen(at: number): string {
  const d = new Date(at * 1000);
  const day = d.toLocaleDateString(locale, { weekday: "short", day: "numeric", month: "short" });
  const time = d.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
  const rel = relativeDay(at);
  return rel === t.when.today || rel === t.when.yesterday ? `${rel} · ${day} · ${time}` : `${day} · ${time}`;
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

export const RESULT_LABEL = t.when.result;
