import { PlusIcon, Spinner, cx } from "@overbuilt/ui";
import { useId, useRef, useState, type FormEvent } from "react";
import { tasksApi } from "../api";
import { formatDue } from "../lib/dates";
import { PRIORITY_LABELS, type Priority } from "../lib/model";
import { useTasksMutation, useToday } from "../lib/queries";
import { parseQuickAdd } from "../lib/quick-add";

export interface QuickAddProps {
  /** Defaults to the inbox. */
  projectId?: string | undefined;
  /** Adds a subtask of this task. */
  parentId?: string;
  placeholder?: string;
  /** Applied unless the line says otherwise, e.g. the tag of a tag page. */
  defaults?: { tags?: string[]; dueDate?: string; priority?: Priority; assigneeId?: string };
  /** Hide the token hint (subtasks keep it simple). */
  compact?: boolean;
  /** "row": a quiet full-width row pinned above a list, instead of a field. */
  variant?: "field" | "row";
  label?: string;
  className?: string;
}

/** A line that creates a task on Enter, reading #tags, !priority and @due from the text. */
export function QuickAdd({ projectId, parentId, placeholder = "Add a task", defaults, compact = false, variant = "field", label = "New task", className }: QuickAddProps) {
  const today = useToday();
  const [value, setValue] = useState("");
  const [error, setError] = useState<string | undefined>();
  const inputRef = useRef<HTMLInputElement>(null);
  const hintId = useId();
  const parsed = parseQuickAdd(value, today);

  const create = useTasksMutation(
    (input: ReturnType<typeof parseQuickAdd>) =>
      tasksApi.createTask({
        ...(projectId && !parentId ? { projectId } : {}),
        ...(parentId ? { parentId } : {}),
        title: input.title,
        tags: [...new Set([...(defaults?.tags ?? []), ...input.tags])],
        links: [],
        ...(input.priority || defaults?.priority ? { priority: input.priority ?? defaults?.priority } : {}),
        ...(input.dueDate || defaults?.dueDate ? { dueDate: input.dueDate ?? defaults?.dueDate } : {}),
        ...(defaults?.assigneeId ? { assigneeId: defaults.assigneeId } : {}),
      }),
    { errorTitle: "Couldn't add the task" },
  );

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!value.trim()) return;
    if (!parsed.title) {
      setError("Give the task a title too.");
      return;
    }
    if (parsed.title.length > 500) {
      setError("Keep the title under 500 characters; put the rest in the notes.");
      return;
    }
    setError(undefined);
    const input = parsed;
    setValue("");
    create.mutateAsync(input).catch(() => setValue((v) => v || value));
    inputRef.current?.focus();
  };

  const chips: string[] = [];
  if (parsed.dueDate) chips.push(`Due ${formatDue(parsed.dueDate, today)}`);
  if (parsed.priority) chips.push(PRIORITY_LABELS[parsed.priority]);
  for (const t of parsed.tags) chips.push(`#${t}`);

  return (
    <form data-unsaved={value.trim() ? "" : undefined} className={cx("tk-quickadd", className)} onSubmit={submit} data-compact={compact || undefined} data-variant={variant}>
      <div className="tk-quickadd-field">
        {create.isPending ? <Spinner size="sm" label="Adding" /> : <PlusIcon aria-hidden="true" />}
        <input
          ref={inputRef}
          value={value}
          onChange={(e) => {
            setValue(e.currentTarget.value);
            if (error) setError(undefined);
          }}
          placeholder={placeholder}
          aria-label={label}
          aria-describedby={hintId}
          aria-invalid={error ? true : undefined}
          maxLength={600}
          enterKeyHint="done"
          autoComplete="off"
        />
        {chips.length > 0 ? (
          <span className="tk-quickadd-chips" aria-hidden="true">
            {chips.map((c) => (
              <span key={c}>{c}</span>
            ))}
          </span>
        ) : null}
      </div>
      <p id={hintId} className="tk-quickadd-hint" data-error={error ? true : undefined} role={error ? "alert" : undefined}>
        {error ?? (compact ? "Press Enter to add" : "Press Enter to add. Use #tag, !high or @fri to set details as you type.")}
      </p>
    </form>
  );
}
