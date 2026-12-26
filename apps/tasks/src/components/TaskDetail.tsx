import { Link, errorMessage, errorStatus, formatDateTime, formatRelative, navigate, useLocation, useQueryClient, useUser } from "@overbuilt/runtime";
import {
  AlarmClockIcon,
  ArrowUpIcon,
  ArrowUpRightIcon,
  Avatar,
  Button,
  CheckIcon,
  ChevronRightIcon,
  ConfirmDialog,
  CopyIcon,
  DropdownMenu,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  EmptyState,
  ExternalLinkIcon,
  Input,
  LockIcon,
  MoreHorizontalIcon,
  PencilIcon,
  PlusIcon,
  SearchIcon,
  Select,
  Skeleton,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
  TagInput,
  TrashIcon,
  WorkingMark,
  XIcon,
  copyText,
  toast,
} from "@overbuilt/ui";
import { useEffect, useId, useRef, useState, type FormEvent, type MouseEvent, type ReactNode } from "react";
import { commentsApi, tasksApi } from "../api";
import { dueState, formatDueDetail, formatMoment, fromDateTimeLocal, isISODate, localToday, snoozePresets, toDateTimeLocal } from "../lib/dates";
import { PRIORITIES, PRIORITY_LABELS, STATUSES, STATUS_LABELS, claimHolder, formatMinutes, isOpen, normalizeTag, type Link as TaskLink, type Priority, type Status, type Task, type TaskDetail as Detail } from "../lib/model";
import { TASKS_KEY, updateTask, uploadFile, useComments, useLiveClaim, useProject, useProjects, useTask, useTaskActivity, useTaskList, useTasksMutation, type TaskPatch } from "../lib/queries";
import { Favicon } from "./Favicon";
import { LoadError, ProjectLabel, TaskCheck, WorkBadge } from "./atoms";
import { Markdown, MarkdownInput } from "./Markdown";
import { QuickAdd } from "./QuickAdd";
import { useToggleDone } from "./TaskList";

export interface TaskDetailProps {
  taskId: string;
  /** "pane" beside a list, "sheet" over it on narrow screens, "page" at /tasks/:id. */
  variant: "pane" | "sheet" | "page";
  onClose?: () => void;
  /** Where a subtask or parent opens: the sheet keeps ?task=, the page goes to /tasks/:id. */
  hrefFor: (taskId: string) => string;
}

export function TaskDetail({ taskId, variant, onClose, hrefFor }: TaskDetailProps) {
  const query = useTask(taskId);
  if (query.isLoading) return <DetailSkeleton variant={variant} onClose={onClose} />;
  if (query.isError || !query.data) {
    const missing = errorStatus(query.error) === 404;
    return (
      <div className="tk-detail" data-variant={variant}>
        {onClose ? (
          <div className="tk-detail-bar">
            <span />
            <Button variant="ghost" size="icon-sm" aria-label="Close" onClick={onClose}>
              <XIcon />
            </Button>
          </div>
        ) : null}
        {missing ? (
          <EmptyState
            icon={<SearchIcon />}
            title="Task not found"
            description="It may have been deleted, or it's in a project you're not a member of."
            action={
              <Link to="/" className="ob-button" data-variant="outline" data-size="sm">
                Go home
              </Link>
            }
          />
        ) : (
          <LoadError error={query.error} retry={() => void query.refetch()} what="the task" />
        )}
      </div>
    );
  }
  return <DetailBody detail={query.data} variant={variant} onClose={onClose} hrefFor={hrefFor} />;
}

function DetailSkeleton({ variant, onClose }: { variant: string; onClose: (() => void) | undefined }) {
  return (
    <div className="tk-detail" data-variant={variant} aria-busy="true">
      <div className="tk-detail-bar">
        <Skeleton width="6rem" height="1rem" />
        {onClose ? (
          <Button variant="ghost" size="icon-sm" aria-label="Close" onClick={onClose}>
            <XIcon />
          </Button>
        ) : null}
      </div>
      <div className="tk-detail-scroll">
        <Skeleton width="70%" height="1.75rem" />
        <Skeleton width="100%" height="8rem" />
        <Skeleton width="100%" height="4rem" />
      </div>
    </div>
  );
}

function DetailBody({ detail, variant, onClose, hrefFor }: { detail: Detail; variant: TaskDetailProps["variant"]; onClose: (() => void) | undefined; hrefFor: (id: string) => string }) {
  const { task, subtasks, blockedBy, blocks, project } = detail;
  const queryClient = useQueryClient();
  const [confirmDelete, setConfirmDelete] = useState(false);
  const { toggle, shownDone } = useToggleDone();
  const patch = useTasksMutation((p: TaskPatch) => updateTask(task.id, p));
  const { pathname } = useLocation();
  // Inside its own project (or the inbox) the project goes without saying.
  const home = project.isInbox ? pathname === "/inbox" : pathname === `/projects/${project.id}`;
  const done = shownDone(task);

  const remove = async () => {
    try {
      await tasksApi.deleteTask({ id: task.id });
    } catch (error) {
      toast.error("Couldn't delete the task", errorMessage(error));
      throw error;
    }
    // Leave the task before refreshing, so nothing refetches a task that's gone.
    if (onClose) onClose();
    else navigate(task.parentId ? `/tasks/${task.parentId}` : project.isInbox ? "/inbox" : `/projects/${project.id}`, { replace: true });
    toast.success("Task deleted", `“${task.title}”`);
    void queryClient.invalidate(TASKS_KEY);
  };

  const copyLink = async () => {
    const ok = await copyText(`${window.location.origin}/tasks/${task.id}`);
    if (ok) toast.success("Link copied");
  };

  return (
    <article className="tk-detail" data-variant={variant} aria-labelledby={`title-${task.id}`}>
      <div className="tk-detail-bar">
        <div className="tk-detail-lead">
          <button
            type="button"
            className="tk-done"
            aria-pressed={done}
            data-priority={task.priority}
            onClick={() => toggle(task)}
            title={done ? "Mark as not done" : "Mark as done"}
          >
            <CheckIcon />
            {done ? "Completed" : "Done"}
          </button>
          {!home || task.parentId ? (
            <nav className="tk-crumbs" aria-label="Where this task is">
              {home ? null : <ProjectLabel project={project} />}
              {task.parentId ? (
                <>
                  {home ? null : <ChevronRightIcon className="tk-crumbs-sep" />}
                  <Link to={hrefFor(task.parentId)} className="tk-crumbs-parent">
                    Parent task
                  </Link>
                </>
              ) : null}
            </nav>
          ) : null}
        </div>
        <div className="tk-detail-actions">
          {isOpen(task) ? <SnoozeMenu task={task} onPatch={(p) => patch.mutate(p)} /> : null}
          {variant !== "page" ? (
            <Link to={`/tasks/${task.id}`} className="ob-button" data-variant="ghost" data-size="icon-sm" aria-label="Open as a page" title="Open as a page">
              <ArrowUpRightIcon />
            </Link>
          ) : null}
          <DropdownMenu
            align="end"
            label="Task actions"
            trigger={
              <Button variant="ghost" size="icon-sm" aria-label="Task actions">
                <MoreHorizontalIcon />
              </Button>
            }
          >
            <DropdownMenuItem icon={<CopyIcon />} onSelect={() => void copyLink()}>
              Copy link
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem icon={<TrashIcon />} variant="destructive" onSelect={() => setConfirmDelete(true)}>
              Delete task
            </DropdownMenuItem>
          </DropdownMenu>
          {onClose ? (
            <Button variant="ghost" size="icon-sm" aria-label="Close" onClick={onClose}>
              <XIcon />
            </Button>
          ) : null}
        </div>
      </div>

      <div className="tk-detail-scroll">
      <div className="tk-detail-title">
        <TitleEditor key={task.id} task={task} onSave={(title) => patch.mutate({ title })} />
      </div>

      <ClaimBanner task={task} />

      <BlockedBanner task={task} blockedBy={blockedBy} />

      <SnoozeBanner task={task} onUnsnooze={() => patch.mutate({ snoozedUntil: null })} />

      <Properties task={task} onPatch={(p) => patch.mutate(p)} />

      <NotesSection key={`notes-${task.id}`} task={task} onSave={(notes) => patch.mutateAsync({ notes })} />

      {task.parentId ? null : <SubtasksSection task={task} subtasks={subtasks} hrefFor={hrefFor} />}

      <BlockersSection key={`blockers-${task.id}`} task={task} blockedBy={blockedBy} blocks={blocks} hrefFor={hrefFor} />

      <LinksSection task={task} />

      <Discussion task={task} />

      <p className="tk-detail-footer">
        Created by {task.createdBy.name} {formatRelative(task.createdAt)} · Updated {formatRelative(task.updatedAt)}
        {task.completedAt ? ` · ${task.status === "cancelled" ? "Cancelled" : "Completed"}${task.completedBy ? ` by ${task.completedBy.name}` : ""} ${formatDateTime(task.completedAt)}` : ""}
      </p>
      </div>

      <CommentComposer taskId={task.id} />

      <ConfirmDialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title="Delete this task?"
        description={
          task.subtaskCount > 0
            ? `“${task.title}” and its ${task.subtaskCount} subtask${task.subtaskCount === 1 ? "" : "s"} will be deleted for everyone in the project.`
            : `“${task.title}” will be deleted for everyone in the project.`
        }
        confirmLabel="Delete task"
        onConfirm={remove}
      />
    </article>
  );
}

/* ---------- Title ---------- */

function TitleEditor({ task, onSave }: { task: Task; onSave: (title: string) => void }) {
  const [value, setValue] = useState(task.title);
  const ref = useRef<HTMLTextAreaElement>(null);
  useEffect(() => setValue(task.title), [task.title]);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.style.height = "0";
    el.style.height = `${el.scrollHeight}px`;
  }, [value]);
  const commit = () => {
    const title = value.replace(/\s+/g, " ").trim();
    if (!title) return setValue(task.title);
    if (title !== task.title) onSave(title.slice(0, 500));
  };
  return (
    <textarea
      ref={ref}
      id={`title-${task.id}`}
      className="tk-title-input"
      data-done={!isOpen(task) || undefined}
      value={value}
      rows={1}
      maxLength={500}
      aria-label="Title"
      onChange={(e) => setValue(e.currentTarget.value.replace(/\n/g, " "))}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          e.currentTarget.blur();
        } else if (e.key === "Escape") {
          setValue(task.title);
        }
      }}
    />
  );
}

/* ---------- Claim ---------- */

function ClaimBanner({ task }: { task: Task }) {
  const me = useUser();
  const live = useLiveClaim(task);
  const release = useTasksMutation(() => tasksApi.releaseTask({ id: task.id }), {
    errorTitle: "Couldn't release the task",
    onSuccess: () => toast.success("The task is free again"),
  });
  if (!live) return null;
  const { claim, minutesLeft } = live;
  return (
    <div className="tk-claimed" role="status">
      <WorkingMark />
      <span>
        <strong title={claim.person.name}>{claimHolder(claim, me.id)}</strong> is working on this. Other AI apps can't change it {minutesLeft === null ? "until it's done" : `for ${formatMinutes(minutesLeft)}, or longer if it keeps going`}.
      </span>
      <Button variant="outline" size="sm" loading={release.isPending} onClick={() => release.mutate()}>
        {claim.person.id === me.id ? "Take it back" : "Release it"}
      </Button>
    </div>
  );
}

/* ---------- Blocked ---------- */

function BlockedBanner({ task, blockedBy }: { task: Task; blockedBy: Task[] }) {
  const open = blockedBy.filter(isOpen);
  if (open.length === 0 || !isOpen(task)) return null;
  return (
    <div className="tk-snoozed" role="status">
      <LockIcon />
      <span>
        Blocked by <strong>{open.length === 1 ? `“${open[0]!.title}”` : `${open.length} tasks`}</strong>. AI apps can't start it until {open.length === 1 ? "that's" : "they're"} done.
      </span>
    </div>
  );
}

/* ---------- Snooze ---------- */

function SnoozeBanner({ task, onUnsnooze }: { task: Task; onUnsnooze: () => void }) {
  if (!task.snoozedUntil || new Date(task.snoozedUntil).getTime() <= Date.now()) return null;
  return (
    <div className="tk-snoozed" role="status">
      <AlarmClockIcon />
      <span>
        Snoozed until <strong>{formatMoment(task.snoozedUntil)}</strong>. It stays off your home view until then.
      </span>
      <Button variant="outline" size="sm" onClick={onUnsnooze}>
        Unsnooze
      </Button>
    </div>
  );
}

/* ---------- Properties ---------- */

function Prop({ label, htmlFor, children }: { label: string; htmlFor?: string; children: ReactNode }) {
  return (
    <div className="tk-prop">
      {htmlFor ? (
        <label className="tk-prop-label" htmlFor={htmlFor}>
          {label}
        </label>
      ) : (
        <span className="tk-prop-label">{label}</span>
      )}
      <div className="tk-prop-value">{children}</div>
    </div>
  );
}

/**
 * A date (or date and time) shown the way the rest of the app writes it, that
 * opens the browser's own picker. The native input stays in the page, hidden,
 * so the picker, its keyboard handling and the value format are the browser's.
 */
function PickerField({
  label,
  type,
  value,
  display,
  empty,
  tone,
  clearLabel,
  onPick,
  onClear,
}: {
  label: string;
  type: "date" | "datetime-local";
  value: string;
  display: string;
  empty: string;
  tone?: string | undefined;
  clearLabel: string;
  onPick: (value: string) => void;
  onClear: () => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const open = () => {
    const el = input.current;
    if (!el) return;
    try {
      el.showPicker();
    } catch {
      el.focus();
    }
  };
  return (
    <div className="tk-pick">
      <button
        type="button"
        className="tk-prop-button"
        aria-label={`${label}: ${value ? display : "none"}`}
        data-tone={tone}
        data-empty={!value || undefined}
        onClick={open}
      >
        {value ? display : empty}
      </button>
      <input
        ref={input}
        type={type}
        className="tk-pick-input"
        tabIndex={-1}
        aria-hidden="true"
        value={value}
        onChange={(e) => e.currentTarget.value && onPick(e.currentTarget.value)}
      />
      {value ? (
        <Button variant="ghost" size="icon-sm" className="tk-pick-clear" aria-label={clearLabel} onClick={onClear}>
          <XIcon />
        </Button>
      ) : null}
    </div>
  );
}

function Properties({ task, onPatch }: { task: Task; onPatch: (patch: TaskPatch) => void }) {
  const id = useId();
  const project = useProject(task.projectId);
  const projects = useProjects();
  const members = project.data?.members ?? [];
  const setTags = useTasksMutation((tags: string[]) => tasksApi.setTags({ id: task.id, tags }), { errorTitle: "Couldn't save the tags" });
  const today = localToday();

  const assigneeKnown = !task.assignee || members.some((m) => m.person.id === task.assignee?.id);
  const movable = (projects.data ?? []).filter((p) => !p.archived || p.id === task.projectId);
  const reminderPast = task.reminderAt && new Date(task.reminderAt).getTime() < Date.now();

  return (
    <div className="tk-props">
      <Prop label="Status" htmlFor={`${id}-status`}>
        <Select id={`${id}-status`} value={task.status} data-status={task.status} onChange={(e) => onPatch({ status: e.currentTarget.value as Status })}>
          {STATUSES.map((s) => (
            <option key={s} value={s}>
              {STATUS_LABELS[s]}
            </option>
          ))}
        </Select>
      </Prop>
      <Prop label="Priority" htmlFor={`${id}-priority`}>
        <Select id={`${id}-priority`} value={task.priority} data-priority={task.priority} onChange={(e) => onPatch({ priority: e.currentTarget.value as Priority })}>
          {[...PRIORITIES].reverse().map((p) => (
            <option key={p} value={p}>
              {p === "none" ? "No priority" : PRIORITY_LABELS[p]}
            </option>
          ))}
        </Select>
      </Prop>
      <Prop label="Due date">
        <PickerField
          label="Due date"
          type="date"
          value={task.dueDate ?? ""}
          display={task.dueDate ? formatDueDetail(task.dueDate, today) : ""}
          empty="Add a due date"
          tone={task.dueDate && isOpen(task) && dueState(task.dueDate, today) === "overdue" ? "danger" : undefined}
          clearLabel="Clear the due date"
          onPick={(v) => isISODate(v) && v !== task.dueDate && onPatch({ dueDate: v })}
          onClear={() => onPatch({ dueDate: null })}
        />
      </Prop>
      <Prop label="Assignee" htmlFor={`${id}-assignee`}>
        <Select
          id={`${id}-assignee`}
          value={task.assignee?.id ?? ""}
          data-empty={!task.assignee || undefined}
          onChange={(e) => onPatch({ assigneeId: e.currentTarget.value || null })}
          disabled={project.isLoading}
        >
          <option value="">Unassigned</option>
          {members.map((m) => (
            <option key={m.person.id} value={m.person.id}>
              {m.person.name}
            </option>
          ))}
          {!assigneeKnown && task.assignee ? <option value={task.assignee.id}>{task.assignee.name}</option> : null}
        </Select>
      </Prop>
      <Prop label="Reminder">
        <PickerField
          label="Reminder"
          type="datetime-local"
          value={toDateTimeLocal(task.reminderAt)}
          display={task.reminderAt ? `${formatMoment(task.reminderAt)}${reminderPast ? " · sent" : ""}` : ""}
          empty="Add a reminder"
          clearLabel="Clear the reminder"
          onPick={(v) => {
            const next = fromDateTimeLocal(v);
            if (next && next !== (task.reminderAt ? new Date(task.reminderAt).toISOString() : null)) onPatch({ reminderAt: next });
          }}
          onClear={() => onPatch({ reminderAt: null })}
        />
      </Prop>
      {task.parentId ? null : (
        <Prop label="Project" htmlFor={`${id}-project`}>
          <Select
            id={`${id}-project`}
            value={task.projectId}
            disabled={projects.isLoading}
            onChange={(e) => {
              const target = movable.find((p) => p.id === e.currentTarget.value);
              onPatch({ projectId: e.currentTarget.value });
              if (target) toast.success(`Moved to ${target.isInbox ? "Inbox" : target.name}`);
            }}
          >
            {movable.map((p) => (
              <option key={p.id} value={p.id}>
                {p.isInbox ? "Inbox" : p.name}
              </option>
            ))}
            {movable.some((p) => p.id === task.projectId) ? null : <option value={task.projectId}>This project</option>}
          </Select>
        </Prop>
      )}
      <Prop label="Tags" htmlFor={`${id}-tags`}>
        <TagInput
          id={`${id}-tags`}
          value={task.tags}
          max={20}
          placeholder={task.tags.length ? "Add" : "Add a tag"}
          onChange={(next) => {
            const tags = [...new Set(next.map(normalizeTag).filter(Boolean))];
            if (tags.join() !== task.tags.join()) setTags.mutate(tags);
          }}
        />
      </Prop>
    </div>
  );
}

function SnoozeMenu({ task, onPatch }: { task: Task; onPatch: (patch: TaskPatch) => void }) {
  const snoozed = task.snoozedUntil && new Date(task.snoozedUntil).getTime() > Date.now();
  const presets = snoozePresets();
  return (
    <DropdownMenu
      label="Snooze until"
      align="end"
      trigger={
        <Button variant="ghost" size="icon-sm" aria-label={snoozed ? `Snoozed until ${formatMoment(task.snoozedUntil!)}` : "Snooze"} title="Snooze" data-active={snoozed || undefined}>
          <AlarmClockIcon />
        </Button>
      }
    >
      <DropdownMenuLabel>Hide from home until…</DropdownMenuLabel>
      {presets.map((p) => (
        <DropdownMenuItem
          key={p.id}
          shortcut={p.detail}
          onSelect={() => {
            onPatch({ snoozedUntil: p.until.toISOString() });
            toast.success("Snoozed", `Until ${formatMoment(p.until.toISOString())}`);
          }}
        >
          {p.label}
        </DropdownMenuItem>
      ))}
      {snoozed ? (
        <>
          <DropdownMenuSeparator />
          <DropdownMenuItem icon={<XIcon />} onSelect={() => onPatch({ snoozedUntil: null })}>
            Unsnooze
          </DropdownMenuItem>
        </>
      ) : null}
    </DropdownMenu>
  );
}

/* ---------- Notes ---------- */

/**
 * Notes read as text; clicking them (anywhere but a link) edits them in
 * place. Clicking away saves, Escape puts them back as they were.
 */
function NotesSection({ task, onSave }: { task: Task; onSave: (notes: string) => Promise<unknown> }) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(task.notes);
  const [saving, setSaving] = useState(false);
  const label = `notes-${task.id}`;

  const start = () => {
    setDraft(task.notes);
    setEditing(true);
  };
  const save = async () => {
    if (draft === task.notes) return setEditing(false);
    setSaving(true);
    try {
      await onSave(draft);
      setEditing(false);
    } catch {
      // The mutation toasts the error; keep the draft.
    } finally {
      setSaving(false);
    }
  };
  const clickRead = (e: MouseEvent<HTMLDivElement>) => {
    // Follow links, and let people select text without starting an edit.
    if ((e.target as HTMLElement).closest("a") || window.getSelection()?.toString()) return;
    start();
  };

  return (
    <section className="tk-detail-section" aria-labelledby={label} data-unsaved={editing && /\[Uploading .*…\]\(\)/.test(draft) ? "" : undefined}>
      <div className="tk-detail-section-head">
        <h3 id={label}>Notes</h3>
        {editing ? <span className="tk-quiet tk-notes-hint">{saving ? "Saving…" : "Saves when you click away · Esc to cancel"}</span> : null}
      </div>
      {editing ? (
        <MarkdownInput
          onUpload={(file) => uploadFile(task.id, file)}
          className="tk-notes-input"
          value={draft}
          onChange={setDraft}
          label="Notes"
          placeholder="Add details, checklists or context."
          rows={4}
          maxLength={20000}
          autoFocus
          preview={false}
          onLeave={() => void save()}
          onSubmit={() => void save()}
          onCancel={() => {
            setDraft(task.notes);
            setEditing(false);
          }}
        />
      ) : task.notes ? (
        <div
          className="tk-notes"
          data-editable=""
          tabIndex={0}
          title="Click to edit"
          onClick={clickRead}
          onKeyDown={(e) => {
            if (e.key === "Enter" && e.target === e.currentTarget) {
              e.preventDefault();
              start();
            }
          }}
        >
          <Markdown source={task.notes} />
        </div>
      ) : (
        <button type="button" className="tk-notes-empty" onClick={start}>
          Add notes…
        </button>
      )}
    </section>
  );
}

/* ---------- Subtasks ---------- */

function SubtasksSection({ task, subtasks, hrefFor }: { task: Task; subtasks: Task[]; hrefFor: (id: string) => string }) {
  const { toggle, shownDone } = useToggleDone();
  const done = subtasks.filter((s) => !isOpen(s)).length;
  const ordered = [...subtasks].sort((a, b) => Number(!isOpen(a)) - Number(!isOpen(b)) || a.position - b.position);
  return (
    <section className="tk-detail-section" aria-labelledby={`subtasks-${task.id}`}>
      <div className="tk-detail-section-head">
        <h3 id={`subtasks-${task.id}`}>
          Subtasks
          {subtasks.length > 0 ? (
            <span className="tk-section-count">
              {done}/{subtasks.length}
            </span>
          ) : null}
        </h3>
      </div>
      {subtasks.length > 0 ? (
        <>
          <div className="tk-progress" role="progressbar" aria-label="Subtasks done" aria-valuemin={0} aria-valuemax={subtasks.length} aria-valuenow={done}>
            <span style={{ width: `${(done / subtasks.length) * 100}%` }} />
          </div>
          <ul className="tk-subtasks">
            {ordered.map((s) => (
              <li key={s.id} data-done={shownDone(s) || undefined}>
                <TaskCheck done={shownDone(s)} priority={s.priority} title={s.title} onToggle={() => toggle(s)} size="sm" />
                <Link to={hrefFor(s.id)} className="tk-subtask-title">
                  {s.title}
                </Link>
                {s.claim || s.openBlockers.length > 0 ? <WorkBadge task={s} /> : null}
                {s.assignee ? <Avatar name={s.assignee.name} size="sm" label={`Assigned to ${s.assignee.name}`} /> : null}
              </li>
            ))}
          </ul>
        </>
      ) : null}
      <QuickAdd parentId={task.id} placeholder="Add a subtask" label="New subtask" compact />
    </section>
  );
}

/* ---------- Dependencies ---------- */

const MAX_BLOCKERS = 20;

/** What has to be done before this task can start, and what waits for this one. */
function BlockersSection({ task, blockedBy, blocks, hrefFor }: { task: Task; blockedBy: Task[]; blocks: Task[]; hrefFor: (id: string) => string }) {
  const { toggle, shownDone } = useToggleDone();
  const [adding, setAdding] = useState(false);
  const save = useTasksMutation((taskIds: string[]) => tasksApi.setBlockers({ id: task.id, taskIds }), { errorTitle: "Couldn't change what blocks this" });
  const ids = blockedBy.map((t) => t.id);
  const row = (t: Task, onRemove?: () => void) => (
    <li key={t.id} data-done={shownDone(t) || undefined}>
      <TaskCheck done={shownDone(t)} priority={t.priority} title={t.title} onToggle={() => toggle(t)} size="sm" />
      <Link to={hrefFor(t.id)} className="tk-subtask-title">
        {t.title}
      </Link>
      <WorkBadge task={t} />
      {onRemove ? (
        <Button variant="ghost" size="icon-sm" aria-label={`Stop “${t.title}” blocking this`} title="Remove" disabled={save.isPending} onClick={onRemove}>
          <XIcon />
        </Button>
      ) : null}
    </li>
  );
  return (
    <>
      <section className="tk-detail-section" aria-labelledby={`blockers-${task.id}`}>
        <div className="tk-detail-section-head">
          <h3 id={`blockers-${task.id}`}>Blocked by</h3>
          {!adding && ids.length < MAX_BLOCKERS ? (
            <Button variant="ghost" size="sm" onClick={() => setAdding(true)}>
              <PlusIcon />
              Add task
            </Button>
          ) : null}
        </div>
        {blockedBy.length > 0 ? (
          <ul className="tk-subtasks">{blockedBy.map((t) => row(t, () => save.mutate(ids.filter((id) => id !== t.id))))}</ul>
        ) : !adding ? (
          <p className="tk-quiet">Nothing. It can start any time.</p>
        ) : null}
        {adding ? (
          <BlockerPicker
            task={task}
            exclude={[task.id, ...ids, ...blocks.map((t) => t.id)]}
            busy={save.isPending}
            onPick={(id) => void save.mutateAsync([...ids, id]).then(() => setAdding(false), () => undefined)}
            onCancel={() => setAdding(false)}
          />
        ) : null}
      </section>
      {blocks.length > 0 ? (
        <section className="tk-detail-section" aria-labelledby={`blocks-${task.id}`}>
          <div className="tk-detail-section-head">
            <h3 id={`blocks-${task.id}`}>Blocks</h3>
          </div>
          <ul className="tk-subtasks">{blocks.map((t) => row(t))}</ul>
        </section>
      ) : null}
    </>
  );
}

/** Finds an open task in the project; a subtask can also wait for the ones beside it. */
function BlockerPicker({ task, exclude, busy, onPick, onCancel }: { task: Task; exclude: string[]; busy: boolean; onPick: (id: string) => void; onCancel: () => void }) {
  const [text, setText] = useState("");
  const project = useTaskList({ projectId: task.projectId, limit: 500 });
  const siblings = useTaskList({ parentId: task.parentId ?? "", limit: 500 }, { enabled: Boolean(task.parentId) });
  const words = text.trim().toLowerCase();
  const found = [...(siblings.data ?? []), ...(project.data ?? [])].filter(
    (t) => !exclude.includes(t.id) && t.id !== task.parentId && t.title.toLowerCase().includes(words),
  );
  const shown = found.slice(0, 8);
  return (
    <div
      className="tk-link-form"
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.preventDefault();
        e.stopPropagation();
        onCancel();
      }}
    >
      <Input
        value={text}
        onChange={(e) => setText(e.currentTarget.value)}
        onKeyDown={(e) => {
          if (e.key !== "Enter" || !words || !shown[0] || busy) return;
          e.preventDefault();
          onPick(shown[0].id);
        }}
        placeholder="Find a task in this project"
        aria-label="Find a task that must be done first"
        autoFocus
      />
      {project.isLoading ? (
        <Skeleton width="100%" height="2rem" />
      ) : project.isError ? (
        <LoadError error={project.error} retry={() => void project.refetch()} what="tasks" />
      ) : shown.length > 0 ? (
        <ul className="tk-picker">
          {shown.map((t) => (
            <li key={t.id}>
              <button type="button" disabled={busy} onClick={() => onPick(t.id)}>
                {t.title}
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="tk-quiet">{words ? "No open task matches." : "There are no other open tasks here."}</p>
      )}
      <div className="tk-editor-actions">
        {found.length > shown.length ? <span className="tk-quiet">{found.length - shown.length} more. Type to narrow it down.</span> : null}
        <Button variant="ghost" size="sm" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </div>
  );
}

/* ---------- Links ---------- */

function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

function LinksSection({ task }: { task: Task }) {
  const [adding, setAdding] = useState(false);
  const [url, setUrl] = useState("");
  const [title, setTitle] = useState("");
  const [error, setError] = useState<string | undefined>();
  const save = useTasksMutation((links: TaskLink[]) => tasksApi.setLinks({ id: task.id, links: links.map((l) => (l.title ? l : { url: l.url })) }), {
    onError: (e) => setError(errorMessage(e)),
  });

  const add = async (e: FormEvent) => {
    e.preventDefault();
    let href = url.trim();
    if (!href) return setError("Paste a link first.");
    if (!/^https?:\/\//i.test(href)) href = `https://${href}`;
    try {
      new URL(href);
    } catch {
      return setError("That doesn't look like a link.");
    }
    setError(undefined);
    try {
      await save.mutateAsync([...task.links, { url: href, title: title.trim() }]);
      setUrl("");
      setTitle("");
      setAdding(false);
    } catch {
      // shown in the form
    }
  };

  const remove = (index: number) =>
    save.mutateAsync(task.links.filter((_, i) => i !== index)).catch((e: unknown) => toast.error("Couldn't remove the link", errorMessage(e)));

  return (
    <section className="tk-detail-section" aria-labelledby={`links-${task.id}`}>
      <div className="tk-detail-section-head">
        <h3 id={`links-${task.id}`}>Links</h3>
        {!adding && task.links.length < 20 ? (
          <Button variant="ghost" size="sm" onClick={() => setAdding(true)}>
            <PlusIcon />
            Add link
          </Button>
        ) : null}
      </div>
      {task.links.length > 0 ? (
        <ul className="tk-links">
          {task.links.map((l, i) => (
            <li key={`${l.url}-${i}`}>
              <Favicon url={l.url} />
              <a href={l.url} target="_blank" rel="noopener noreferrer nofollow">
                <span className="tk-link-title">{l.title || hostOf(l.url)}</span>
                <span className="tk-link-url">{l.title ? hostOf(l.url) : l.url.replace(/^https?:\/\//, "")}</span>
              </a>
              <ExternalLinkIcon className="tk-link-ext" />
              <Button variant="ghost" size="icon-sm" aria-label={`Remove link ${l.title || l.url}`} onClick={() => void remove(i)}>
                <XIcon />
              </Button>
            </li>
          ))}
        </ul>
      ) : !adding ? (
        <p className="tk-quiet">No links yet.</p>
      ) : null}
      {adding ? (
        <form className="tk-link-form" onSubmit={add} noValidate data-unsaved={url.trim() || title.trim() ? "" : undefined}>
          <Input value={url} onChange={(e) => setUrl(e.currentTarget.value)} placeholder="https://…" aria-label="Link URL" autoFocus type="url" inputMode="url" />
          <Input value={title} onChange={(e) => setTitle(e.currentTarget.value)} placeholder="Title (optional)" aria-label="Link title" maxLength={200} />
          <div className="tk-editor-actions">
            {error ? (
              <span className="tk-form-error" role="alert">
                {error}
              </span>
            ) : null}
            <Button
              variant="ghost"
              size="sm"
              onClick={() => {
                setAdding(false);
                setError(undefined);
              }}
            >
              Cancel
            </Button>
            <Button size="sm" type="submit" loading={save.isPending}>
              Add link
            </Button>
          </div>
        </form>
      ) : null}
    </section>
  );
}

/* ---------- Comments and activity ---------- */

function Discussion({ task }: { task: Task }) {
  const [tab, setTab] = useState("comments");
  const comments = useComments(task.id);
  const activity = useTaskActivity(task.id, { enabled: tab === "activity" });
  const count = comments.data?.length ?? task.commentCount;
  return (
    <section className="tk-detail-section" aria-label="Discussion">
      <Tabs value={tab} onValueChange={setTab}>
        <TabsList label="Comments and activity">
          <TabsTrigger value="comments">Comments{count ? ` (${count})` : ""}</TabsTrigger>
          <TabsTrigger value="activity">Activity</TabsTrigger>
        </TabsList>
        <TabsContent value="comments" className="tk-tab-panel">
          {comments.isLoading ? (
            <Skeleton width="100%" height="3rem" />
          ) : comments.isError ? (
            <LoadError error={comments.error} retry={() => void comments.refetch()} what="comments" />
          ) : (
            <>
              {comments.data && comments.data.length > 0 ? (
                <ol className="tk-comments">
                  {comments.data.map((c) => (
                    <CommentItem key={c.id} taskId={task.id} comment={c} />
                  ))}
                </ol>
              ) : (
                <p className="tk-quiet">No comments yet. Start the conversation below.</p>
              )}
            </>
          )}
        </TabsContent>
        <TabsContent value="activity" className="tk-tab-panel">
          {activity.isLoading ? (
            <Skeleton width="100%" height="3rem" />
          ) : activity.isError ? (
            <LoadError error={activity.error} retry={() => void activity.refetch()} what="activity" />
          ) : (
            <ActivityList items={activity.data ?? []} />
          )}
        </TabsContent>
      </Tabs>
    </section>
  );
}

export function ActivityList({ items, showTask = false }: { items: Array<{ id: string; actor: { name: string }; summary: string; createdAt: string; taskId?: string | null }>; showTask?: boolean }) {
  if (items.length === 0) return <p className="tk-quiet">Nothing has happened yet.</p>;
  void showTask;
  return (
    <ol className="tk-activity">
      {items.map((a) => (
        <li key={a.id}>
          <Avatar name={a.actor.name} size="sm" />
          <p>
            <strong>{a.actor.name}</strong> {a.summary}
            <time dateTime={a.createdAt} title={formatDateTime(a.createdAt)}>
              {formatRelative(a.createdAt)}
            </time>
          </p>
        </li>
      ))}
    </ol>
  );
}

function CommentItem({ taskId, comment }: { taskId: string; comment: { id: string; author: { id: string; name: string }; body: string; createdAt: string; editedAt: string | null } }) {
  const me = useUser();
  const mine = comment.author.id === me.id;
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(comment.body);
  const [confirm, setConfirm] = useState(false);
  const edit = useTasksMutation((body: string) => commentsApi.editComment({ id: comment.id, body }), {
    errorTitle: "Couldn't save the comment",
    onSuccess: () => setEditing(false),
  });
  const del = useTasksMutation(() => commentsApi.deleteComment({ id: comment.id }), { errorTitle: "Couldn't delete the comment" });

  return (
    <li className="tk-comment">
      <Avatar name={comment.author.name} size="sm" />
      <div className="tk-comment-body">
        <div className="tk-comment-head">
          <strong>{mine ? "You" : comment.author.name}</strong>
          <time dateTime={comment.createdAt} title={formatDateTime(comment.createdAt)}>
            {formatRelative(comment.createdAt)}
          </time>
          {comment.editedAt ? <span className="tk-quiet" title={`Edited ${formatDateTime(comment.editedAt)}`}>· edited</span> : null}
          {mine && !editing ? (
            <DropdownMenu
              align="end"
              label="Comment actions"
              className="tk-comment-menu"
              trigger={
                <Button variant="ghost" size="icon-sm" aria-label="Comment actions">
                  <MoreHorizontalIcon />
                </Button>
              }
            >
              <DropdownMenuItem
                icon={<PencilIcon />}
                onSelect={() => {
                  setDraft(comment.body);
                  setEditing(true);
                }}
              >
                Edit
              </DropdownMenuItem>
              <DropdownMenuItem icon={<TrashIcon />} variant="destructive" onSelect={() => setConfirm(true)}>
                Delete
              </DropdownMenuItem>
            </DropdownMenu>
          ) : null}
        </div>
        {editing ? (
          <div className="tk-notes-editor" data-unsaved={draft !== comment.body ? "" : undefined}>
            <MarkdownInput
              onUpload={(file) => uploadFile(taskId, file)}
              className="tk-mdi-boxed"
              value={draft}
              onChange={setDraft}
              label="Edit comment"
              rows={2}
              autoFocus
              maxLength={10000}
              onSubmit={() => draft.trim() && edit.mutate(draft.trim())}
              onCancel={() => setEditing(false)}
            />
            <div className="tk-editor-actions">
              <Button variant="outline" size="sm" onClick={() => setEditing(false)}>
                Cancel
              </Button>
              <Button size="sm" disabled={!draft.trim()} loading={edit.isPending} onClick={() => edit.mutate(draft.trim())}>
                Save
              </Button>
            </div>
          </div>
        ) : (
          <Markdown source={comment.body} />
        )}
      </div>
      <ConfirmDialog
        open={confirm}
        onOpenChange={setConfirm}
        title="Delete this comment?"
        description="It will be removed for everyone in the project."
        confirmLabel="Delete comment"
        onConfirm={() => del.mutateAsync()}
      />
    </li>
  );
}

/** Pinned under the panel: a Markdown box that grows as you type, with formatting and a send arrow. */
function CommentComposer({ taskId }: { taskId: string }) {
  const me = useUser();
  const [body, setBody] = useState("");
  const add = useTasksMutation((text: string) => commentsApi.addComment({ id: taskId, body: text }), {
    errorTitle: "Couldn't post the comment",
    onSuccess: () => setBody(""),
  });
  const submit = () => {
    if (body.trim() && !add.isPending) add.mutate(body.trim());
  };
  return (
    <div className="tk-composer" data-unsaved={body.trim() ? "" : undefined}>
      <Avatar name={me.displayName || me.email || "You"} size="sm" />
      <MarkdownInput
        onUpload={(file) => uploadFile(taskId, file)}
        className="tk-composer-box"
        value={body}
        onChange={setBody}
        label="Write a comment"
        placeholder="Write a comment…"
        rows={1}
        maxLength={10000}
        onSubmit={submit}
        actions={
          <Button size="icon-sm" className="tk-composer-send" aria-label="Send comment" title="Send (⌘Enter)" disabled={!body.trim()} loading={add.isPending} onClick={submit}>
            <ArrowUpIcon />
          </Button>
        }
      />
    </div>
  );
}
