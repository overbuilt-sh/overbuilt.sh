import { describe, expect, it } from "vitest";
import {
  addDays,
  daysBetween,
  describeDue,
  formatDueDetail,
  dueState,
  formatDateLong,
  formatDue,
  fromDateTimeLocal,
  isISODate,
  localToday,
  nextWeekday,
  snoozePresets,
  toDateTimeLocal,
} from "./dates";

// 2026-12-20 is a Sunday.
const today = "2026-12-20";

describe("calendar dates", () => {
  it("formats the local date", () => {
    expect(localToday(new Date(2026, 11, 20, 23, 59))).toBe("2026-12-20");
    expect(localToday(new Date(2027, 0, 1, 0, 0))).toBe("2027-01-01");
  });

  it("adds days across months, years and leap days", () => {
    expect(addDays("2026-12-31", 1)).toBe("2027-01-01");
    expect(addDays("2028-02-28", 1)).toBe("2028-02-29");
    expect(addDays("2026-03-01", -1)).toBe("2026-02-28");
  });

  it("counts whole days, also across DST changes", () => {
    expect(daysBetween("2026-03-07", "2026-03-09")).toBe(2);
    expect(daysBetween("2026-11-02", "2026-10-31")).toBe(-2);
    expect(daysBetween(today, today)).toBe(0);
  });

  it("validates YYYY-MM-DD", () => {
    expect(isISODate("2026-12-20")).toBe(true);
    expect(isISODate("2026-1-2")).toBe(false);
    expect(isISODate("soon")).toBe(false);
  });

  it("finds the next weekday strictly after a date", () => {
    expect(nextWeekday(today, 1)).toBe("2026-12-21"); // Monday
    expect(nextWeekday(today, 0)).toBe("2026-12-27"); // a week later, not today
    expect(nextWeekday(today, 5)).toBe("2026-12-25");
  });
});

describe("due dates", () => {
  it("classifies how close a due date is", () => {
    expect(dueState("2026-12-19", today)).toBe("overdue");
    expect(dueState(today, today)).toBe("today");
    expect(dueState("2026-12-21", today)).toBe("tomorrow");
    expect(dueState("2026-12-27", today)).toBe("soon");
    expect(dueState("2026-12-28", today)).toBe("later");
  });

  it("says due dates the way people do", () => {
    expect(formatDue(today, today)).toBe("Today");
    expect(formatDue("2026-12-21", today)).toBe("Tomorrow");
    expect(formatDue("2026-12-19", today)).toBe("Yesterday");
    expect(formatDue("2026-12-25", today)).toBe("Fri");
    expect(formatDue("2026-12-25", today, { long: true })).toBe("Friday");
    expect(formatDue("2026-12-10", today)).toBe("Dec 10");
    expect(formatDue("2027-01-15", today)).toBe("Jan 15, 2027");
    expect(formatDateLong("2026-12-22", today)).toBe("Tue, Dec 22");
  });

  it("describes due dates for screen readers", () => {
    expect(describeDue("2026-12-17", today)).toBe("3 days overdue");
    expect(formatDueDetail("2026-12-18", today)).toBe("Fri, Dec 18 · 2 days overdue");
    expect(formatDueDetail(today, today)).toBe("Sun, Dec 20 · today");
    expect(formatDueDetail("2027-01-15", today)).toBe("Fri, Jan 15, 2027");
    expect(describeDue("2026-12-19", today)).toBe("Due yesterday");
    expect(describeDue(today, today)).toBe("Due today");
  });
});

describe("snooze presets", () => {
  it("offers later today, tomorrow, the weekend and next week on a weekday morning", () => {
    const now = new Date(2026, 11, 22, 10, 15); // Tuesday 10:15
    const presets = snoozePresets(now);
    expect(presets.map((p) => p.id)).toEqual(["later", "tomorrow", "weekend", "next-week", "next-month"]);
    expect(presets[0]!.until).toEqual(new Date(2026, 11, 22, 13, 0));
    expect(presets[1]!.until).toEqual(new Date(2026, 11, 23, 9, 0));
    expect(presets[2]!.until).toEqual(new Date(2026, 11, 26, 9, 0)); // Saturday
    expect(presets[3]!.until).toEqual(new Date(2026, 11, 28, 9, 0)); // Monday
  });

  it("doesn't offer the same moment twice", () => {
    const presets = snoozePresets(new Date(2026, 11, 20, 22, 0)); // Sunday night: tomorrow is next week
    expect(presets.map((p) => p.id)).toEqual(["tomorrow", "next-month"]);
  });

  it("drops later today in the evening and the weekend from Friday on", () => {
    const presets = snoozePresets(new Date(2026, 11, 25, 19, 0)); // Friday evening
    expect(presets.map((p) => p.id)).toEqual(["tomorrow", "next-week", "next-month"]);
  });
});

describe("datetime-local", () => {
  it("round-trips a moment through local time", () => {
    const iso = new Date(2026, 11, 20, 9, 30).toISOString();
    expect(toDateTimeLocal(iso)).toBe("2026-12-20T09:30");
    expect(fromDateTimeLocal("2026-12-20T09:30")).toBe(iso);
  });

  it("treats empty and invalid values as none", () => {
    expect(toDateTimeLocal(null)).toBe("");
    expect(toDateTimeLocal("nope")).toBe("");
    expect(fromDateTimeLocal("")).toBeNull();
    expect(fromDateTimeLocal("nope")).toBeNull();
  });
});
