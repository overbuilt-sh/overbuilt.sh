import { Link, errorMessage, useUser } from "@overbuilt/runtime";
import { Avatar, CheckIcon, FlagIcon, InboxIcon, LockIcon, WorkingMark, cx } from "@overbuilt/ui";
import type { CSSProperties, ReactNode } from "react";
import { describeDue, dueState, formatDue } from "../lib/dates";
import { PRIORITY_LABELS, STATUS_LABELS, claimHolder, formatMinutes, isCustomColor, isOpen, type Person, type Priority, type Project, type ProjectColor, type Status, type Task } from "../lib/model";
import { useLiveClaim } from "../lib/queries";

/* The small pieces every task screen shares. Styled by tasks.css. */

/** Paints an element in a project's color (as --c): the palette's by name, a custom one as is. */
export function colorProps(color: ProjectColor): { "data-color"?: string; style?: CSSProperties } {
  return isCustomColor(color) ? { style: { "--c": color } as CSSProperties } : { "data-color": color };
}

export function ProjectDot({ color, className }: { color: ProjectColor; className?: string }) {
  return <span className={cx("tk-dot", className)} {...colorProps(color)} aria-hidden="true" />;
}

/** A project's name with its color, or the inbox icon. Links to the project unless `link` is false. */
export function ProjectLabel({ project, link = true }: { project: Pick<Project, "id" | "name" | "color" | "isInbox">; link?: boolean }) {
  const content = (
    <>
      {project.isInbox ? <InboxIcon className="tk-project-label-icon" /> : <ProjectDot color={project.color} />}
      <span>{project.isInbox ? "Inbox" : project.name}</span>
    </>
  );
  if (!link) return <span className="tk-project-label">{content}</span>;
  return (
    <Link to={project.isInbox ? "/inbox" : `/projects/${project.id}`} className="tk-project-label" data-link>
      {content}
    </Link>
  );
}

export function projectPath(project: Pick<Project, "id" | "isInbox">): string {
  return project.isInbox ? "/inbox" : `/projects/${project.id}`;
}

/** The round check that completes a task; its ring shows the priority. */
export function TaskCheck({
  done,
  priority,
  title,
  onToggle,
  size = "md",
  disabled,
}: {
  done: boolean;
  priority: Priority;
  title: string;
  onToggle: () => void;
  size?: "sm" | "md" | "lg";
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={done}
      aria-label={done ? `Mark “${title}” as not done` : `Complete “${title}”`}
      className="tk-check"
      data-priority={priority}
      data-size={size}
      disabled={disabled}
      onClick={(e) => {
        e.stopPropagation();
        onToggle();
      }}
    >
      <CheckIcon />
    </button>
  );
}

export function DueLabel({ due, today, done = false }: { due: string; today: string; done?: boolean }) {
  const state = dueState(due, today);
  return (
    <span className="tk-due" data-state={done ? undefined : state} title={describeDue(due, today)}>
      <span aria-hidden="true">{formatDue(due, today)}</span>
      <span className="ob-sr-only">{describeDue(due, today)}</span>
    </span>
  );
}

export function PriorityFlag({ priority, withLabel = false }: { priority: Priority; withLabel?: boolean }) {
  // Only what stands out gets a flag; medium and low show on the check's ring alone.
  if (priority !== "urgent" && priority !== "high" && !withLabel) return null;
  if (priority === "none") return null;
  return (
    <span className="tk-priority" data-priority={priority} title={`${PRIORITY_LABELS[priority]} priority`}>
      <FlagIcon />
      {withLabel ? <span>{PRIORITY_LABELS[priority]}</span> : <span className="ob-sr-only">{PRIORITY_LABELS[priority]} priority</span>}
    </span>
  );
}

export function StatusBadge({ status }: { status: Status }) {
  return (
    <span className="tk-status" data-status={status}>
      {STATUS_LABELS[status]}
    </span>
  );
}

/** The app working on the task while one is; else that it's blocked, or its status when that's worth saying. */
export function WorkBadge({ task }: { task: Task }) {
  const me = useUser();
  const live = useLiveClaim(task);
  if (live) {
    return (
      <span className="tk-status tk-claim" title={`${live.claim.app} is working on this for ${live.claim.person.name}. ${live.minutesLeft === null ? "No time limit." : `${formatMinutes(live.minutesLeft)} left unless it keeps going.`}`}>
        <WorkingMark />
        {claimHolder(live.claim, me.id)} is on it
      </span>
    );
  }
  if (task.openBlockers.length > 0 && isOpen(task)) {
    const n = task.openBlockers.length;
    return (
      <span className="tk-status tk-blocked" title={`Blocked by ${n} unfinished task${n === 1 ? "" : "s"}`}>
        <LockIcon />
        Blocked
      </span>
    );
  }
  return task.status === "in_progress" || task.status === "waiting" || task.status === "cancelled" ? <StatusBadge status={task.status} /> : null;
}

export function TagChip({ tag, link = true }: { tag: string; link?: boolean }) {
  if (!link) return <span className="tk-tag">#{tag}</span>;
  return (
    <Link to={`/tags/${encodeURIComponent(tag)}`} className="tk-tag" data-link onClick={(e) => e.stopPropagation()}>
      #{tag}
    </Link>
  );
}

export function PersonAvatar({ person, size = "sm", label }: { person: Person; size?: "sm" | "md"; label?: string }) {
  return (
    <span className="tk-person" title={person.name}>
      <Avatar name={person.name} size={size} label={label ?? person.name} />
    </span>
  );
}

/** A labelled count with an icon, such as subtasks 2/5 or comments 3. */
export function Count({ icon, children, label }: { icon: ReactNode; children: ReactNode; label: string }) {
  return (
    <span className="tk-count" title={label}>
      {icon}
      <span aria-hidden="true">{children}</span>
      <span className="ob-sr-only">{label}</span>
    </span>
  );
}

/** Shown for a list or detail that failed to load. */
export function LoadError({ error, retry, what = "this" }: { error: unknown; retry: () => void; what?: string }) {
  return (
    <div className="tk-load-error" role="alert">
      <p>
        <strong>Couldn't load {what}.</strong> <span className="muted">{errorMessage(error)}</span>
      </p>
      <button type="button" className="ob-button" data-variant="outline" data-size="sm" onClick={retry}>
        Try again
      </button>
    </div>
  );
}
