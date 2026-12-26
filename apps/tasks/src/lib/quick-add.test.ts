import { describe, expect, it } from "vitest";
import { project, task } from "./model";
import { parseQuickAdd } from "./quick-add";

const today = "2026-12-20"; // a Sunday

describe("parseQuickAdd", () => {
  it("keeps plain text as the title", () => {
    expect(parseQuickAdd("  Buy   milk ", today)).toEqual({ title: "Buy milk", tags: [] });
  });

  it("reads tags, priority and a due date anywhere in the line", () => {
    expect(parseQuickAdd("Send the deck @fri !high #Q1 #design #q1", today)).toEqual({
      title: "Send the deck",
      tags: ["q1", "design"],
      priority: "high",
      dueDate: "2026-12-25",
    });
    expect(parseQuickAdd("!1 Fix prod @today", today)).toMatchObject({ title: "Fix prod", priority: "urgent", dueDate: today });
    expect(parseQuickAdd("Call @tomorrow", today).dueDate).toBe("2026-12-21");
    expect(parseQuickAdd("Plan @nextweek", today).dueDate).toBe("2026-12-21");
    expect(parseQuickAdd("Renew @2027-03-01", today).dueDate).toBe("2027-03-01");
  });

  it("treats a weekday as the next one, today included", () => {
    expect(parseQuickAdd("x @sunday", today).dueDate).toBe(today);
    expect(parseQuickAdd("x @mon", today).dueDate).toBe("2026-12-21");
    expect(parseQuickAdd("x @frid", today).dueDate).toBe("2026-12-25");
  });

  it("leaves tokens it doesn't understand in the title", () => {
    expect(parseQuickAdd("Meet @lunch !soon # C#", today)).toEqual({ title: "Meet @lunch !soon # C#", tags: [] });
    expect(parseQuickAdd("x @fridays", today).title).toBe("x @fridays");
  });

  it("can leave the title empty, which the caller rejects", () => {
    expect(parseQuickAdd("#tag !low", today).title).toBe("");
  });
});

describe("normalizers", () => {
  it("fill in what the server leaves out", () => {
    const t = task({ id: "t1", title: "x", parentId: null, dueDate: null, assignee: null, claim: null, reminderAt: null, snoozedUntil: null, completedAt: null, completedBy: null });
    expect(t.tags).toEqual([]);
    expect(t.links).toEqual([]);
    expect(t.status).toBe("todo");
    expect(t.priority).toBe("none");
    expect(t.createdBy.name).toBe("Someone");
  });

  it("guard against values outside the contract's lists", () => {
    expect(task({ status: "later", priority: "max" } as never)).toMatchObject({ status: "todo", priority: "none" });
    expect(project({ color: "chartreuse", role: "admin" }).color).toBe("gray");
    expect(project({ role: "owner" }).role).toBe("owner");
  });
});
