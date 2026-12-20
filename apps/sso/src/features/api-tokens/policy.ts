import type { Permission, Policy } from "@contracts/identity/v1/types";

/*
 * The token builder's state and the rules identity enforces, kept pure so
 * they're tested without a browser.
 */

export interface PolicyDraft {
  key: number;
  permissions: string[];
  scope: "all" | "specific";
  resources: string[];
}

export type ExpiryPreset = "never" | "7" | "30" | "90" | "custom";

export const EXPIRY_PRESETS: Array<{ value: ExpiryPreset; label: string }> = [
  { value: "never", label: "Never" },
  { value: "7", label: "7 days" },
  { value: "30", label: "30 days" },
  { value: "90", label: "90 days" },
  { value: "custom", label: "Custom date" },
];

export const ALL_RESOURCES = "*";

/** `<service>.<type>:<id>`, as identity validates it. */
export const RESOURCE_ID = /^[a-z_]+\.[a-z_]+:[A-Za-z0-9_-]+$/;

export interface PermissionGroup {
  service: string;
  label: string;
  permissions: Permission[];
}

/** Permissions grouped by service, in catalog order. */
export function groupPermissions(permissions: Permission[]): PermissionGroup[] {
  const groups = new Map<string, PermissionGroup>();
  for (const p of permissions) {
    const service = p.service ?? "other";
    let group = groups.get(service);
    if (!group) {
      group = { service, label: service.charAt(0).toUpperCase() + service.slice(1), permissions: [] };
      groups.set(service, group);
    }
    group.permissions.push(p);
  }
  return [...groups.values()];
}

/**
 * Resource types a policy can be limited to, from its permissions:
 * "tasks.projects.read" → "tasks.project".
 */
export function resourceTypes(permissionIds: string[]): string[] {
  const types = new Set<string>();
  for (const id of permissionIds) {
    const [service, resource] = id.split(".");
    if (!service || !resource) continue;
    types.add(`${service}.${resource.replace(/ies$/, "y").replace(/s$/, "")}`);
  }
  return [...types];
}

/** When a preset expires, from `now`; null for never or an unset custom date. */
export function expiryDate(preset: ExpiryPreset, custom: string, now: Date = new Date()): Date | null {
  if (preset === "never") return null;
  if (preset === "custom") {
    if (!custom) return null;
    const d = new Date(custom);
    return Number.isNaN(d.getTime()) ? null : d;
  }
  return new Date(now.getTime() + Number(preset) * 24 * 60 * 60 * 1000);
}

export interface DraftErrors {
  name?: string;
  expiry?: string;
  policies: Record<number, { permissions?: string; resources?: string }>;
}

export function validateDraft(
  name: string,
  policies: PolicyDraft[],
  preset: ExpiryPreset,
  custom: string,
  now: Date = new Date(),
): DraftErrors | null {
  const errors: DraftErrors = { policies: {} };
  let failed = false;
  if (!name.trim()) {
    errors.name = "Give the token a name, so you can recognize it later.";
    failed = true;
  } else if (name.trim().length > 80) {
    errors.name = "Use at most 80 characters.";
    failed = true;
  }
  for (const p of policies) {
    const e: { permissions?: string; resources?: string } = {};
    if (p.permissions.length === 0) e.permissions = "Choose at least one permission.";
    if (p.scope === "specific" && p.resources.length === 0) e.resources = "Add at least one resource, or choose All resources.";
    if (p.resources.length > 100) e.resources = "Use at most 100 resources.";
    if (e.permissions || e.resources) {
      errors.policies[p.key] = e;
      failed = true;
    }
  }
  if (preset === "custom") {
    const date = expiryDate(preset, custom, now);
    if (!date) {
      errors.expiry = "Pick a date and time.";
      failed = true;
    } else if (date.getTime() <= now.getTime()) {
      errors.expiry = "Pick a time in the future.";
      failed = true;
    }
  }
  return failed ? errors : null;
}

/** The policies identity expects. */
export function toPolicies(drafts: PolicyDraft[]): Policy[] {
  return drafts.map((d) => ({
    permissions: d.permissions,
    resources: d.scope === "all" ? [ALL_RESOURCES] : d.resources,
  }));
}

/** "Tasks: read, Tasks: edit" style labels for a token's permissions. */
export function permissionLabels(ids: string[], catalog: Permission[] | undefined): string[] {
  const byId = new Map((catalog ?? []).map((p) => [p.id, p.name]));
  return ids.map((id) => byId.get(id) ?? id);
}

/**
 * What a token's policies cover: "All resources", "2 resources", or, when
 * some policies are limited and others aren't, "All resources or 1 resource,
 * by policy", so a limited policy is never summarized as unlimited.
 */
export function resourceSummary(policies: Policy[] | undefined): string {
  const list = policies ?? [];
  const isAll = (p: Policy) => (p.resources ?? []).includes(ALL_RESOURCES);
  const specific = new Set(list.filter((p) => !isAll(p)).flatMap((p) => p.resources ?? []));
  const n = specific.size;
  // Name the kind when every resource is a project, the common case.
  const projects = n > 0 && [...specific].every((r) => r.startsWith("tasks.project:"));
  const noun = projects ? "project" : "resource";
  const count = `${n} ${noun}${n === 1 ? "" : "s"}`;
  if (list.length > 0 && list.every(isAll)) return "All resources";
  if (list.some(isAll)) return `All resources or ${count}, by policy`;
  return count;
}
