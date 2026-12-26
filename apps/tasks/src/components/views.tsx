import { setSearchParams, useSearchParams, useUser } from "@overbuilt/runtime";
import { PageToolbar, PageToolbarSpacer } from "@overbuilt/shell";
import { Button, CheckCircleIcon, EmptyState, Popover, PopoverRow, Segmented, SlidersIcon, Switch } from "@overbuilt/ui";
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { groupTasks, isGroupBy, sortCompleted, type GroupBy, type Section } from "../lib/grouping";
import type { Project, Task } from "../lib/model";
import { useProjects, useTaskList, useToday } from "../lib/queries";
import { LoadError } from "./atoms";
import { QuickAdd } from "./QuickAdd";
import { CompletedSection, TaskList, TaskListSkeleton } from "./TaskList";
import { TaskListBody } from "./TaskSheet";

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
    defaultGroup,
    showDone: query.get("done") === "1",
    setGroupBy: (g: GroupBy) => setSearchParams({ group: g === defaultGroup ? null : g }),
    setShowDone: (on: boolean) => setSearchParams({ done: on ? "1" : null }),
  };
}

/** Open tasks in sections. By claim, also kept current as claims run out. */
export function useSections(tasks: Task[] | undefined, groupBy: GroupBy): Section[] {
  const me = useUser();
  const today = useToday();
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (groupBy !== "claimed") return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 15_000);
    return () => clearInterval(timer);
  }, [groupBy, tasks]);
  return useMemo(() => groupTasks(tasks ?? [], groupBy, today, me.id, now), [tasks, groupBy, today, me.id, now]);
}

/** Short labels for the View popover's segmented control. */
const GROUP_SHORT: Record<GroupBy, string> = { due: "Due", priority: "Priority", status: "Status", claimed: "Claimed", assignee: "Assignee", none: "None" };

/**
 * The view bar under a list page's header: views (tabs) on the left, then the
 * open count and a View popover holding grouping and "show completed".
 */
export function ListToolbar({
  options,
  count,
  groups = ["due", "priority", "status", "claimed", "assignee", "none"],
  tabs,
  noun = "open",
}: {
  options?: ReturnType<typeof useListOptions> | undefined;
  count?: number | undefined;
  groups?: GroupBy[];
  tabs?: ReactNode;
  /** What the count counts, e.g. "open" tasks or "matching". */
  noun?: string;
}) {
  return (
    <PageToolbar label="View">
      {tabs}
      <PageToolbarSpacer />
      <p className="tk-toolbar-count" aria-live="polite">
        {count === undefined ? "\u00a0" : `${count} ${noun}`}
      </p>
      {options ? (
        <Popover
          align="end"
          label="View options"
          trigger={
            <Button variant="ghost" size="sm" className="tk-view-button">
              <SlidersIcon />
              View
              {options.showDone || options.groupBy !== options.defaultGroup ? <span className="tk-view-dot" aria-label="(changed)" /> : null}
            </Button>
          }
        >
          {groups.length > 1 ? (
            <PopoverRow label="Group by" stacked>
              <Segmented label="Group by" options={groups.map((g) => ({ value: g, label: GROUP_SHORT[g] }))} value={options.groupBy} onChange={options.setGroupBy} />
            </PopoverRow>
          ) : null}
          <PopoverRow label="Show completed">
            <Switch aria-label="Show completed" checked={options.showDone} onCheckedChange={options.setShowDone} />
          </PopoverRow>
        </Popover>
      ) : null}
    </PageToolbar>
  );
}

/** Tabs in the view bar: plain buttons, the current one marked. */
export function ViewTabs<T extends string>({ value, onChange, tabs, label }: { value: T; onChange: (v: T) => void; tabs: Array<{ value: T; label: ReactNode }>; label: string }) {
  return (
    <div className="tk-viewtabs" role="group" aria-label={label}>
      {tabs.map((t) => (
        <button key={t.value} type="button" className="tk-viewtab" aria-pressed={t.value === value} onClick={() => onChange(t.value)}>
          {t.label}
        </button>
      ))}
    </div>
  );
}

/** A project's (or the inbox's) tasks: the view bar, quick add, grouped open tasks, completed on request, and the task panel. */
export function ProjectTaskView({ project, emptyHint, tabs, intro }: { project: Project; emptyHint?: ReactNode; tabs?: ReactNode; /** Above the tasks, scrolling with them. */ intro?: ReactNode }) {
  const options = useListOptions("due");
  const open = useTaskList({ projectId: project.id, limit: 500 });
  const done = useTaskList({ projectId: project.id, status: "done,cancelled", limit: 100 }, { enabled: options.showDone });
  const sections = useSections(open.data, options.groupBy);
  const groups: GroupBy[] = project.memberCount > 1 ? ["due", "priority", "status", "claimed", "assignee", "none"] : ["due", "priority", "status", "claimed", "none"];

  return (
    <>
      <ListToolbar options={options} count={open.data?.length} groups={groups} tabs={tabs} />
      <TaskListBody top={<QuickAdd projectId={project.id} placeholder={project.isInbox ? "Add a task to your inbox" : `Add a task to ${project.name}`} variant="row" />}>
        {intro}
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
      </TaskListBody>
    </>
  );
}
