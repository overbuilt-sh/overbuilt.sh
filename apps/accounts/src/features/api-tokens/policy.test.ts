import { describe, expect, it } from "vitest";
import { expiryDate, groupPermissions, resourceSummary, resourceTypes, RESOURCE_ID, toPolicies, validateDraft, type PolicyDraft } from "./policy";

const now = new Date("2026-12-20T12:00:00Z");
const draft = (over: Partial<PolicyDraft> = {}): PolicyDraft => ({ key: 1, permissions: ["tasks.tasks.read"], scope: "all", resources: [], ...over });

describe("token policy builder", () => {
  it("groups permissions by service", () => {
    const groups = groupPermissions([
      { id: "identity.profile.read", service: "identity", name: "Profile: read" },
      { id: "tasks.tasks.read", service: "tasks", name: "Tasks: read" },
      { id: "tasks.tasks.edit", service: "tasks", name: "Tasks: edit" },
    ]);
    expect(groups.map((g) => [g.label, g.permissions.length])).toEqual([
      ["Identity", 1],
      ["Tasks", 2],
    ]);
  });

  it("derives resource types from permissions", () => {
    expect(resourceTypes(["tasks.projects.read", "tasks.projects.edit", "tasks.tasks.read", "identity.profile.read"])).toEqual([
      "tasks.project",
      "tasks.task",
      "identity.profile",
    ]);
  });

  it("validates resource ids like identity does", () => {
    expect(RESOURCE_ID.test("tasks.project:0193abc-DEF_1")).toBe(true);
    expect(RESOURCE_ID.test("tasks.project:")).toBe(false);
    expect(RESOURCE_ID.test("Tasks.project:1")).toBe(false);
    expect(RESOURCE_ID.test("tasks:1")).toBe(false);
  });

  it("computes expiry from presets", () => {
    expect(expiryDate("never", "", now)).toBeNull();
    expect(expiryDate("7", "", now)?.toISOString()).toBe("2026-12-27T12:00:00.000Z");
    expect(expiryDate("custom", "", now)).toBeNull();
  });

  it("reports what's missing", () => {
    expect(validateDraft("", [draft({ permissions: [] }), draft({ key: 2, scope: "specific" })], "custom", "2020-01-01T00:00", now)).toEqual({
      name: "Give the token a name, so you can recognize it later.",
      expiry: "Pick a time in the future.",
      policies: {
        1: { permissions: "Choose at least one permission." },
        2: { resources: "Add at least one resource, or choose All resources." },
      },
    });
    expect(validateDraft("ci", [draft()], "30", "", now)).toBeNull();
  });

  it("builds the policies identity expects", () => {
    expect(toPolicies([draft(), draft({ scope: "specific", resources: ["tasks.project:1"] })])).toEqual([
      { permissions: ["tasks.tasks.read"], resources: ["*"] },
      { permissions: ["tasks.tasks.read"], resources: ["tasks.project:1"] },
    ]);
  });

  it("summarizes resources", () => {
    expect(resourceSummary([{ permissions: [], resources: ["*"] }])).toBe("All resources");
    expect(resourceSummary([{ permissions: [], resources: ["a:1"] }, { permissions: [], resources: ["a:1", "a:2"] }])).toBe("2 resources");
    expect(resourceSummary([{ permissions: [], resources: ["a:1"] }, { permissions: [], resources: ["*"] }])).toBe("All resources or 1 resource, by policy");
    expect(resourceSummary([{ permissions: [], resources: ["tasks.project:a", "tasks.project:b"] }])).toBe("2 projects");
  });
});
