import { t } from "./strings";

/** "today 07:49", "yesterday", "Nov 29", "Nov 29 2025" (in the current language) */
export function relativeDate(iso: string | null, now = new Date()): string {
  if (!iso) return t.projects.neverOpened;
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diffDays = Math.round((day(now) - day(d)) / 86_400_000);
  const hm = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  if (diffDays === 0) return `${t.projects.today} ${hm}`;
  if (diffDays === 1) return t.projects.yesterday;
  const base = t.fmt.date(d.getDate(), t.months[d.getMonth()]);
  return d.getFullYear() === now.getFullYear() ? base : `${base} ${d.getFullYear()}`;
}

/** Stable hue from a name, for the colour square. */
export function hueOf(name: string): number {
  let h = 0;
  for (const c of name) h = (h * 31 + c.charCodeAt(0)) % 360;
  return h;
}

/** "5.8.4" -> "5.8" */
export function majorMinor(v: string | null): string {
  return v ? v.split(".").slice(0, 2).join(".") : "";
}

export function folderOf(path: string): string {
  const i = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return i > 0 ? path.slice(0, i) : path;
}

/** Bytes as GB with one decimal, in the current locale: 95600000000 -> "95.6" / "95,6" */
export const gb = (bytes: number) =>
  (Math.max(0, bytes) / 1e9).toLocaleString(t.fmt.locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/** Seconds as "about 18 min", "about 2 h 5 min" or "under 1 min". */
export function etaText(seconds: number): string {
  const min = Math.round(seconds / 60);
  if (min < 1) return t.fmt.under1;
  if (min < 60) return t.fmt.aboutMin(min);
  const h = Math.floor(min / 60);
  const m = min % 60;
  return m ? t.fmt.aboutHMin(h, m) : t.fmt.aboutH(h);
}
