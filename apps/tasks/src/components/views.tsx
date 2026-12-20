import { setSearchParams, useSearchParams, useUser } from "@overbuilt/runtime";
import { CheckCircleIcon, EmptyState, Select, Switch } from "@overbuilt/ui";
import { useCallback, useId, useMemo, type ReactNode } from "react";
import { GROUP_BY_LABELS, groupTasks, isGroupBy, sortCompleted, type GroupBy } from "../lib/grouping";
import type { Project, Task } from "../lib/model";
import { useProjects, useTaskList, useToday } from "../lib/queries";
import { LoadError } from "./atoms";
import { QuickAdd } from "./QuickAdd";
import { CompletedSection, TaskList, TaskListSkeleton } from "./TaskList";
import { TaskSheet } from "./TaskSheet";

/** Finds a task's project from the (cached) project list, for rows in lists that span projects. */
export function useProjectLookup(): (task: Task) => Project | undefined {
  const projects = useProjects({ includeArchived: true });
  const byId = useMemo(() => new Map((projects.data ?? []).map((p) => [p.id, p])), [projects.data]);
  return useCallback((task: Task) => byId.get(task.projectId), [byId]);
}

/** Grouping and "show completed", kept in the URL so a view can be shared and survives reloads. */
export function useListOptions(defaultGroup: GroupBy = "due") {
  const query = useSearchParams();
  const group = query.get("group");
  return {
    groupBy: isGroupBy(group) ? group : defaultGroup,
    showDone: query.get("done") === "1",
    setGroupBy: (g: GroupBy) => setSearchParams({ group: g === defaultGroup ? null : g }),
    setShowDone: (on: boolean) => setSearchParams({ done: on ? "1" : null }),
  };
}

export function ListToolbar({ options, count, groups = ["due", "priority", "status", "assignee", "none"], extra }: {
  options: ReturnType<typeof useListOptions>;
  count?: number | undefined;
  groups?: GroupBy[];
  extra?: ReactNode;
}) {
  const id = useId();
  return (
    <div className="tk-toolbar">
      <p className="tk-toolbar-count" aria-live="polite">
        {count === undefined ? "\u00a0" : `${count} open task${count === 1 ? "" : "s"}`}
      </p>
      <div className="tk-toolbar-controls">
        {extra}
        <label className="tk-toolbar-group" htmlFor={`${id}-group`}>
          <span>Group</span>
          <Select id={`${id}-group`} value={options.groupBy} onChange={(e) => options.setGroupBy(e.currentTarget.value as GroupBy)}>
            {groups.map((g) => (
              <option key={g} value={g}>
                {GROUP_BY_LABELS[g]}
              </option>
            ))}
          </Select>
        </label>
        <Switch label="Show completed" checked={options.showDone} onCheckedChange={options.setShowDone} />
      </div>
    </div>
  );
}

/** A project's (or the inbox's) tasks: quick add, grouped open tasks, completed on request, and the task panel. */
export function ProjectTaskView({ project, emptyHint }: { project: Project; emptyHint?: ReactNode }) {
  const me = useUser();
  const today = useToday();
  const options = useListOptions(project.isInbox ? "due" : "due");
  const open = useTaskList({ projectId: project.id, limit: 500 });
  const done = useTaskList({ projectId: project.id, status: "done,cancelled", limit: 100 }, { enabled: options.showDone });
  const sections = useMemo(() => groupTasks(open.data ?? [], options.groupBy, today, me.id), [open.data, options.groupBy, today, me.id]);
  const groups: GroupBy[] = project.memberCount > 1 ? ["due", "priority", "status", "assignee", "none"] : ["due", "priority", "status", "none"];

  return (
    <>
      <QuickAdd projectId={project.id} placeholder={project.isInbox ? "Add a task to your inbox" : `Add a task to ${project.name}`} />
      <ListToolbar options={options} count={open.data?.length} groups={groups} />
      {open.isLoading ? (
        <TaskListSkeleton />
      ) : open.isError ? (
        <LoadError error={open.error} retry={() => void open.refetch()} what="tasks" />
      ) : sections.length === 0 ? (
        <EmptyState
          icon={<CheckCircleIcon />}
          title={project.isInbox ? "Inbox zero" : "No open tasks"}
          description={emptyHint ?? "Add one above. Press Enter to save it."}
        />
      ) : (
        <TaskList sections={sections} />
      )}
      {options.showDone ? <CompletedSection tasks={sortCompleted(done.data ?? [])} loading={done.isLoading} /> : null}
      <TaskSheet />
    </>
  );
}
