/*
 * Due dates are calendar dates (YYYY-MM-DD) with no time zone: "due Friday"
 * means the person's own Friday. Everything here works on local dates, and
 * takes "now" or "today" as an argument so it's testable.
 */

const pad = (n: number) => String(n).padStart(2, "0");

/** The local calendar date of a moment, as YYYY-MM-DD. */
export function toISODate(date: Date): string {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/** Today's local date. */
export function localToday(now: Date = new Date()): string {
  return toISODate(now);
}

export function isISODate(value: string): boolean {
  return /^\d{4}-\d{2}-\d{2}$/.test(value) && !Number.isNaN(parseISODate(value).getTime());
}

/** Local midnight of a YYYY-MM-DD date. */
export function parseISODate(value: string): Date {
  const [y, m, d] = value.split("-").map(Number);
  return new Date(y ?? NaN, (m ?? NaN) - 1, d ?? NaN);
}

export function addDays(iso: string, days: number): string {
  const date = parseISODate(iso);
  date.setDate(date.getDate() + days);
  return toISODate(date);
}

/** Whole days from `from` to `to` (negative when `to` is earlier). Safe across DST changes. */
export function daysBetween(from: string, to: string): number {
  const a = parseISODate(from);
  const b = parseISODate(to);
  return Math.round((Date.UTC(b.getFullYear(), b.getMonth(), b.getDate()) - Date.UTC(a.getFullYear(), a.getMonth(), a.getDate())) / 86_400_000);
}

export type DueState = "overdue" | "today" | "tomorrow" | "soon" | "later";

/** How close a due date is: "soon" is within the next week. */
export function dueState(due: string, today: string): DueState {
  const days = daysBetween(today, due);
  if (days < 0) return "overdue";
  if (days === 0) return "today";
  if (days === 1) return "tomorrow";
  if (days <= 7) return "soon";
  return "later";
}

const WEEKDAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const WEEKDAYS_SHORT = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** A due date as people say it: "Today", "Tomorrow", "Yesterday", "Fri", "Dec 18", "Jan 3, 2028". */
export function formatDue(due: string, today: string, { long = false }: { long?: boolean } = {}): string {
  const days = daysBetween(today, due);
  if (days === 0) return "Today";
  if (days === 1) return "Tomorrow";
  if (days === -1) return "Yesterday";
  const date = parseISODate(due);
  if (days > 1 && days < 7) return (long ? WEEKDAYS : WEEKDAYS_SHORT)[date.getDay()]!;
  const sameYear = date.getFullYear() === parseISODate(today).getFullYear();
  const base = `${MONTHS[date.getMonth()]} ${date.getDate()}`;
  const withDay = long ? `${WEEKDAYS_SHORT[date.getDay()]}, ${base}` : base;
  return sameYear ? withDay : `${withDay}, ${date.getFullYear()}`;
}

/** "Sun, Dec 20", with the year when it isn't today's. */
export function formatDateLong(iso: string, today: string): string {
  const date = parseISODate(iso);
  const base = `${WEEKDAYS_SHORT[date.getDay()]}, ${MONTHS[date.getMonth()]} ${date.getDate()}`;
  return date.getFullYear() === parseISODate(today).getFullYear() ? base : `${base}, ${date.getFullYear()}`;
}

/** "3 days overdue", "due in 2 days": for screen readers and titles. */
export function describeDue(due: string, today: string): string {
  const days = daysBetween(today, due);
  if (days < -1) return `${-days} days overdue`;
  if (days === -1) return "Due yesterday";
  if (days === 0) return "Due today";
  if (days === 1) return "Due tomorrow";
  return `Due ${formatDue(due, today, { long: true })}`;
}

/** A due date with how far off it is, for the task's properties: "Fri, Dec 18 · 2 days overdue". */
export function formatDueDetail(due: string, today: string): string {
  const days = daysBetween(today, due);
  const date = formatDateLong(due, today);
  if (days < -1) return `${date} · ${-days} days overdue`;
  if (days === -1) return `${date} · yesterday`;
  if (days === 0) return `${date} · today`;
  if (days === 1) return `${date} · tomorrow`;
  return date;
}

/** The next given weekday (0 = Sunday) strictly after `iso`. */
export function nextWeekday(iso: string, weekday: number): string {
  const day = parseISODate(iso).getDay();
  const ahead = ((weekday - day + 7) % 7) || 7;
  return addDays(iso, ahead);
}

/** A local date and hour as a Date. */
export function atHour(iso: string, hour: number, minute = 0): Date {
  const date = parseISODate(iso);
  date.setHours(hour, minute, 0, 0);
  return date;
}

export interface SnoozePreset {
  id: string;
  label: string;
  /** When, as people read it: "Mon 9:00 AM". */
  detail: string;
  until: Date;
}

function formatShortMoment(date: Date, now: Date): string {
  const time = date.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
  const days = daysBetween(toISODate(now), toISODate(date));
  if (days === 0) return time;
  if (days === 1) return `Tomorrow ${time}`;
  if (days < 7) return `${WEEKDAYS_SHORT[date.getDay()]} ${time}`;
  return `${MONTHS[date.getMonth()]} ${date.getDate()}, ${time}`;
}

/** Snooze choices that make sense right now: later today (before 5 PM), tomorrow, the weekend (Mon–Thu), next week, a month. */
export function snoozePresets(now: Date = new Date()): SnoozePreset[] {
  const today = toISODate(now);
  const presets: Array<Omit<SnoozePreset, "detail">> = [];
  if (now.getHours() < 17) {
    const later = new Date(now.getTime() + 3 * 3600_000);
    later.setMinutes(0, 0, 0);
    presets.push({ id: "later", label: "Later today", until: later });
  }
  presets.push({ id: "tomorrow", label: "Tomorrow", until: atHour(addDays(today, 1), 9) });
  const day = now.getDay();
  if (day >= 1 && day <= 4) presets.push({ id: "weekend", label: "This weekend", until: atHour(nextWeekday(today, 6), 9) });
  presets.push({ id: "next-week", label: "Next week", until: atHour(nextWeekday(today, 1), 9) });
  presets.push({ id: "next-month", label: "In a month", until: atHour(addDays(today, 30), 9) });
  // On a Sunday, "tomorrow" and "next week" are the same Monday morning: keep the first.
  const unique = presets.filter((p, i) => presets.findIndex((q) => q.until.getTime() === p.until.getTime()) === i);
  return unique.map((p) => ({ ...p, detail: formatShortMoment(p.until, now) }));
}

/** An ISO moment as the value of <input type="datetime-local">, in local time. */
export function toDateTimeLocal(iso: string | null | undefined): string {
  if (!iso) return "";
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  return `${toISODate(date)}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** The value of <input type="datetime-local"> as an ISO moment, or null when empty or invalid. */
export function fromDateTimeLocal(value: string): string | null {
  if (!value) return null;
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? null : date.toISOString();
}

/** "Dec 20, 9:30 AM", adding the year only when it isn't this one. */
export function formatMoment(iso: string, now: Date = new Date()): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "";
  const sameYear = date.getFullYear() === now.getFullYear();
  return date.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    ...(sameYear ? {} : { year: "numeric" }),
    hour: "numeric",
    minute: "2-digit",
  });
}
