import { describe, expect, it } from "vitest";
import { consentProblem, initialPermissions, narrowed, toPolicies } from "./consent";

const catalog = ["identity.profile.read", "tasks.projects.read", "tasks.tasks.read", "tasks.tasks.edit"];

describe("consent", () => {
  it("starts from what the app asked for, keeping only known permissions", () => {
    expect(initialPermissions(["tasks.tasks.edit", "nope.x.y"], catalog)).toEqual(["tasks.tasks.edit"]);
    expect(initialPermissions([], catalog)).toEqual(["tasks.projects.read", "tasks.tasks.read"]);
    expect(initialPermissions(undefined, catalog)).toEqual(["tasks.projects.read", "tasks.tasks.read"]);
  });

  it("limits tasks permissions to the chosen projects, and nothing else", () => {
    expect(toPolicies(["tasks.tasks.read", "identity.profile.read"], { kind: "some", projects: ["a", "b"] })).toEqual([
      { permissions: ["tasks.tasks.read"], resources: ["tasks.project:a", "tasks.project:b"] },
      { permissions: ["identity.profile.read"], resources: ["*"] },
    ]);
    expect(toPolicies(["tasks.tasks.read"], { kind: "all" })).toEqual([{ permissions: ["tasks.tasks.read"], resources: ["*"] }]);
  });

  it("explains what's missing", () => {
    expect(consentProblem([], { kind: "all" })).toMatch(/at least one permission/);
    expect(consentProblem(["tasks.tasks.read"], { kind: "some", projects: [] })).toMatch(/project/);
    expect(consentProblem(["identity.profile.read"], { kind: "some", projects: [] })).toBeNull();
    expect(consentProblem(["tasks.tasks.read"], { kind: "all" })).toBeNull();
  });

  it("notices when the user grants less than asked", () => {
    expect(narrowed(["tasks.tasks.read", "tasks.tasks.edit"], ["tasks.tasks.read"])).toBe(true);
    expect(narrowed(["tasks.tasks.read"], ["tasks.tasks.read", "tasks.tasks.edit"])).toBe(false);
  });
});
