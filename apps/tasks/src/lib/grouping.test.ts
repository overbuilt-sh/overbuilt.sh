import { describe, expect, it } from "vitest";
import { extraReasons, groupAttention, groupByDay, groupTasks, sortCompleted } from "./grouping";
import { task, type AttentionItem, type Task } from "./model";

const today = "2026-12-20";
let n = 0;

function t(fields: Partial<Task> & { title: string }): Task {
  n += 1;
  return {
    ...task({ id: `t${n}`, title: fields.title, position: n, createdAt: `2026-12-01T00:00:0${n % 10}Z` } as never),
    ...fields,
  };
}

const titles = (tasks: Task[]) => tasks.map((x) => x.title);

describe("groupTasks by due date", () => {
  const tasks = [
    t({ title: "no date, low", priority: "low" }),
    t({ title: "overdue 2", dueDate: "2026-12-18" }),
    t({ title: "overdue 1", dueDate: "2026-12-15" }),
    t({ title: "today, none", dueDate: today }),
    t({ title: "today, urgent", dueDate: today, priority: "urgent" }),
    t({ title: "tomorrow", dueDate: "2026-12-21" }),
    t({ title: "friday", dueDate: "2026-12-25" }),
    t({ title: "next month", dueDate: "2027-01-20" }),
    t({ title: "no date, high", priority: "high" }),
  ];

  it("buckets by how close the date is and leaves out empty buckets", () => {
    const sections = groupTasks(tasks, "due", today);
    expect(sections.map((s) => s.id)).toEqual(["overdue", "today", "tomorrow", "soon", "later", "none"]);
    expect(sections[0]!.tone).toBe("danger");
    expect(sections.filter((s) => s.hideDue).map((s) => s.id)).toEqual(["today", "tomorrow"]);
    expect(groupTasks([tasks[0]!], "due", today).map((s) => s.label)).toEqual(["No date"]);
  });

  it("orders overdue by date and today by priority", () => {
    const sections = groupTasks(tasks, "due", today);
    expect(titles(sections[0]!.tasks)).toEqual(["overdue 1", "overdue 2"]);
    expect(titles(sections[1]!.tasks)).toEqual(["today, urgent", "today, none"]);
    expect(titles(sections[5]!.tasks)).toEqual(["no date, high", "no date, low"]);
  });
});

describe("groupTasks by other fields", () => {
  const me = { id: "me", name: "Maya", email: "maya@example.com" };
  const sam = { id: "sam", name: "Sam", email: "sam@example.com" };
  const tasks = [
    t({ title: "a", priority: "urgent", status: "waiting" }),
    t({ title: "b", priority: "low", assignee: sam, status: "in_progress" }),
    t({ title: "c", priority: "low", assignee: me, dueDate: "2026-12-22" }),
    t({ title: "d", priority: "low", assignee: me, dueDate: "2026-12-21" }),
  ];

  it("puts the highest priority first, soonest first within one", () => {
    const sections = groupTasks(tasks, "priority", today);
    expect(sections.map((s) => s.label)).toEqual(["Urgent", "Low"]);
    expect(titles(sections[1]!.tasks)).toEqual(["d", "c", "b"]);
  });

  it("puts in-progress work first when grouping by status", () => {
    expect(groupTasks(tasks, "status", today).map((s) => s.id)).toEqual(["in_progress", "todo", "waiting"]);
  });

  it("puts your own tasks first and unassigned last", () => {
    const sections = groupTasks(tasks, "assignee", today, "me");
    expect(sections.map((s) => s.label)).toEqual(["Assigned to you", "Sam", "Unassigned"]);
  });

  it("groups by the app that has each task, yours first, and drops claims that ran out", () => {
    const now = Date.parse("2026-12-20T12:00:00Z");
    const claim = (app: string, person: typeof me, expiresAt: string | null) => ({ app, person, expiresAt });
    const claimed = [
      t({ title: "free" }),
      t({ title: "sam's", claim: claim("Codex", sam, "2026-12-20T12:10:00Z") }),
      t({ title: "mine, no limit", claim: claim("opencode", me, null) }),
      t({ title: "mine, urgent", priority: "urgent", claim: claim("opencode", me, "2026-12-20T12:01:00Z") }),
      t({ title: "ran out", claim: claim("Codex", sam, "2026-12-20T11:59:00Z") }),
    ];
    const sections = groupTasks(claimed, "claimed", today, "me", now);
    expect(sections.map((s) => [s.label, titles(s.tasks)])).toEqual([
      ["Your opencode", ["mine, urgent", "mine, no limit"]],
      ["Sam's Codex", ["sam's"]],
      ["Not claimed", ["free", "ran out"]],
    ]);
  });

  it("keeps the project's order without grouping", () => {
    const sections = groupTasks([...tasks].reverse(), "none", today);
    expect(sections).toHaveLength(1);
    expect(titles(sections[0]!.tasks)).toEqual(["a", "b", "c", "d"]);
  });
});

describe("groupByDay", () => {
  it("lists overdue, then each day with a date, skipping undated tasks", () => {
    const sections = groupByDay(
      [t({ title: "x", dueDate: "2026-12-22" }), t({ title: "y", dueDate: today }), t({ title: "z", dueDate: "2026-12-01" }), t({ title: "none" })],
      today,
    );
    expect(sections.map((s) => s.label)).toEqual(["Overdue", "Today · Sun, Dec 20", "Tue, Dec 22"]);
  });
});

describe("sortCompleted", () => {
  it("shows the most recently completed first", () => {
    const a = t({ title: "a", completedAt: "2026-12-19T10:00:00Z" });
    const b = t({ title: "b", completedAt: "2026-12-20T10:00:00Z" });
    expect(titles(sortCompleted([a, b]))).toEqual(["b", "a"]);
  });
});

describe("groupAttention", () => {
  const item = (title: string, reasons: AttentionItem["reasons"]): AttentionItem => ({ task: t({ title }), reasons });

  it("files each item under its most pressing reason, keeping the server's order", () => {
    const sections = groupAttention([
      item("assigned and urgent", ["assigned", "urgent"]),
      item("overdue and high", ["overdue", "high_priority"]),
      item("due soon", ["due_soon"]),
      item("today", ["due_today", "commented"]),
      item("reminder", ["reminder"]),
      item("second overdue", ["overdue"]),
    ]);
    expect(sections.map((s) => [s.id, s.items.map((i) => i.task.title)])).toEqual([
      ["overdue", ["overdue and high", "second overdue"]],
      ["today", ["today"]],
      ["reminder", ["reminder"]],
      ["new", ["assigned and urgent"]],
      ["soon", ["due soon"]],
    ]);
  });

  it("shows as chips only what the heading doesn't say", () => {
    expect(extraReasons(item("x", ["overdue", "high_priority", "assigned"]), "overdue")).toEqual(["assigned"]);
    expect(extraReasons(item("x", ["assigned", "commented", "due_soon"]), "new")).toEqual([]);
  });
});
