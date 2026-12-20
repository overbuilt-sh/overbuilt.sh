import type { Policy } from "@contracts/identity/v1/types";

/*
 * The consent page's choices, and the policies they become. Kept pure so
 * they're tested without a browser.
 */

export const ALL = "*";

export type ProjectScope = { kind: "all" } | { kind: "some"; projects: string[] };

/** Permissions to start with: what the app asked for, or, if it asked for nothing we know, reading tasks. */
export function initialPermissions(requested: string[] | undefined, catalog: string[]): string[] {
  const known = (requested ?? []).filter((id) => catalog.includes(id));
  if (known.length > 0) return known;
  return catalog.filter((id) => id.startsWith("tasks.") && id.endsWith(".read"));
}

/**
 * The policies to grant. Tasks permissions follow the project choice; others
 * (such as reading the profile) aren't about projects, so they cover everything.
 */
export function toPolicies(permissions: string[], scope: ProjectScope): Policy[] {
  const tasks = permissions.filter((id) => id.startsWith("tasks."));
  const other = permissions.filter((id) => !id.startsWith("tasks."));
  const policies: Policy[] = [];
  if (tasks.length > 0) {
    policies.push({
      permissions: tasks,
      resources: scope.kind === "all" ? [ALL] : scope.projects.map((id) => `tasks.project:${id}`),
    });
  }
  if (other.length > 0) policies.push({ permissions: other, resources: [ALL] });
  return policies;
}

/** Why the choice can't be granted yet, or null. */
export function consentProblem(permissions: string[], scope: ProjectScope): string | null {
  if (permissions.length === 0) return "Allow at least one permission, or deny access.";
  if (scope.kind === "some" && scope.projects.length === 0 && permissions.some((id) => id.startsWith("tasks."))) {
    return "Pick at least one project, or allow all projects.";
  }
  return null;
}

/** Whether the user is granting less than the app asked for. */
export function narrowed(requested: string[] | undefined, permissions: string[]): boolean {
  return (requested ?? []).some((id) => !permissions.includes(id));
}
