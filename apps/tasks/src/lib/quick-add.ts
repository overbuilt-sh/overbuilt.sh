import { addDays, isISODate, nextWeekday } from "./dates";
import { normalizeTag, type Priority } from "./model";

/*
 * Quick add understands a few tokens anywhere in the line, so a task can be
 * filed in one go:
 *
 *   Send the deck to Sam @fri !high #q1 #design
 *
 * - `#tag` adds a tag;
 * - `!low`, `!medium`, `!high`, `!urgent` (or `!1` urgent … `!4` low) sets the priority;
 * - `@today`, `@tomorrow`, `@mon`…`@sun`, `@nextweek` or `@2027-01-15` sets the due date.
 *
 * Anything else stays in the title. A token that doesn't parse (`@lunch`)
 * stays in the title too, so nothing typed is lost.
 */

export interface QuickAdd {
  title: string;
  tags: string[];
  priority?: Priority;
  dueDate?: string;
}

const PRIORITY_WORDS: Record<string, Priority> = {
  urgent: "urgent",
  high: "high",
  medium: "medium",
  med: "medium",
  low: "low",
  "1": "urgent",
  "2": "high",
  "3": "medium",
  "4": "low",
};

const WEEKDAYS: Record<string, number> = { sun: 0, mon: 1, tue: 2, wed: 3, thu: 4, fri: 5, sat: 6 };

function parseDue(word: string, today: string): string | undefined {
  const w = word.toLowerCase();
  if (w === "today" || w === "tod") return today;
  if (w === "tomorrow" || w === "tom") return addDays(today, 1);
  if (w === "nextweek") return nextWeekday(today, 1);
  if (isISODate(word)) return word;
  const day = WEEKDAYS[w.slice(0, 3)];
  // "fri", "friday", "frid": a prefix of the full name, at least three letters.
  if (day !== undefined && w.length >= 3) {
    const full = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"][day]!;
    if (full.startsWith(w)) return nextWeekday(addDays(today, -1), day);
  }
  return undefined;
}

export function parseQuickAdd(input: string, today: string): QuickAdd {
  const tags: string[] = [];
  let priority: Priority | undefined;
  let dueDate: string | undefined;
  const kept: string[] = [];

  for (const word of input.split(/\s+/).filter(Boolean)) {
    if (word.length > 1 && word.startsWith("#")) {
      const tag = normalizeTag(word);
      if (tag) {
        if (!tags.includes(tag)) tags.push(tag);
        continue;
      }
    }
    if (word.length > 1 && word.startsWith("!")) {
      const p = PRIORITY_WORDS[word.slice(1).toLowerCase()];
      if (p) {
        priority = p;
        continue;
      }
    }
    if (word.length > 1 && word.startsWith("@")) {
      const due = parseDue(word.slice(1), today);
      if (due) {
        dueDate = due;
        continue;
      }
    }
    kept.push(word);
  }

  return { title: kept.join(" "), tags, ...(priority ? { priority } : {}), ...(dueDate ? { dueDate } : {}) };
}
