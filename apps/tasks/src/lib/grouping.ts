import { daysBetween, dueState, formatDateLong, formatDue } from "./dates";
import { PRIORITIES, PRIORITY_LABELS, PRIORITY_RANK, STATUS_LABELS, claimHolder, claimMinutesLeft, type AttentionItem, type Reason, type Task } from "./model";

/*
 * How task lists are arranged. Every function is pure: tasks and today's date
 * in, sections out, so the rules are unit-tested rather than eyeballed.
 */

export type GroupBy = "due" | "priority" | "status" | "claimed" | "assignee" | "none";

export const GROUP_BY_LABELS: Record<GroupBy, string> = {
  due: "Due date",
  priority: "Priority",
  status: "Status",
  claimed: "Claimed by",
  assignee: "Assignee",
  none: "No grouping",
};

export function isGroupBy(value: string | null | undefined): value is GroupBy {
  return value === "due" || value === "priority" || value === "status" || value === "claimed" || value === "assignee" || value === "none";
}

export type SectionTone = "danger" | "accent" | undefined;

export interface Section {
  id: string;
  label: string;
  tasks: Task[];
  tone?: SectionTone;
  /** The heading already says when these are due, so rows leave the date out. */
  hideDue?: boolean;
}

const byPosition = (a: Task, b: Task) => a.position - b.position || a.createdAt.localeCompare(b.createdAt);
const byPriority = (a: Task, b: Task) => PRIORITY_RANK[b.priority] - PRIORITY_RANK[a.priority];
/** Earlier due first; no date last. */
const byDue = (a: Task, b: Task) => {
  if (a.dueDate === b.dueDate) return 0;
  if (!a.dueDate) return 1;
  if (!b.dueDate) return -1;
  return a.dueDate < b.dueDate ? -1 : 1;
};

function chain(...comparators: Array<(a: Task, b: Task) => number>) {
  return (a: Task, b: Task) => {
    for (const c of comparators) {
      const r = c(a, b);
      if (r !== 0) return r;
    }
    return 0;
  };
}

/** The default order inside a section: most pressing first, then soonest, then the project's own order. */
export const sortPressing = chain(byPriority, byDue, byPosition);

function sections(entries: Array<[string, string, Task[], SectionTone?, boolean?]>): Section[] {
  return entries
    .filter(([, , tasks]) => tasks.length > 0)
    .map(([id, label, tasks, tone, hideDue]) => ({ id, label, tasks, ...(tone ? { tone } : {}), ...(hideDue ? { hideDue } : {}) }));
}

export function groupTasks(tasks: Task[], by: GroupBy, today: string, meId?: string, now = Date.now()): Section[] {
  switch (by) {
    case "due": {
      const buckets: Record<string, Task[]> = { overdue: [], today: [], tomorrow: [], soon: [], later: [], none: [] };
      for (const t of tasks) buckets[t.dueDate ? dueState(t.dueDate, today) : "none"]!.push(t);
      const inDueOrder = chain(byDue, byPriority, byPosition);
      return sections([
        ["overdue", "Overdue", buckets.overdue!.sort(inDueOrder), "danger"],
        ["today", "Today", buckets.today!.sort(sortPressing), "accent", true],
        ["tomorrow", "Tomorrow", buckets.tomorrow!.sort(sortPressing), undefined, true],
        ["soon", "Next 7 days", buckets.soon!.sort(inDueOrder)],
        ["later", "Later", buckets.later!.sort(inDueOrder)],
        ["none", "No date", buckets.none!.sort(chain(byPriority, byPosition))],
      ]);
    }
    case "priority": {
      const order = [...PRIORITIES].reverse();
      return sections(
        order.map((p) => [p, PRIORITY_LABELS[p], tasks.filter((t) => t.priority === p).sort(chain(byDue, byPosition)), p === "urgent" ? "danger" : undefined]),
      );
    }
    case "status": {
      const order = ["in_progress", "todo", "waiting", "done", "cancelled"] as const;
      return sections(order.map((s) => [s, STATUS_LABELS[s], tasks.filter((t) => t.status === s).sort(sortPressing)]));
    }
    case "claimed": {
      // One section per app and the person it's acting for; a claim that has run out no longer counts.
      const free: Task[] = [];
      const holders = new Map<string, { label: string; mine: boolean; tasks: Task[] }>();
      for (const t of tasks) {
        if (!t.claim || claimMinutesLeft(t.claim, now) === 0) {
          free.push(t);
          continue;
        }
        const key = `claim:${t.claim.person.id}:${t.claim.app}`;
        const entry = holders.get(key) ?? { label: claimHolder(t.claim, meId), mine: t.claim.person.id === meId, tasks: [] };
        entry.tasks.push(t);
        holders.set(key, entry);
      }
      const held = [...holders.entries()].sort(([, a], [, b]) => Number(b.mine) - Number(a.mine) || a.label.localeCompare(b.label));
      return sections([
        ...held.map(([id, { label, tasks: list }]): [string, string, Task[]] => [id, label, list.sort(sortPressing)]),
        ["unclaimed", "Not claimed", free.sort(sortPressing)],
      ]);
    }
    case "assignee": {
      const mine: Task[] = [];
      const unassigned: Task[] = [];
      const others = new Map<string, { name: string; tasks: Task[] }>();
      for (const t of tasks) {
        if (!t.assignee) unassigned.push(t);
        else if (t.assignee.id === meId) mine.push(t);
        else {
          const entry = others.get(t.assignee.id) ?? { name: t.assignee.name, tasks: [] };
          entry.tasks.push(t);
          others.set(t.assignee.id, entry);
        }
      }
      const rest = [...others.entries()].sort(([, a], [, b]) => a.name.localeCompare(b.name));
      return sections([
        ["me", "Assigned to you", mine.sort(sortPressing)],
        ...rest.map(([id, { name, tasks: list }]): [string, string, Task[]] => [`person:${id}`, name, list.sort(sortPressing)]),
        ["unassigned", "Unassigned", unassigned.sort(sortPressing)],
      ]);
    }
    case "none":
      return sections([["all", "", [...tasks].sort(byPosition)]]);
  }
}

/** Upcoming work by day: overdue first, then one section per date. */
export function groupByDay(tasks: Task[], today: string): Section[] {
  const overdue: Task[] = [];
  const days = new Map<string, Task[]>();
  for (const t of tasks) {
    if (!t.dueDate) continue;
    if (daysBetween(today, t.dueDate) < 0) overdue.push(t);
    else days.set(t.dueDate, [...(days.get(t.dueDate) ?? []), t]);
  }
  const result: Section[] = [];
  if (overdue.length) result.push({ id: "overdue", label: "Overdue", tasks: overdue.sort(chain(byDue, byPriority, byPosition)), tone: "danger" });
  for (const date of [...days.keys()].sort()) {
    const ahead = daysBetween(today, date);
    result.push({
      id: date,
      label: ahead <= 1 ? `${formatDue(date, today)} · ${formatDateLong(date, today)}` : formatDateLong(date, today),
      tasks: days.get(date)!.sort(sortPressing),
      hideDue: true,
      ...(ahead === 0 ? { tone: "accent" as const } : {}),
    });
  }
  return result;
}

/** Completed tasks, most recently finished first. */
export function sortCompleted(tasks: Task[]): Task[] {
  return [...tasks].sort((a, b) => (b.completedAt ?? b.updatedAt).localeCompare(a.completedAt ?? a.updatedAt));
}

/* ---------- Attention ---------- */

export const REASON_LABELS: Record<Reason, string> = {
  overdue: "Overdue",
  due_today: "Due today",
  reminder: "Reminder",
  due_soon: "Due soon",
  assigned: "Assigned to you",
  commented: "New comment",
  urgent: "Urgent",
  high_priority: "High priority",
};

const REASON_SECTIONS: Array<{ id: string; label: string; reasons: Reason[]; tone?: SectionTone }> = [
  { id: "overdue", label: "Overdue", reasons: ["overdue"], tone: "danger" },
  { id: "today", label: "Due today", reasons: ["due_today"], tone: "accent" },
  { id: "reminder", label: "Reminders", reasons: ["reminder"] },
  { id: "new", label: "Assigned and comments", reasons: ["assigned", "commented"] },
  { id: "priority", label: "High priority", reasons: ["urgent", "high_priority"] },
  { id: "soon", label: "Coming up", reasons: ["due_soon"] },
];

export interface AttentionSection {
  id: string;
  label: string;
  tone?: SectionTone;
  items: AttentionItem[];
}

/**
 * Sections for the home view. Each item appears once, in the section of its
 * most pressing reason (in the order above), keeping the server's order
 * within a section.
 */
export function groupAttention(items: AttentionItem[]): AttentionSection[] {
  const rank = (r: Reason) => REASON_SECTIONS.findIndex((s) => s.reasons.includes(r));
  const result = REASON_SECTIONS.map((s) => ({ id: s.id, label: s.label, ...(s.tone ? { tone: s.tone } : {}), items: [] as AttentionItem[] }));
  for (const item of items) {
    const ranks = item.reasons.map(rank).filter((i) => i >= 0);
    const index = ranks.length ? Math.min(...ranks) : REASON_SECTIONS.length - 1;
    result[index]!.items.push(item);
  }
  return result.filter((s) => s.items.length > 0);
}

/** The reasons worth showing as chips: the ones the section heading doesn't already say. */
export function extraReasons(item: AttentionItem, sectionId: string): Reason[] {
  const section = REASON_SECTIONS.find((s) => s.id === sectionId);
  // Dates show on the row, and priority on its check and flag, so neither needs a chip.
  const shownElsewhere: Reason[] = ["overdue", "due_today", "due_soon", "urgent", "high_priority"];
  return item.reasons.filter((r) => !section?.reasons.includes(r) && !shownElsewhere.includes(r));
}
