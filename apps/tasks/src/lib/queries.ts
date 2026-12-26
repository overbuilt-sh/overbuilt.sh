import { apiRequest, errorMessage, useMutation, useQuery, type UseMutationOptions } from "@overbuilt/runtime";
import { toast } from "@overbuilt/ui";
import { useEffect, useState } from "react";
import { commentsApi, homeApi, projectsApi, tasksApi, workspacesApi } from "../api";
import { localToday } from "./dates";
import * as m from "./model";

/*
 * Every read the app makes, as hooks. Keys start with "tasks"; a change
 * anywhere invalidates the whole prefix, because one edit (completing a task)
 * moves numbers on many screens at once: lists, counts, the attention view.
 */

export const TASKS_KEY = ["tasks"] as const;

export interface TaskFilter {
  projectId?: string;
  parentId?: string;
  /** Comma-separated statuses, or "all". Default: open. */
  status?: string;
  tag?: string;
  assignee?: string;
  q?: string;
  dueBefore?: string;
  limit?: number;
}

export function useProjects({ includeArchived = false }: { includeArchived?: boolean } = {}) {
  return useQuery(["tasks", "projects", { includeArchived }], async () => {
    const res = await projectsApi.listProjects(includeArchived ? { includeArchived } : {});
    return (res.projects ?? []).map(m.project);
  });
}

export function useWorkspaces() {
  return useQuery(["tasks", "workspaces"], async () => ((await workspacesApi.listWorkspaces({})).workspaces ?? []).map(m.workspace));
}

export function useWorkspace(id: string | undefined) {
  return useQuery(["tasks", "workspace", id], async () => m.workspaceDetail(await workspacesApi.getWorkspace({ id: id! })), { enabled: Boolean(id) });
}

export function useWorkspaceInvitations() {
  return useQuery(["tasks", "workspace-invitations"], async () =>
    ((await workspacesApi.listWorkspaceInvitations({})).invitations ?? []).map(m.workspaceInvitation),
  );
}

export function useProject(id: string | undefined) {
  return useQuery(["tasks", "project", id], async () => m.projectDetail(await projectsApi.getProject({ id: id! })), { enabled: Boolean(id) });
}

export function useTaskList(filter: TaskFilter, { enabled = true }: { enabled?: boolean } = {}) {
  return useQuery(
    ["tasks", "list", filter],
    async () => {
      const res = await tasksApi.listTasks(filter);
      return (res.tasks ?? []).map(m.task);
    },
    { enabled },
  );
}

export function useTask(id: string | undefined) {
  return useQuery(["tasks", "task", id], async () => m.taskDetail(await tasksApi.getTask({ id: id! })), { enabled: Boolean(id) });
}

export function useComments(taskId: string) {
  return useQuery(["tasks", "comments", taskId], async () => ((await commentsApi.listComments({ id: taskId })).comments ?? []).map(m.comment));
}

export function useTaskActivity(taskId: string, { enabled = true }: { enabled?: boolean } = {}) {
  return useQuery(["tasks", "activity", "task", taskId], async () => ((await commentsApi.taskActivity({ id: taskId })).activity ?? []).map(m.activity), {
    enabled,
  });
}

export function useProjectActivity(projectId: string, { enabled = true }: { enabled?: boolean } = {}) {
  return useQuery(
    ["tasks", "activity", "project", projectId],
    async () => ((await commentsApi.projectActivity({ id: projectId })).activity ?? []).map(m.activity),
    { enabled },
  );
}

export function useAttention() {
  const today = useToday();
  return useQuery(["tasks", "attention", today], async () => m.attention(await homeApi.attention({ today })));
}

export function useFirstSteps() {
  return useQuery(["tasks", "first-steps"], async () => m.firstSteps(await homeApi.firstSteps({})));
}

export function useNotifications() {
  return useQuery(["tasks", "notifications"], async () => {
    const res = await homeApi.listNotifications({});
    return { notifications: (res.notifications ?? []).map(m.notification), unread: res.unread ?? 0 };
  });
}

export function useTags() {
  return useQuery(["tasks", "tags"], async () => ((await tasksApi.listTags({})).tags ?? []).map((t): m.Tag => ({ name: t.name ?? "", openCount: t.openCount ?? 0 })));
}

/** A mutation that refreshes everything tasks shows once it succeeds, and toasts its error unless told otherwise. */
export function useTasksMutation<TVars = void, TData = unknown>(
  fn: (vars: TVars) => Promise<TData>,
  options: UseMutationOptions<TVars, TData> & { errorTitle?: string } = {},
) {
  const { errorTitle = "Couldn't save that", onError, ...rest } = options;
  return useMutation(fn, {
    invalidates: [TASKS_KEY],
    onError: onError ?? ((error) => toast.error(errorTitle, errorMessage(error))),
    ...rest,
  });
}

/** Today's local date, updated when the day changes while the app is open. */
export function useToday(): string {
  const [today, setToday] = useState(() => localToday());
  useEffect(() => {
    const tick = () => setToday(localToday());
    const timer = setInterval(tick, 60_000);
    document.addEventListener("visibilitychange", tick);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", tick);
    };
  }, []);
  return today;
}

/** The task's claim while it lasts, with the minutes it has left (null: no limit), kept current while on screen. */
export function useLiveClaim(task: Pick<m.Task, "claim">): { claim: m.Claim; minutesLeft: number | null } | null {
  const [now, setNow] = useState(() => Date.now());
  const { claim } = task;
  useEffect(() => {
    if (!claim) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 15_000);
    return () => clearInterval(timer);
  }, [claim]);
  const minutesLeft = claim ? m.claimMinutesLeft(claim, now) : 0;
  return claim && minutesLeft !== 0 ? { claim, minutesLeft } : null;
}

/** Changes to a task, sent as a PATCH; null clears a field. */
export type TaskPatch = Partial<{
  title: string;
  notes: string;
  status: m.Status;
  priority: m.Priority;
  dueDate: string | null;
  assigneeId: string | null;
  reminderAt: string | null;
  snoozedUntil: string | null;
  projectId: string;
  position: number;
}>;

export function updateTask(id: string, patch: TaskPatch) {
  return tasksApi.updateTask({ id, ...patch }).then(m.task);
}

/** The largest file the api takes. */
export const MAX_UPLOAD_BYTES = 25 * 1024 * 1024;

/**
 * Adds a file to a task and resolves to the Markdown that shows it (an
 * image) or links to it (anything else). Only people who can see the task
 * can open it. The upload is the raw file, which generated clients can't send.
 */
export async function uploadFile(taskId: string, file: File): Promise<string> {
  const uploaded = await apiRequest<{ markdown: string }>({
    method: "POST",
    path: "/tasks/v1/uploads",
    query: { task_id: taskId, name: file.name || "file" },
    body: file,
  });
  return uploaded.markdown;
}
