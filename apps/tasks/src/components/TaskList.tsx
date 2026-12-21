import { Link, useLocation, useSearchParams } from "@overbuilt/runtime";
import { AlarmClockIcon, BellIcon, ChevronDownIcon, MessageIcon, SubtasksIcon, Skeleton, cx, toast } from "@overbuilt/ui";
import { useState, type ReactNode } from "react";
import { formatMoment } from "../lib/dates";
import type { Section } from "../lib/grouping";
import { isOpen, type Project, type Status, type Task } from "../lib/model";
import { updateTask, useTasksMutation, useToday } from "../lib/queries";
import { Count, DueLabel, PersonAvatar, PriorityFlag, ProjectLabel, StatusBadge, TagChip, TaskCheck } from "./atoms";

/** The current URL with ?task=<id>, so opening a task is a history entry and Back closes it. */
export function useTaskHref(): (taskId: string) => string {
  const { pathname, search } = useLocation();
  return (taskId: string) => {
    const params = new URLSearchParams(search);
    params.set("task", taskId);
    return `${pathname}?${params.toString()}`;
  };
}

/**
 * Completes or reopens a task. The check shows at once; the request waits a
 * moment so the row doesn't vanish mid-click, and the toast offers Undo.
 */
export function useToggleDone() {
  const [pending, setPending] = useState<Record<string, boolean>>({});
  const mutation = useTasksMutation(({ id, status }: { id: string; status: Status; title: string }) => updateTask(id, { status }), {
    errorTitle: "Couldn't update the task",
  });
  const toggle = (task: Task) => {
    const done = isOpen(task);
    setPending((p) => ({ ...p, [task.id]: done }));
    const previous = task.status;
    window.setTimeout(() => {
      mutation
        .mutateAsync({ id: task.id, status: done ? "done" : "todo", title: task.title })
        .then(() => {
          if (done) {
            toast({
              title: "Completed",
              description: `“${task.title}”`,
              action: { label: "Undo", onClick: () => mutation.mutate({ id: task.id, status: previous, title: task.title }) },
            });
          }
        })
        .catch(() => undefined)
        .finally(() => setPending(({ [task.id]: _, ...rest }) => rest));
    }, 280);
  };
  /** Whether a task shows as done, counting a click that's still on its way. */
  const shownDone = (task: Task) => pending[task.id] ?? !isOpen(task);
  return { toggle, shownDone };
}

export interface TaskRowProps {
  task: Task;
  /** Show which project the task is in (lists that span projects). */
  project?: Pick<Project, "id" | "name" | "color" | "isInbox"> | undefined;
  /** Extra chips, such as why a task needs attention. */
  chips?: ReactNode;
  done: boolean;
  onToggle: () => void;
  href: string;
  /** Leave out the due date when the section heading already says it (but still flag it overdue). */
  hideDue?: boolean | undefined;
}

export function TaskRow({ task, project, chips, done, onToggle, href, hideDue }: TaskRowProps) {
  const today = useToday();
  const snoozed = task.snoozedUntil && new Date(task.snoozedUntil).getTime() > Date.now();
  const reminder = task.reminderAt && new Date(task.reminderAt).getTime() > Date.now();
  const current = useSearchParams().get("task") === task.id;
  return (
    <li className="tk-row" data-done={done || undefined} data-current={current || undefined}>
      <TaskCheck done={done} priority={task.priority} title={task.title} onToggle={onToggle} />
      <Link to={href} className="tk-row-main">
        <span className="tk-row-title">{task.title}</span>
        <span className="tk-row-meta">
          {chips}
          {task.status === "in_progress" || task.status === "waiting" || task.status === "cancelled" ? <StatusBadge status={task.status} /> : null}
          {task.dueDate && !hideDue ? <DueLabel due={task.dueDate} today={today} done={done} /> : null}
          <PriorityFlag priority={task.priority} />
          {project ? <ProjectLabel project={project} link={false} /> : null}
          {task.tags.map((tag) => (
            <TagChip key={tag} tag={tag} link={false} />
          ))}
          {task.subtaskCount > 0 ? (
            <Count icon={<SubtasksIcon />} label={`${task.subtasksDone} of ${task.subtaskCount} subtasks done`}>
              {task.subtasksDone}/{task.subtaskCount}
            </Count>
          ) : null}
          {task.commentCount > 0 ? (
            <Count icon={<MessageIcon />} label={`${task.commentCount} comment${task.commentCount === 1 ? "" : "s"}`}>
              {task.commentCount}
            </Count>
          ) : null}
          {snoozed ? (
            <Count icon={<AlarmClockIcon />} label={`Snoozed until ${formatMoment(task.snoozedUntil!)}`}>
              {formatMoment(task.snoozedUntil!)}
            </Count>
          ) : reminder ? (
            <Count icon={<BellIcon />} label={`Reminder ${formatMoment(task.reminderAt!)}`}>
              {formatMoment(task.reminderAt!)}
            </Count>
          ) : null}
        </span>
      </Link>
      {task.assignee ? <PersonAvatar person={task.assignee} label={`Assigned to ${task.assignee.name}`} /> : <span className="tk-row-noassignee" />}
    </li>
  );
}

export interface TaskListProps {
  sections: Section[];
  /** Look up a task's project, to label rows in lists that span projects. */
  projectOf?: (task: Task) => Project | undefined;
  /** Chips per task, e.g. attention reasons. */
  chipsFor?: (task: Task) => ReactNode;
  className?: string;
}

/** Sections of task rows. A section without a label renders as a plain list. */
export function TaskList({ sections, projectOf, chipsFor, className }: TaskListProps) {
  const href = useTaskHref();
  const { toggle, shownDone } = useToggleDone();
  return (
    <div className={cx("tk-list", className)}>
      {sections.map((section) => (
        <section key={section.id} className="tk-section" aria-label={section.label || "Tasks"}>
          {section.label ? (
            <h2 className="tk-section-title" data-tone={section.tone}>
              {section.label}
              <span className="tk-section-count">{section.tasks.length}</span>
            </h2>
          ) : null}
          <ul className="tk-rows">
            {section.tasks.map((task) => (
              <TaskRow
                key={task.id}
                task={task}
                project={projectOf?.(task)}
                chips={chipsFor?.(task)}
                done={shownDone(task)}
                onToggle={() => toggle(task)}
                href={href(task.id)}
                hideDue={section.hideDue}
              />
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}

/** Completed tasks, folded away until asked for. */
export function CompletedSection({ tasks, loading, projectOf }: { tasks: Task[]; loading: boolean; projectOf?: (task: Task) => Project | undefined }) {
  const [open, setOpen] = useState(true);
  return (
    <section className="tk-section tk-completed" aria-label="Completed">
      <h2 className="tk-section-title">
        <button type="button" className="tk-section-toggle" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
          <ChevronDownIcon data-open={open || undefined} />
          Completed
          <span className="tk-section-count">{loading ? "…" : tasks.length}</span>
        </button>
      </h2>
      {open ? (
        loading ? (
          <TaskListSkeleton rows={2} />
        ) : tasks.length === 0 ? (
          <p className="tk-quiet">Nothing completed yet.</p>
        ) : (
          <TaskList sections={[{ id: "done", label: "", tasks }]} {...(projectOf ? { projectOf } : {})} />
        )
      ) : null}
    </section>
  );
}

export function TaskListSkeleton({ rows = 5 }: { rows?: number }) {
  return (
    <ul className="tk-rows" aria-hidden="true">
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} className="tk-row tk-row-skeleton">
          <Skeleton width="1.125rem" height="1.125rem" radius="9999px" />
          <span style={{ display: "grid", gap: 6, flex: 1 }}>
            <Skeleton width={`${40 + ((i * 17) % 40)}%`} height="0.875rem" />
            <Skeleton width={`${20 + ((i * 11) % 20)}%`} height="0.625rem" />
          </span>
        </li>
      ))}
    </ul>
  );
}
