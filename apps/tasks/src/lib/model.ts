import type * as api from "@contracts/tasks/v1/types";

/*
 * The app's view of the tasks API. The generated types mark every field
 * optional and the server leaves out empty arrays, so responses pass through
 * these normalizers once, in the query functions, and the UI works with
 * complete values.
 */

export const STATUSES = ["todo", "in_progress", "waiting", "done", "cancelled"] as const;
export type Status = (typeof STATUSES)[number];
export const OPEN_STATUSES: readonly Status[] = ["todo", "in_progress", "waiting"];

export const STATUS_LABELS: Record<Status, string> = {
  todo: "To do",
  in_progress: "In progress",
  waiting: "Waiting",
  done: "Done",
  cancelled: "Cancelled",
};

export const PRIORITIES = ["none", "low", "medium", "high", "urgent"] as const;
export type Priority = (typeof PRIORITIES)[number];

export const PRIORITY_LABELS: Record<Priority, string> = {
  none: "No priority",
  low: "Low",
  medium: "Medium",
  high: "High",
  urgent: "Urgent",
};

/** Higher is more pressing, for sorting. */
export const PRIORITY_RANK: Record<Priority, number> = { none: 0, low: 1, medium: 2, high: 3, urgent: 4 };

export const COLORS = ["gray", "red", "orange", "amber", "green", "teal", "blue", "indigo", "violet", "pink"] as const;
/** A palette color, or a custom one as #rrggbb. */
export type ProjectColor = (typeof COLORS)[number] | `#${string}`;

export function isCustomColor(color: string): color is `#${string}` {
  return /^#[0-9a-f]{6}$/i.test(color);
}

/** A color for a new project: the first one no project uses yet (gray last), else the least used. */
export function nextColor(used: readonly ProjectColor[]): ProjectColor {
  const order: ProjectColor[] = [...COLORS.filter((c) => c !== "gray"), "gray"];
  const count = (c: ProjectColor) => used.filter((u) => u === c).length;
  return order.reduce((best, c) => (count(c) < count(best) ? c : best), order[0]!);
}

export interface Person {
  id: string;
  name: string;
  email: string;
}

export interface Link {
  url: string;
  title: string;
}

/** An AI app working on a task: no other app can change it until this expires. */
export interface Claim {
  /** The app's name, e.g. "Codex". */
  app: string;
  /** Who it's acting for. */
  person: Person;
  /** Null when it lasts until the task is done. */
  expiresAt: string | null;
}

export interface Task {
  id: string;
  projectId: string;
  parentId: string | null;
  title: string;
  notes: string;
  status: Status;
  priority: Priority;
  /** YYYY-MM-DD */
  dueDate: string | null;
  tags: string[];
  links: Link[];
  assignee: Person | null;
  claim: Claim | null;
  createdBy: Person;
  reminderAt: string | null;
  snoozedUntil: string | null;
  completedAt: string | null;
  /** Who completed or cancelled it, when known. */
  completedBy: Person | null;
  subtaskCount: number;
  subtasksDone: number;
  commentCount: number;
  /** Ids of the unfinished tasks it's blocked by. */
  openBlockers: string[];
  position: number;
  createdAt: string;
  updatedAt: string;
}

export interface Project {
  id: string;
  name: string;
  description: string;
  color: ProjectColor;
  isInbox: boolean;
  role: "owner" | "member";
  memberCount: number;
  openTaskCount: number;
  archived: boolean;
  /** The workspace it's grouped in, for the viewer; null at the top level. */
  workspaceId: string | null;
  createdAt: string;
}

export interface Member {
  person: Person;
  role: "owner" | "member";
  joinedAt: string;
  /** In the project through its workspace, not invited to it. */
  viaWorkspace: boolean;
}

export interface Workspace {
  id: string;
  name: string;
  role: "owner" | "member";
  memberCount: number;
  createdAt: string;
}

export interface WorkspaceDetail {
  workspace: Workspace;
  members: Member[];
  invitations: Invitation[];
}

/** How far someone is in getting an AI app to work on their tasks. */
export interface FirstSteps {
  /** The first app they connected. */
  app: string | null;
  connected: boolean;
  added: boolean;
  claimed: boolean;
  claimedTaskId: string | null;
  /** Here for someone else's project, with none of their own. */
  joined: boolean;
  /** Finished or skipped. */
  closed: boolean;
}

export interface Invitation {
  id: string;
  /** To a project, or to a workspace and every project in it. */
  kind: "project" | "workspace";
  projectId: string;
  /** The project's or workspace's name. */
  projectName: string;
  email: string;
  invitedBy: Person;
  createdAt: string;
  /** When it was last emailed, or that was tried. */
  emailedAt: string;
  /** The last email didn't go out; the invitation still stands. */
  emailFailed: boolean;
}

export interface ProjectDetail {
  project: Project;
  members: Member[];
  invitations: Invitation[];
}

export interface TaskDetail {
  task: Task;
  subtasks: Task[];
  /** Every task it's blocked by, finished ones last. */
  blockedBy: Task[];
  /** The tasks it blocks. */
  blocks: Task[];
  project: Project;
}

export interface Comment {
  id: string;
  taskId: string;
  author: Person;
  body: string;
  createdAt: string;
  editedAt: string | null;
}

export interface Activity {
  id: string;
  projectId: string;
  taskId: string | null;
  actor: Person;
  kind: string;
  summary: string;
  createdAt: string;
}

export const REASONS = ["overdue", "due_today", "reminder", "due_soon", "assigned", "commented", "urgent", "high_priority"] as const;
export type Reason = (typeof REASONS)[number];

export interface AttentionItem {
  task: Task;
  reasons: Reason[];
}

export interface Attention {
  items: AttentionItem[];
  invitations: Invitation[];
  unread: number;
}

export interface Notification {
  id: string;
  kind: string;
  title: string;
  body: string;
  taskId: string | null;
  projectId: string | null;
  actor: Person | null;
  read: boolean;
  createdAt: string;
}

export interface Tag {
  name: string;
  openCount: number;
}

/* ---------- Normalizers ---------- */

function oneOf<T extends string>(values: readonly T[], value: string | undefined, fallback: T): T {
  return (values as readonly string[]).includes(value ?? "") ? (value as T) : fallback;
}

export function person(p: api.Person | null | undefined): Person {
  const email = p?.email ?? "";
  return { id: p?.id ?? "", name: p?.displayName || email || "Someone", email };
}

export function task(t: api.Task): Task {
  return {
    id: t.id ?? "",
    projectId: t.projectId ?? "",
    parentId: t.parentId ?? null,
    title: t.title ?? "",
    notes: t.notes ?? "",
    status: oneOf(STATUSES, t.status, "todo"),
    priority: oneOf(PRIORITIES, t.priority, "none"),
    dueDate: t.dueDate ?? null,
    tags: t.tags ?? [],
    links: (t.links ?? []).map((l) => ({ url: l.url ?? "", title: l.title ?? "" })),
    assignee: t.assignee ? person(t.assignee) : null,
    claim: t.claim ? { app: t.claim.app || "An app", person: person(t.claim.person), expiresAt: t.claim.expiresAt ?? null } : null,
    createdBy: person(t.createdBy),
    reminderAt: t.reminderAt ?? null,
    snoozedUntil: t.snoozedUntil ?? null,
    completedAt: t.completedAt ?? null,
    completedBy: t.completedBy ? person(t.completedBy) : null,
    subtaskCount: t.subtaskCount ?? 0,
    subtasksDone: t.subtasksDone ?? 0,
    commentCount: t.commentCount ?? 0,
    openBlockers: t.openBlockers ?? [],
    position: t.position ?? 0,
    createdAt: t.createdAt ?? "",
    updatedAt: t.updatedAt ?? "",
  };
}

export function project(p: api.Project): Project {
  return {
    id: p.id ?? "",
    name: p.name ?? "",
    description: p.description ?? "",
    color: isCustomColor(p.color ?? "") ? (p.color!.toLowerCase() as ProjectColor) : oneOf(COLORS, p.color, "gray"),
    isInbox: p.isInbox ?? false,
    role: p.role === "owner" ? "owner" : "member",
    memberCount: p.memberCount ?? 1,
    openTaskCount: p.openTaskCount ?? 0,
    archived: p.archived ?? false,
    workspaceId: p.workspaceId || null,
    createdAt: p.createdAt ?? "",
  };
}

export function workspace(w: api.Workspace): Workspace {
  return {
    id: w.id ?? "",
    name: w.name ?? "",
    role: w.role === "owner" ? "owner" : "member",
    memberCount: w.memberCount ?? 1,
    createdAt: w.createdAt ?? "",
  };
}

export function workspaceInvitation(i: api.WorkspaceInvitation): Invitation {
  return {
    id: i.id ?? "",
    kind: "workspace",
    projectId: i.workspaceId ?? "",
    projectName: i.workspaceName ?? "",
    email: i.email ?? "",
    invitedBy: person(i.invitedBy),
    createdAt: i.createdAt ?? "",
    emailedAt: i.emailedAt ?? i.createdAt ?? "",
    emailFailed: i.emailFailed ?? false,
  };
}

export function workspaceDetail(d: api.WorkspaceDetail): WorkspaceDetail {
  return {
    workspace: workspace(d.workspace ?? {}),
    members: (d.members ?? []).map((m) => ({ person: person(m.person), role: m.role === "owner" ? "owner" : "member", joinedAt: m.joinedAt ?? "", viaWorkspace: false })),
    invitations: (d.invitations ?? []).map(workspaceInvitation),
  };
}

export function firstSteps(s: api.FirstSteps): FirstSteps {
  const claimed = Boolean(s.claimedAt);
  return {
    app: s.app ?? null,
    connected: Boolean(s.connectedAt),
    // An app that's working on a task has something to work on, whoever added it.
    added: claimed || Boolean(s.addedAt),
    claimed,
    claimedTaskId: s.claimedTaskId ?? null,
    joined: s.joined ?? false,
    closed: s.closed ?? false,
  };
}

export function invitation(i: api.Invitation): Invitation {
  return {
    id: i.id ?? "",
    kind: "project",
    projectId: i.projectId ?? "",
    projectName: i.projectName ?? "",
    email: i.email ?? "",
    invitedBy: person(i.invitedBy),
    createdAt: i.createdAt ?? "",
    emailedAt: i.emailedAt ?? i.createdAt ?? "",
    emailFailed: i.emailFailed ?? false,
  };
}

export function projectDetail(d: api.ProjectDetail): ProjectDetail {
  return {
    project: project(d.project ?? {}),
    members: (d.members ?? []).map((m) => ({
      person: person(m.person),
      role: m.role === "owner" ? "owner" : "member",
      joinedAt: m.joinedAt ?? "",
      viaWorkspace: m.viaWorkspace ?? false,
    })),
    invitations: (d.invitations ?? []).map(invitation),
  };
}

export function taskDetail(d: api.TaskDetail): TaskDetail {
  return { task: task(d.task ?? ({} as api.Task)), subtasks: (d.subtasks ?? []).map(task), blockedBy: (d.blockedBy ?? []).map(task), blocks: (d.blocks ?? []).map(task), project: project(d.project ?? {}) };
}

export function comment(c: api.Comment): Comment {
  return {
    id: c.id ?? "",
    taskId: c.taskId ?? "",
    author: person(c.author),
    body: c.body ?? "",
    createdAt: c.createdAt ?? "",
    editedAt: c.editedAt ?? null,
  };
}

export function activity(a: api.Activity): Activity {
  return {
    id: a.id ?? "",
    projectId: a.projectId ?? "",
    taskId: a.taskId ?? null,
    actor: person(a.actor),
    kind: a.kind ?? "",
    summary: a.summary ?? "",
    createdAt: a.createdAt ?? "",
  };
}

export function attention(a: api.Attention): Attention {
  return {
    items: (a.items ?? []).map((item) => ({
      task: task(item.task ?? ({} as api.Task)),
      reasons: (item.reasons ?? []).filter((r): r is Reason => (REASONS as readonly string[]).includes(r)),
    })),
    invitations: (a.invitations ?? []).map(invitation),
    unread: a.unreadNotifications ?? 0,
  };
}

export function notification(n: api.Notification): Notification {
  return {
    id: n.id ?? "",
    kind: n.kind ?? "",
    title: n.title ?? "",
    body: n.body ?? "",
    taskId: n.taskId ?? null,
    projectId: n.projectId ?? null,
    actor: n.actor ? person(n.actor) : null,
    read: n.read ?? false,
    createdAt: n.createdAt ?? "",
  };
}

export function isOpen(t: Pick<Task, "status">): boolean {
  return (OPEN_STATUSES as readonly string[]).includes(t.status);
}

/** Whose app has the task: "Your opencode", or "Sam's opencode" for someone else's. */
export function claimHolder(claim: Pick<Claim, "app" | "person">, viewerId: string | undefined): string {
  if (claim.person.id === viewerId) return `Your ${claim.app}`;
  const first = claim.person.name.trim().split(/[\s@]/)[0] || "Someone";
  return `${first}'s ${claim.app}`;
}

/** Whole minutes until a claim runs out, rounded up; 0 once it has, null if it has no time limit. */
export function claimMinutesLeft(claim: Pick<Claim, "expiresAt">, now: number): number | null {
  if (!claim.expiresAt) return null;
  return Math.max(0, Math.ceil((new Date(claim.expiresAt).getTime() - now) / 60_000));
}

/** "12 min", "2 hr" or "1 hr 5 min". */
export function formatMinutes(minutes: number): string {
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return [hours ? `${hours} hr` : "", rest || !hours ? `${rest} min` : ""].filter(Boolean).join(" ");
}

/** Tags as the server stores them: lower case, letters, digits, "-" and "_". */
export function normalizeTag(raw: string): string {
  return raw
    .trim()
    .replace(/^#/, "")
    .toLowerCase()
    .replace(/\s+/g, "-")
    .replace(/[^\p{L}\p{N}_-]/gu, "");
}
